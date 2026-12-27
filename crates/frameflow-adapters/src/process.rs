use frameflow_core::error::{FrameError, Result};
use frameflow_core::util::tail;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Build a helper command that never opens a console window.
///
/// The desktop executable uses the Windows GUI subsystem. Console helpers
/// launched from it would otherwise each receive a new, visible console
/// window. Their stdout/stderr are already captured through pipes, so hide the
/// console for every helper rather than only for selected callers.
pub(crate) fn hidden_command(program: &str) -> tokio::process::Command {
    let mut command = tokio::process::Command::new(program);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub success: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

impl CommandOutput {
    /// Short diagnostic suitable for an error message; never includes env vars.
    pub fn diagnostic(&self, program: &str) -> String {
        if self.timed_out {
            return format!("`{program}` 执行超时。");
        }
        let detail = if self.stderr.trim().is_empty() {
            &self.stdout
        } else {
            &self.stderr
        };
        format!(
            "`{program}` 退出码 {}：{}",
            self.code
                .map(|code| code.to_string())
                .unwrap_or_else(|| "未知".into()),
            tail(detail.trim(), 1200)
        )
    }
}

/// Run a program directly with optional stdin, capturing stdout/stderr. On
/// timeout the child is killed (kill_on_drop) and `timed_out` is set; callers
/// performing remote writes must treat that as an unknown outcome.
pub async fn run_command(
    program: &str,
    args: &[String],
    stdin: Option<&[u8]>,
    timeout: Duration,
) -> Result<CommandOutput> {
    let mut command = hidden_command(program);
    command
        .args(args)
        .kill_on_drop(true)
        .stdin(if stdin.is_some() {
            std::process::Stdio::piped()
        } else {
            std::process::Stdio::null()
        })
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let owned_stdin = stdin.map(|bytes| bytes.to_vec());
    let execution = async move {
        let mut child = command.spawn().map_err(|err| {
            FrameError::External(format!(
                "无法启动 `{program}`：{err}。请检查程序路径与权限。"
            ))
        })?;
        if let Some(bytes) = owned_stdin {
            if let Some(mut child_stdin) = child.stdin.take() {
                child_stdin.write_all(&bytes).await.map_err(|err| {
                    FrameError::External(format!("向 `{program}` 写入输入失败：{err}"))
                })?;
                // Explicit close so programs that read until EOF can finish.
                drop(child_stdin);
            }
        }
        let output = child
            .wait_with_output()
            .await
            .map_err(|err| FrameError::External(format!("等待 `{program}` 退出失败：{err}")))?;
        Ok::<CommandOutput, FrameError>(CommandOutput {
            success: output.status.success(),
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            timed_out: false,
        })
    };
    match tokio::time::timeout(timeout, execution).await {
        Ok(result) => result,
        Err(_) => Ok(CommandOutput {
            success: false,
            code: None,
            stdout: String::new(),
            stderr: String::new(),
            timed_out: true,
        }),
    }
}

/// Resolve an executable in PATH. This is used for discovery/diagnostics; a
/// configured program is still passed directly to the operating system.
pub fn find_executable(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    if name.contains('/') || name.contains('\\') {
        return None;
    }
    let path_var = std::env::var_os("PATH")?;
    #[cfg(windows)]
    let extensions: Vec<String> = std::env::var("PATHEXT")
        .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into())
        .split(';')
        .filter(|ext| !ext.is_empty())
        .map(|ext| ext.to_lowercase())
        .collect();
    #[cfg(not(windows))]
    let extensions: Vec<String> = vec![String::new()];

    for directory in std::env::split_paths(&path_var) {
        let direct = directory.join(name);
        if direct.is_file() {
            return Some(direct);
        }
        #[cfg(windows)]
        for ext in &extensions {
            let mut candidate: OsString = name.into();
            candidate.push(ext);
            let candidate = directory.join(candidate);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        #[cfg(not(windows))]
        let _ = &extensions;
    }
    None
}

pub fn replace_placeholders(template: &str, values: &[(&str, String)]) -> String {
    let mut out = template.to_string();
    for (key, value) in values {
        out = out.replace(&format!("{{{key}}}"), value);
    }
    out
}

pub fn args_with_placeholders(template: &[String], values: &[(&str, String)]) -> Vec<String> {
    template
        .iter()
        .map(|arg| replace_placeholders(arg, values))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn times_out_and_reports() {
        #[cfg(windows)]
        let (program, args) = (
            "cmd.exe",
            vec!["/d".into(), "/c".into(), "ping -n 6 127.0.0.1 >nul".into()],
        );
        #[cfg(not(windows))]
        let (program, args) = ("sh", vec!["-c".into(), "sleep 5".into()]);
        let out = run_command(program, &args, None, Duration::from_millis(150))
            .await
            .unwrap();
        assert!(out.timed_out);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn helper_command_has_no_console_window() {
        const PROBE: &str = r#"
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class ConsoleWindowProbe {
    [DllImport("kernel32.dll")]
    public static extern IntPtr GetConsoleWindow();
}
'@
[ConsoleWindowProbe]::GetConsoleWindow().ToInt64()
"#;
        let args = vec![
            "-NoProfile".to_string(),
            "-NonInteractive".to_string(),
            "-Command".to_string(),
            PROBE.to_string(),
        ];
        let out = run_command("powershell.exe", &args, None, Duration::from_secs(20))
            .await
            .unwrap();
        assert!(!out.timed_out, "console window probe timed out");
        assert!(out.success, "console window probe failed: {}", out.stderr);
        assert_eq!(
            out.stdout.trim(),
            "0",
            "helper unexpectedly received a console window: {}",
            out.stderr
        );
    }
}
