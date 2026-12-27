//! Secret resolution for model providers.
//!
//! Order: process environment variable first (existing behaviour), then an
//! optional Windows Credential Manager entry written from the in-app settings
//! page. Secrets are never written to `config.toml`, the workspace or logs.

use crate::error::{FrameError, Result};

pub fn valid_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name.len() <= 128
        && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn env_key(name: &str) -> Option<String> {
    if !valid_name(name) {
        return None;
    }
    std::env::var(name.trim())
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[cfg(windows)]
fn target(name: &str) -> String {
    format!("top.pengtao666.xiaoya/{}", name.trim())
}

/// Resolve a key: environment variable → Windows Credential Manager.
pub fn resolve(name: &str) -> Option<String> {
    if let Some(value) = env_key(name) {
        return Some(value);
    }
    #[cfg(windows)]
    {
        win::read(&target(name)).filter(|value| !value.trim().is_empty())
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn present(name: &str) -> bool {
    resolve(name).is_some()
}

/// Store or replace a secret in the OS credential vault.
pub fn store(name: &str, value: &str) -> Result<()> {
    if !valid_name(name) {
        return Err(FrameError::Validation(
            "密钥名称只能是字母、数字和下划线，且以字母或下划线开头。".into(),
        ));
    }
    let value = value.trim();
    if value.is_empty() {
        return Err(FrameError::Validation("密钥不能为空。".into()));
    }
    if value.len() > 2048 {
        return Err(FrameError::Validation("密钥过长（上限 2048 字节）。".into()));
    }
    #[cfg(windows)]
    {
        win::write(&target(name), value)
    }
    #[cfg(not(windows))]
    {
        let _ = (name, value);
        Err(FrameError::Capability(
            "当前系统不支持内置凭据存储，请改用环境变量。".into(),
        ))
    }
}

pub fn remove(name: &str) -> Result<()> {
    if !valid_name(name) {
        return Err(FrameError::Validation("密钥名称无效。".into()));
    }
    #[cfg(windows)]
    {
        win::remove(&target(name))
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        Ok(())
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn read(target: &str) -> Option<String> {
        let target = wide(target);
        let mut pointer: *mut CREDENTIALW = std::ptr::null_mut();
        let ok = unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut pointer) };
        if ok == 0 || pointer.is_null() {
            return None;
        }
        unsafe {
            let credential = &*pointer;
            let bytes = if credential.CredentialBlob.is_null() || credential.CredentialBlobSize == 0 {
                Vec::new()
            } else {
                std::slice::from_raw_parts(
                    credential.CredentialBlob,
                    credential.CredentialBlobSize as usize,
                )
                .to_vec()
            };
            CredFree(pointer as *const std::ffi::c_void);
            String::from_utf8(bytes).ok()
        }
    }

    pub fn write(target: &str, value: &str) -> Result<()> {
        let target = wide(target);
        let mut blob = value.as_bytes().to_vec();
        let credential = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_ptr() as *mut u16,
            Comment: std::ptr::null_mut(),
            LastWritten: FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            },
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: std::ptr::null_mut(),
            UserName: std::ptr::null_mut(),
        };
        let ok = unsafe { CredWriteW(&credential, 0) };
        if ok == 0 {
            return Err(FrameError::Capability(format!(
                "无法写入 Windows 凭据管理器（错误码 {}）。请改用环境变量方式。",
                std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
            )));
        }
        Ok(())
    }

    pub fn remove(target: &str) -> Result<()> {
        let target = wide(target);
        let ok = unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok == 0 {
            let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            // ERROR_NOT_FOUND (1168): nothing to delete is a success.
            if code != 1168 {
                return Err(FrameError::Capability(format!(
                    "无法从 Windows 凭据管理器移除（错误码 {code}）。"
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_names_and_env_resolution_are_strict() {
        assert!(valid_name("OPENAI_API_KEY"));
        assert!(valid_name("_IMAGE_KEY_2"));
        assert!(!valid_name(""));
        assert!(!valid_name("1BAD"));
        assert!(!valid_name("bad name"));
        assert!(!valid_name("KEY-WITH-DASH"));
    }

    #[test]
    fn environment_variable_wins_and_is_trimmed() {
        let name = "XYA_SECRET_ENV_PRIORITY_TEST_KEY";
        std::env::set_var(name, "  value-123  ");
        assert_eq!(resolve(name).as_deref(), Some("value-123"));
        assert!(present(name));
        std::env::remove_var(name);
        assert_eq!(env_key(name), None);
    }
}
