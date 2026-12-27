//! Explicit, operator-driven official Douyin scan login. The CLI owns the
//! authorization and QR; FrameFlow never reads token files. On success we
//! discover the account's nickname and own works, generate a local account ID,
//! and preserve any previously registered accounts and their history.
use crate::StudioService;
use frameflow_adapters::douyin::DouyinAuthState;
use frameflow_core::editorial::{editorial_from_metadata, EditorialProfile};
use frameflow_core::error::{FrameError, Result};
use frameflow_core::models::Account;
use frameflow_core::util::{now_rfc3339, sha256_hex};
use serde_json::{json, Map, Value};

fn account_id(open_id: &str) -> String {
    format!("douyin-{}", &sha256_hex(open_id.trim().as_bytes())[..12])
}

/// A usable official identity needs both a confirmed login and an Open ID.
/// Never derive an account from a missing identifier.
pub(super) fn verified_open_id(state: &DouyinAuthState) -> Option<&str> {
    if !state.logged_in || state.reauthorization_required {
        return None;
    }
    state
        .open_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
}

fn qr_path(reply: &Value) -> Option<std::path::PathBuf> {
    reply
        .pointer("/data/qr_image_path")
        .or_else(|| reply.get("qr_image_path"))
        .and_then(Value::as_str)
        .map(std::path::PathBuf::from)
        .filter(|path| crate::studio::settings::valid_qr_file(path))
}

fn begin_projection(reply: &Value) -> Value {
    // Never relay a raw CLI response: it may contain login keys or local paths.
    let mut data = Map::new();
    for key in ["reused", "logged_in"] {
        if let Some(v) = reply["data"][key].as_bool() {
            data.insert(key.into(), Value::Bool(v));
        }
    }
    if let Some(path) = qr_path(reply) {
        if let Some(url) = crate::studio::settings::qr_data_url(&path) {
            data.insert("qr_image_url".into(), Value::String(url));
        }
    }
    json!({"data": Value::Object(data)})
}

impl StudioService {
    pub fn edit_account_profile(
        &self,
        id: &str,
        category: &str,
        tags: Vec<String>,
        avatar: &str,
    ) -> Result<()> {
        self.edit_account_profile_with_editorial(id, category, tags, avatar, None)
    }

    /// Save local identity details together with the editorial rule set. A
    /// missing editorial field preserves the existing account rule so older
    /// clients can still update avatars/categories without erasing it.
    pub fn edit_account_profile_with_editorial(
        &self,
        id: &str,
        category: &str,
        tags: Vec<String>,
        avatar: &str,
        editorial: Option<EditorialProfile>,
    ) -> Result<()> {
        let mut account = self
            .store()
            .get_account(id)?
            .ok_or_else(|| FrameError::Conflict("账号已被移除，请刷新页面。".into()))?;
        let category = category.trim();
        let mut labels = Vec::new();
        for tag in tags.iter().map(|v| v.trim()).filter(|v| !v.is_empty()) {
            if !labels.contains(&tag) {
                labels.push(tag);
            }
        }
        if category.chars().count() > 32
            || labels.len() > 12
            || labels.iter().any(|s| s.chars().count() > 24)
        {
            return Err(FrameError::Conflict(
                "分类最多 32 字，最多 12 个标签，每个最多 24 字。".into(),
            ));
        }
        if !avatar.is_empty()
            && (avatar.len() > 65536
                || !avatar
                    .strip_prefix("data:image/jpeg;base64,/9j/")
                    .is_some_and(|s| {
                        s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
                    }))
        {
            return Err(FrameError::Conflict("请重新选择头像图片。".into()));
        }
        account.metadata["category"] = json!(category);
        account.metadata["tags"] = json!(labels);
        account.metadata["local_avatar"] = json!(avatar);
        if let Some(editorial) = editorial {
            let editorial = editorial.normalized();
            editorial.validate()?;
            let old = editorial_from_metadata(&account.metadata);
            if editorial != old {
                account.metadata["editorial"] = json!(editorial);
                // An unstarted approval belongs to the old rules; never let it
                // start after the positioning or attribution has changed.
                for m in self.list_mandates()?.into_iter().filter(|m| {
                    m.spec.account_id == id
                        && matches!(m.status.as_str(), "pending" | "active" | "paused")
                }) {
                    self.change_mandate(&m.id, |m, _| {
                        if matches!(m.status.as_str(), "pending" | "active" | "paused") {
                            m.status = "stopped".into();
                            m.error = "账号定位、内容方向或片尾宣传已更新。旧计划不再继续，请按新定位重新评估。".into();
                        }
                        Ok(())
                    })?;
                }
            }
        }
        account.updated_at = now_rfc3339();
        self.store().upsert_account(&account)
    }

