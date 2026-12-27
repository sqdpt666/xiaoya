//! GitHub-only in-app updates.
//!
//! The feed is the public GitHub Release asset `latest.json`. Tauri Updater
//! enforces the embedded Ed25519/minisign public key; the feed itself is not
//! trusted. Downloads are verified before a passive NSIS install is launched.

use crate::ApiCommandError;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex as StdMutex;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_updater::{Update, UpdaterExt};

pub(crate) const UPDATE_SOURCE: &str = "GitHub Releases";
pub(crate) const UPDATE_FEED: &str =
    "https://github.com/sqdpt666/xiaoya/releases/latest/download/latest.json";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateProgress {
    pub phase: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub message: String,
}

impl Default for UpdateProgress {
    fn default() -> Self {
        Self {
            phase: "idle".into(),
            downloaded: 0,
            total: None,
            message: "还没有检查更新。".into(),
        }
    }
}

#[derive(Default)]
pub(crate) struct UpdateRuntime {
    busy: AtomicBool,
    pending: tokio::sync::Mutex<Option<Update>>,
    progress: StdMutex<UpdateProgress>,
}

impl UpdateRuntime {
    fn set_progress(&self, progress: UpdateProgress) {
        if let Ok(mut current) = self.progress.lock() {
            *current = progress;
        }
    }