    /// Begin an authorization. If the CLI already holds a valid login, it may
    /// answer `reused=true` without a QR; the UI then adopts/synchronizes that
    /// login. A different account requires explicit `force=true`.
    pub async fn begin_douyin_login(&self, force: bool) -> Result<Value> {
        let client = self.douyin_client()?;
        let reply = client.begin_login_with(force).await.map_err(|_| {
            FrameError::External("抖音扫码登录未能启动，请检查官方 CLI 后重试。".into())
        })?;
        Ok(begin_projection(&reply))
    }

    /// Check the pending scan once. Returns only a state and a UI-safe hint.
    pub async fn poll_douyin_login(&self) -> Result<frameflow_adapters::douyin::DouyinLoginPoll> {
        self.douyin_client()?.poll_login().await
    }

    async fn upsert_official_account(
        &self,
        state: &DouyinAuthState,
        author: Option<&crate::douyin_data::OwnAccount>,
    ) -> Result<Account> {
        let open_id = verified_open_id(state).ok_or_else(|| {
            FrameError::Conflict("未确认有效的官方登录或缺少账号标识，请重新扫码。".into())
        })?;
        let now = now_rfc3339();
        // If the user has already linked this platform identity to a local
        // account (for example an external bridge), refresh that record rather
        // than creating a second card for the same person.
        let linked: Vec<String> = self
            .store()
            .list_accounts()?
            .into_iter()
            .filter(|a| {
                a.platform == "douyin" && a.external_id.as_deref().map(str::trim) == Some(open_id)
            })
            .map(|a| a.id)
            .collect();
        if linked.len() > 1 {
            return Err(FrameError::Conflict(
                "有多个本地账号记录绑定了同一个官方账号标识，无法自动选择；请先清理重复记录。"
                    .into(),
            ));
        }
        let id = linked
            .into_iter()
            .next()
            .unwrap_or_else(|| account_id(open_id));
        let existing = self.store().get_account(&id)?;
        let display_name = author
            .and_then(|a| a.nickname.clone())
            .or_else(|| existing.as_ref().map(|a| a.display_name.clone()))
            .or_else(|| {
                self.cfg()
                    .publishers
                    .douyin
                    .account_name
                    .clone()
                    .filter(|n| !n.trim().is_empty())
            })
            .unwrap_or_else(|| "抖音账号".into());
        let mut metadata = existing
            .as_ref()
            .map(|a| a.metadata.clone())
            .unwrap_or_else(|| json!({}));
        let obj = metadata
            .as_object_mut()
            .ok_or_else(|| FrameError::External("账号元数据格式异常。".into()))?;
        obj.insert("logged_in".into(), json!(true));
        obj.insert(
            "expires_at".into(),
            json!(state.expires_at.as_deref().filter(|date| {
                chrono::DateTime::parse_from_rfc3339(date).is_ok() || date.parse::<u64>().is_ok()
            })),
        );
        obj.insert("reauthorization_required".into(), json!(false));
        obj.insert("source".into(), json!("official_cli"));
        obj.insert(
            "bridge_configured".into(),
            json!(self
                .cfg()
                .publishers
                .external
                .accounts
                .iter()
                .any(|b| b.account_id == id)),
        );
        if let Some(a) = author {
            if let Some(nick) = a.nickname.as_deref().filter(|v| !v.trim().is_empty()) {
                obj.insert("nickname".into(), json!(nick));
            }
            obj.insert("short_id".into(), json!(a.short_id));
            obj.insert("unique_id".into(), json!(a.unique_id));
            obj.insert("avatar_url".into(), json!(a.avatar_url));
            obj.insert("signature".into(), json!(a.signature));
            obj.insert("follower_count".into(), json!(a.follower_count));
        }
        obj.insert("current_official_login".into(), json!(true));
        let account = Account {
            id: id.clone(),
            platform: "douyin".into(),
            display_name,
            external_id: Some(open_id.to_string()),
            credential_status: "active".into(),
            active: true,
            metadata,
            created_at: existing
                .as_ref()
                .map(|a| a.created_at.clone())
                .unwrap_or_else(|| now.clone()),
            updated_at: now,
        };
        self.store().upsert_account(&account)?;
        // The official CLI keeps one current login at a time. Historical
        // accounts remain for ownership/history; only the current one is
        // advertised as the current CLI login.
        for mut other in self.store().list_accounts()? {
            if other.id == id
                || other.metadata.get("source").and_then(Value::as_str) != Some("official_cli")
            {
                continue;
            }
            let Some(obj) = other.metadata.as_object_mut() else {
                continue;
            };
            let was_current = obj.get("current_official_login").and_then(Value::as_bool)
                == Some(true)
                || (obj.get("source").and_then(Value::as_str) == Some("official_cli")
                    && obj.get("logged_in").and_then(Value::as_bool) == Some(true));
            if was_current {
                obj.insert("current_official_login".into(), json!(false));
                obj.insert("logged_in".into(), json!(false));
                other.credential_status = "signed_out".into();
                other.updated_at = now_rfc3339();
                self.store().upsert_account(&other)?;
            }
        }
        self.store().audit(
            "account.refreshed",
            "account",
            &id,
            json!({"logged_in": true, "credential_status": account.credential_status, "source": "official_cli"}),
        )?;
        Ok(account)
    }

    /// Refresh from an already verified state. Used by the explicit
    /// `refresh_douyin_account` path, which reads no extra profile HTTP data.
    pub(super) async fn upsert_official_from_state(
        &self,
        state: &DouyinAuthState,
        author: Option<&crate::douyin_data::OwnAccount>,
    ) -> Result<Account> {
        self.upsert_official_account(state, author).await
    }

    /// After a confirmed scan (or explicit adoption of the CLI's current login),
    /// verify the login again, discover the account's own profile/works and
    /// persist the account. Account registration does not depend on the works
    /// read being permitted; a missing scope becomes a non-fatal warning.
    pub async fn finish_douyin_login(&self) -> Result<Value> {
        let client = self.douyin_client()?;
        let state = client
            .auth_state()
            .await
            .map_err(|_| FrameError::External("无法复查抖音授权状态，请重新诊断。".into()))?;
        let Some(open_id) = verified_open_id(&state) else {
            return Err(FrameError::Conflict(
                "未确认有效的抖音登录态，请重新扫码。".into(),
            ));
        };
        let mut warning = None;
        let (works_loaded, works_count, author) = match self.refresh_own_data("works", 20).await {
            Ok(view) => {
                let works = view.works;
                let valid_author = works
                    .as_ref()
                    .and_then(|s| s.author.as_ref())
                    .filter(|a| a.open_id == open_id)
                    .cloned();
                (
                    works.is_some(),
                    works.as_ref().map_or(0, |s| s.items.len()),
                    valid_author,
                )
            }
            Err(_) => {
                warning = Some(
                    "登录已成功，账号已自动登记；自己的作品暂未读取成功，可到「抖音数据」重试。"
                        .to_string(),
                );
                (false, 0, None)
            }
        };
        let account = self
            .upsert_official_account(&state, author.as_ref())
            .await?;
        let unlinked_accounts: Vec<Value> = self
            .store()
            .list_accounts()?
            .into_iter()
            .filter(|a| a.platform == "douyin" && a.id != account.id && a.external_id.is_none())
            .map(|a| {
                json!({
                    "id": a.id,
                    "display_name": a.display_name,
                    "source": a.metadata.get("source").and_then(Value::as_str).unwrap_or("manual"),
                    "bridge_configured": self.cfg().publishers.external.accounts.iter().any(|b| b.account_id == a.id),
                })
            })
            .collect();
        Ok(json!({
            "data": {"logged_in": true},
            "account": account,
            "works_loaded": works_loaded,
            "works_count": works_count,
            "warning": warning,
            "unlinked_accounts": unlinked_accounts,
        }))
    }