    fn progress(&self) -> UpdateProgress {
        self.progress.lock().map(|value| value.clone()).unwrap_or_default()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateEnv {
    pub current_version: String,
    pub source: String,
    pub feed_url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    pub message: String,
}

fn error_text(err: impl std::fmt::Display) -> String {
    let raw = err.to_string();
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).take(360).collect();
    format!("更新请求失败：{cleaned}")
}

pub(crate) fn current_env<R: Runtime>(app: &AppHandle<R>) -> UpdateEnv {
    UpdateEnv {
        current_version: app.package_info().version.to_string(),
        source: UPDATE_SOURCE.into(),
        feed_url: UPDATE_FEED.into(),
    }
}

#[tauri::command]
pub(crate) fn update_current<R: Runtime>(app: AppHandle<R>) -> UpdateEnv {
    current_env(&app)
}

#[tauri::command]
pub(crate) fn update_progress(runtime: State<'_, UpdateRuntime>) -> UpdateProgress {
    runtime.progress()
}

#[tauri::command]
pub(crate) async fn update_check<R: Runtime>(
    app: AppHandle<R>,
    runtime: State<'_, UpdateRuntime>,
) -> Result<UpdateInfo, ApiCommandError> {
    if runtime.busy.swap(true, Ordering::SeqCst) {
        return Err(ApiCommandError::new(
            "UPDATE_BUSY",
            "正在更新中，请等待当前下载/安装完成。",
        ));
    }
    runtime.set_progress(UpdateProgress {
        phase: "checking".into(),
        downloaded: 0,
        total: None,
        message: "正在从 GitHub Releases 检查更新…".into(),
    });

    let checked = match app.updater() {
        Ok(updater) => updater.check().await,
        Err(err) => Err(err),
    };
    runtime.busy.store(false, Ordering::SeqCst);
    let current_version = app.package_info().version.to_string();

    match checked {
        Ok(Some(update)) => {
            let info = UpdateInfo {
                available: true,
                current_version,
                version: Some(update.version.clone()),
                notes: update.body.clone().filter(|body| !body.trim().is_empty()),
                pub_date: update.date.map(|date| date.to_string()),
                message: format!("发现新版本 {}，可下载、校验并安装。", update.version),
            };
            *runtime.pending.lock().await = Some(update);
            runtime.set_progress(UpdateProgress {
                phase: "available".into(),
                downloaded: 0,
                total: None,
                message: info.message.clone(),
            });
            Ok(info)
        }
        Ok(None) => {
            *runtime.pending.lock().await = None;
            runtime.set_progress(UpdateProgress {
                phase: "up-to-date".into(),
                downloaded: 0,
                total: None,
                message: format!("当前已是最新版本（{current_version}）。"),
            });
            Ok(UpdateInfo {
                available: false,
                current_version,
                version: None,
                notes: None,
                pub_date: None,
                message: "当前已是最新版本。".into(),
            })
        }
        Err(err) => {
            let detail = error_text(err);
            runtime.set_progress(UpdateProgress {
                phase: "error".into(),
                downloaded: 0,
                total: None,
                message: detail.clone(),
            });
            Err(ApiCommandError::new("UPDATE_ERROR", detail))
        }
    }
}

#[tauri::command]
pub(crate) async fn update_install<R: Runtime>(
    app: AppHandle<R>,
    runtime: State<'_, UpdateRuntime>,
) -> Result<UpdateProgress, ApiCommandError> {
    if runtime.busy.swap(true, Ordering::SeqCst) {
        return Err(ApiCommandError::new(
            "UPDATE_BUSY",
            "正在更新中，请勿重复点击。",
        ));
    }
    let Some(update) = runtime.pending.lock().await.take() else {
        runtime.busy.store(false, Ordering::SeqCst);
        return Err(ApiCommandError::new(
            "UPDATE_NOT_CHECKED",
            "还没有发现可安装的更新，请先点击「检查更新」。",
        ));
    };

    runtime.set_progress(UpdateProgress {
        phase: "downloading".into(),
        downloaded: 0,
        total: None,
        message: format!("正在从 GitHub 下载更新包 v{}…", update.version),
    });
    let progress = &runtime.progress;
    let mut downloaded = 0u64;
    let bytes = update
        .download(
            |chunk, total| {
                downloaded = downloaded.saturating_add(chunk as u64);
                if let Ok(mut current) = progress.lock() {
                    current.phase = "downloading".into();
                    current.downloaded = downloaded;
                    current.total = total;
                    current.message = match total {
                        Some(total) if total > 0 => format!("正在下载更新包：{downloaded} / {total} 字节…"),
                        _ => format!("正在下载更新包：{downloaded} 字节…"),
                    };
                }
            },
            || {},
        )
        .await;
    let bytes = match bytes {
        Ok(bytes) => bytes,
        Err(err) => {
            let detail = format!("下载或签名校验失败，未安装：{}", error_text(err));
            runtime.busy.store(false, Ordering::SeqCst);
            runtime.set_progress(UpdateProgress {
                phase: "error".into(),
                downloaded,
                total: runtime.progress().total,
                message: detail.clone(),
            });
            return Err(ApiCommandError::new("UPDATE_ERROR", detail));
        }
    };
    runtime.set_progress(UpdateProgress {
        phase: "verifying".into(),
        downloaded: bytes.len() as u64,
        total: Some(bytes.len() as u64),
        message: "下载完成，正在核验更新包签名…".into(),
    });
    if let Err(err) = update.verify(&bytes) {
        let detail = format!("更新包签名校验失败，已拒绝安装：{}", error_text(err));
        runtime.busy.store(false, Ordering::SeqCst);
        runtime.set_progress(UpdateProgress {
            phase: "error".into(),
            downloaded: bytes.len() as u64,
            total: Some(bytes.len() as u64),
            message: detail.clone(),
        });
        return Err(ApiCommandError::new("UPDATE_SIGNATURE_INVALID", detail));
    }
    runtime.set_progress(UpdateProgress {
        phase: "installing".into(),
        downloaded: bytes.len() as u64,
        total: Some(bytes.len() as u64),
        message: "签名验证通过，正在启动安装程序；小芽会退出并在安装完成后自动重启…".into(),
    });
    if let Err(err) = update.install(&bytes) {
        let detail = format!("启动安装程序失败：{}", error_text(err));
        runtime.busy.store(false, Ordering::SeqCst);
        runtime.set_progress(UpdateProgress {
            phase: "error".into(),
            downloaded: bytes.len() as u64,
            total: Some(bytes.len() as u64),
            message: detail.clone(),
        });
        return Err(ApiCommandError::new("UPDATE_ERROR", detail));
    }
    #[cfg(not(windows))]
    app.restart();
    Ok(runtime.progress())
}