    /// Merge a freshly discovered official login into an existing local
    /// account record after explicit confirmation that both are the same
    /// Douyin account. The original local ID is retained so projects, frozen
    /// publications and any external publishing bridge remain attached.
    pub async fn link_official_account(&self, existing_id: &str) -> Result<Value> {
        let state = self.douyin_client()?.auth_state().await.map_err(|_| {
            FrameError::External("无法确认当前官方登录，请重新扫码后再关联。".into())
        })?;
        let Some(open_id) = verified_open_id(&state) else {
            return Err(FrameError::Conflict(
                "当前官方登录无效，请先重新扫码。".into(),
            ));
        };
        let discovered_id = account_id(open_id);
        if existing_id == discovered_id {
            return Err(FrameError::Validation("无需关联同一个账号记录。".into()));
        }
        let target = self
            .store()
            .get_account(existing_id)?
            .filter(|a| a.platform == "douyin")
            .ok_or_else(|| FrameError::NotFound("要关联的本地账号记录不存在。".into()))?;
        if let Some(other) = target.external_id.as_deref().map(str::trim) {
            if !other.is_empty() && other != open_id {
                return Err(FrameError::Conflict(
                    "该记录已关联另一个平台账号，不能覆盖。请选择正确记录或保持独立。".into(),
                ));
            }
        }
        let discovered = self
            .store()
            .get_account(&discovered_id)?
            .filter(|a| a.metadata.get("source").and_then(Value::as_str) == Some("official_cli"))
            .filter(|a| a.external_id.as_deref() == Some(open_id))
            .filter(|a| a.metadata.get("current_official_login") == Some(&json!(true)))
            .ok_or_else(|| {
                FrameError::Conflict("未找到刚发现的官方账号，请先重新扫码同步。".into())
            })?;
        // Refuse early if the temporary card already owns history. remove_account
        // below also rejects asset, knowledge and active-mandate references.
        if self
            .list_projects()?
            .iter()
            .any(|p| p.target_account_ids.iter().any(|id| id == &discovered_id))
            || self
                .list_publications(None)?
                .iter()
                .any(|p| p.account_id.as_deref() == Some(discovered_id.as_str()))
        {
            return Err(FrameError::Conflict(
                "刚发现的账号记录已经用于项目或发布，不能自动合并；原记录保持独立。".into(),
            ));
        }
        let author = self
            .store()
            .get_douyin_own_cache("works")?
            .and_then(|(_, value)| {
                serde_json::from_value::<crate::douyin_data::OwnDataSnapshot>(value).ok()
            })
            .and_then(|s| s.author)
            .filter(|a| a.open_id == open_id);
        let mut metadata = target.metadata.clone();
        let obj = metadata
            .as_object_mut()
            .ok_or_else(|| FrameError::External("账号元数据格式异常。".into()))?;
        for key in [
            "logged_in",
            "expires_at",
            "reauthorization_required",
            "nickname",
            "short_id",
            "unique_id",
            "avatar_url",
            "signature",
            "follower_count",
            "current_official_login",
        ] {
            if let Some(value) = discovered.metadata.get(key) {
                obj.insert(key.into(), value.clone());
            }
        }
        for key in ["category", "local_avatar", "tags"] {
            if let Some(value) = discovered.metadata.get(key) {
                obj.entry(key).or_insert_with(|| value.clone());
            }
        }
        obj.insert("source".into(), json!("official_cli"));
        obj.insert(
            "bridge_configured".into(),
            json!(self
                .cfg()
                .publishers
                .external
                .accounts
                .iter()
                .any(|b| b.account_id == existing_id)),
        );
        let account = Account {
            id: target.id.clone(),
            platform: "douyin".into(),
            display_name: author
                .and_then(|a| a.nickname)
                .unwrap_or_else(|| discovered.display_name.clone()),
            external_id: Some(open_id.to_string()),
            credential_status: "active".into(),
            active: true,
            metadata,
            created_at: target.created_at,
            updated_at: now_rfc3339(),
        };
        // Preflight all references by removing the temporary record first.
        // If saving the original record then fails, try to restore the temp one;
        // the original target was not modified yet.
        self.remove_account(&discovered_id)?;
        if self.store().upsert_account(&account).is_err() {
            let _ = self.store().upsert_account(&discovered);
            return Err(FrameError::External(
                "关联账号时保存失败，原记录未改动；请重试。".into(),
            ));
        }
        self.store().audit(
            "account.official_linked",
            "account",
            &account.id,
            json!({"from_temp_id": discovered_id}),
        )?;
        Ok(json!({"account": account}))
    }
}
