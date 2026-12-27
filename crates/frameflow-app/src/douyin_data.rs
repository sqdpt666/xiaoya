//! Own Douyin data comes from the user's installed `douyin-open-cli` (read-only
//! commands). TikHub is only for explicitly chosen external benchmarks/trends.
//! Official snapshots are local cache rows, never new publications or media.
use crate::{StudioService, TikhubQueryRequest, TikhubResult};
use chrono::{DateTime, Utc};
use frameflow_adapters::tikhub::TikhubQuery;
use frameflow_core::error::{FrameError, Result};
use frameflow_core::util::now_rfc3339;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnWork {
    pub id: String,
    pub title: String,
    pub description: String,
    pub published_at: Option<String>,
    pub cover_url: Option<String>,
    /// Official list may omit some counters. None means unknown, NEVER zero.
    pub likes: Option<u64>,
    pub comments: Option<u64>,
    pub shares: Option<u64>,
    pub favorites: Option<u64>,
    /// Not returned by the official list; do not guess.
    pub views: Option<u64>,
    pub follower_change: Option<u64>,
    pub is_video: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnAccount {
    pub open_id: String,
    pub nickname: Option<String>,
    pub short_id: Option<String>,
    pub unique_id: Option<String>,
    pub avatar_url: Option<String>,
    pub signature: Option<String>,
    pub follower_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnDataSnapshot {
    pub kind: String,
    pub fetched_at: String,
    pub items: Vec<OwnWork>,
    pub author: Option<OwnAccount>,
    pub has_more: bool,
    pub filter_reason: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnDataStatus {
    pub available: bool,
    pub cli_detail: String,
    pub work_count: usize,
    pub works_fetched_at: Option<String>,
    pub favorites_fetched_at: Option<String>,
    pub favorite_count: Option<usize>,
    pub missing_metrics: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnDataView {
    pub status: OwnDataStatus,
    pub works: Option<OwnDataSnapshot>,
    pub favorites: Option<OwnDataSnapshot>,
}

fn timestamp(raw: &Value) -> Option<String> {
    raw.as_i64()
        .or_else(|| raw.as_u64().and_then(|v| i64::try_from(v).ok()))
        .filter(|v| *v > 0)
        .and_then(|v| DateTime::<Utc>::from_timestamp(v, 0))
        .map(|date| date.to_rfc3339())
}

fn count(raw: &Value) -> Option<u64> {
    raw.as_u64()
        .or_else(|| {
            raw.as_i64()
                .filter(|v| *v >= 0)
                .and_then(|v| u64::try_from(v).ok())
        })
        .or_else(|| raw.as_str()?.parse::<u64>().ok())
}

fn base_author(item: &Value) -> Option<&Value> {
    item.get("RelatedUserInfo")?
        .as_object()?
        .values()
        .find_map(|v| v.get("BaseInfo"))
}

/// Normalize only what the official response actually returned. Open APIs
/// can change shape, so a missing list/counter is reported, not invented.
pub fn normalize_own_response(kind: &str, raw: &Value) -> Result<OwnDataSnapshot> {
    if raw.get("ok").and_then(Value::as_bool) == Some(false) {
        return Err(FrameError::External(
            "官方 CLI 返回 ok=false，未更新自有数据；请重新读取授权与权限。".into(),
        ));
    }
    let data = &raw["data"]["data"];
    let list = if kind == "favorites" {
        data.get("Items")
    } else {
        data.get("AwemeList")
    }
    .and_then(Value::as_array)
    .ok_or_else(|| {
        FrameError::External(
            "官方 CLI 没有返回预期的自有数据列表，未用空列表覆盖已有快照。请更新官方 CLI 后重试。"
                .into(),
        )
    })?;
    let mut author: Option<OwnAccount> = None;
    let mut unique = std::collections::HashMap::new();
    for item in list {
        let Some(info) = item.get("ItemInfo") else {
            continue;
        };
        let Some(base) = info.get("BaseInfo") else {
            continue;
        };
        let Some(id) = base
            .get("Id")
            .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse::<u64>().ok()))
        else {
            continue;
        };
        let id = id.to_string();
        if let Some(author_info) = base_author(item) {
            let candidate = OwnAccount {
                open_id: author_info["OpenId"].as_str().unwrap_or("").to_string(),
                nickname: author_info["Nickname"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_string),
                short_id: author_info["ShortId"]
                    .as_u64()
                    .map(|v| v.to_string())
                    .or_else(|| author_info["ShortId"].as_str().map(str::to_string)),
                unique_id: author_info["UniqueId"]
                    .as_str()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned),
                avatar_url: [
                    "/AvatarThumb/UrlList/0",
                    "/AvatarMedium/UrlList/0",
                    "/AvatarUrl",
                ]
                .iter()
                .filter_map(|p| author_info.pointer(p)?.as_str())
                .find(|s| s.starts_with("https://") && s.len() <= 4096)
                .map(str::to_owned),
                signature: author_info["Signature"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_string),
                follower_count: count(&author_info["FollowerCountI64"]),
            };
            if author
                .as_ref()
                .is_none_or(|current| current.open_id.is_empty() && !candidate.open_id.is_empty())
            {
                author = Some(candidate);
            }
        }
        let title = base
            .get("ItemTitle")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let desc = base
            .get("Desc")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let cover = info
            .pointer("/VideoInfo/Cover/UrlList/0")
            .and_then(Value::as_str)
            .or_else(|| info.pointer("/Images/0/UrlList/0").and_then(Value::as_str))
            .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
            .map(str::to_string);
        let stats = info.get("StatisticsInfo").filter(|v| v.is_object());
        let stat = |key: &str| stats.and_then(|s| count(&s[key]));
        unique.insert(
            id.clone(),
            OwnWork {
                id,
                title: if title.is_empty() {
                    desc.lines()
                        .next()
                        .unwrap_or("无标题作品")
                        .chars()
                        .take(80)
                        .collect()
                } else {
                    title
                },
                description: desc,
                published_at: timestamp(&base["CreateTime"]),
                cover_url: cover,
                likes: stat("DiggCountI64"),
                comments: stat("CommentCountI64"),
                shares: stat("ShareCountI64"),
                favorites: stat("CollectCount"),
                views: count(&info["VideoInfo"]["Statistics"]["PlayCount"]),
                follower_change: None,
                is_video: info.get("Images").and_then(Value::as_array).is_none(),
            },
        );
    }
    let mut items: Vec<OwnWork> = unique.into_values().collect();
    items.sort_by(|a, b| {
        b.published_at
            .cmp(&a.published_at)
            .then_with(|| b.id.cmp(&a.id))
    });
    Ok(OwnDataSnapshot {
        kind: kind.to_string(),
        fetched_at: now_rfc3339(),
        items,
        author,
        has_more: data["HasMore"].as_bool().unwrap_or(false),
        filter_reason: data.get("FilterReason").cloned().unwrap_or(Value::Null),
    })
}

impl StudioService {
    fn own_client(&self) -> Result<frameflow_adapters::douyin::DouyinClient> {
        let cfg = self.cfg();
        if !cfg.publishers.douyin.enabled && cfg.publishers.douyin.program.is_none() {
            return Err(FrameError::Capability(
                "请先启用官方抖音 CLI（publishers.douyin.enabled）或指定本机 douyin-open-cli 程序。读取自有数据不需要 TikHub。".into(),
            ));
        }
        // Reading your own public data does not use an external publisher bridge.
        // A disabled CLI with an explicitly configured program is still usable.
        if cfg.publishers.douyin.program.is_none() {
            frameflow_adapters::douyin::DouyinClient::new(&cfg.publishers.douyin)
        } else {
            let mut config = cfg.publishers.douyin.clone();
            config.enabled = true;
            frameflow_adapters::douyin::DouyinClient::new(&config)
        }
    }

    pub fn own_data(&self) -> Result<OwnDataView> {
        let works: Option<OwnDataSnapshot> = self
            .store
            .get_douyin_own_cache("works")?
            .and_then(|(_, value)| serde_json::from_value(value).ok());
        let favorites: Option<OwnDataSnapshot> = self
            .store
            .get_douyin_own_cache("favorites")?
            .and_then(|(_, value)| serde_json::from_value(value).ok());
        let available = self.own_client().is_ok();
        let detail = if available {
            "自有数据由本机 douyin-open-cli 只读获取；不需要 TikHub Key。".to_string()
        } else {
            "未找到可用的官方抖音 CLI，请检查安装或 publishers.douyin.program。".to_string()
        };
        let missing_metrics = match &works {
            None => vec!["自有作品".into()],
            Some(works) => [
                ("播放量", works.items.iter().any(|w| w.views.is_none())),
                (
                    "粉丝净增",
                    works.items.iter().any(|w| w.follower_change.is_none()),
                ),
                (
                    "部分互动计数",
                    works
                        .items
                        .iter()
                        .any(|w| w.likes.is_none() || w.comments.is_none() || w.shares.is_none()),
                ),
            ]
            .into_iter()
            .filter_map(|(name, missing)| missing.then(|| name.into()))
            .collect(),
        };
        Ok(OwnDataView {
            status: OwnDataStatus {
                available,
                cli_detail: detail,
                work_count: works.as_ref().map_or(0, |s| s.items.len()),
                works_fetched_at: works.as_ref().map(|s| s.fetched_at.clone()),
                favorites_fetched_at: favorites.as_ref().map(|s| s.fetched_at.clone()),
                favorite_count: favorites.as_ref().map(|s| s.items.len()),
                missing_metrics,
            },
            works,
            favorites,
        })
    }

    pub async fn refresh_own_data(&self, kind: &str, count: u32) -> Result<OwnDataView> {
        let client = self.own_client()?;
        let kind = match kind {
            "works" | "favorites" => kind,
            _ => {
                return Err(FrameError::Validation(
                    "自有数据仅支持 works 或 favorites。".into(),
                ))
            }
        };
        // Persist atomically only after a successful, parsed official reply.
        let raw = if kind == "works" {
            client.list_videos(count).await?
        } else {
            client.list_favorites(count).await?
        };
        let snapshot = normalize_own_response(kind, &raw)?;
        self.store.upsert_douyin_own_cache(
            kind,
            &snapshot.fetched_at,
            &serde_json::to_value(&snapshot)?,
        )?;
        self.store.audit(
            "douyin.own_read",
            "douyin_own_cache",
            kind,
            json!({"source":"douyin-open-cli","items":snapshot.items.len()}),
        )?;
        self.own_data()
    }

    pub fn clear_own_data(&self) -> Result<usize> {
        let removed = self.store.clear_douyin_own_cache()?;
        self.store.audit(
            "douyin.own_cache_cleared",
            "douyin_own_cache",
            "all",
            json!({"removed":removed}),
        )?;
        Ok(removed)
    }

    /// Own account posts and interaction snapshots. A submission record from
    /// this workspace gives the snapshots a task-local project identity.
    /// Metrics the official API does not return remain absent for manual input.
    pub async fn collect_own_performance(
        &self,
        m: &crate::mandates::Mandate,
        date: chrono::NaiveDate,
    ) -> Result<()> {
        let view = self.refresh_own_data("works", 20).await?;
        let snapshot = view
            .works
            .ok_or_else(|| FrameError::External("官方 CLI 未返回自有作品数据。".into()))?;
        let mut mapping = std::collections::HashMap::new();
        for pub_item in self.list_publications(None)? {
            if pub_item.status != frameflow_core::models::PublishStatus::Submitted
                || pub_item.account_id.as_ref() != Some(&m.spec.account_id)
            {
                continue;
            }
            if let Some(remote_id) = pub_item.remote_id {
                // The same numeric work may have multiple local retries. Prefer
                // a project whose owner is the current mandate; never another user's task.
                let owned = m
                    .days
                    .iter()
                    .any(|d| d.projects.contains(&pub_item.project_id));
                if owned || !mapping.contains_key(&remote_id) {
                    mapping.insert(remote_id, pub_item.project_id);
                }
            }
        }
        let mut records = Vec::new();
        for work in snapshot.items.iter().take(20) {
            let Some(project_id) = mapping.get(&work.id).cloned() else {
                continue;
            };
            records.push((project_id, work));
        }
        let source = format!(
            "官方 CLI 自有作品快照 · {} 条（{}）",
            snapshot.items.len(),
            snapshot.fetched_at
        );
        self.change_mandate(&m.id, |x, _| {
            x.active(date)?;
            let day = x.days.last_mut().unwrap();
            day.sync_started = true;
            day.sources.push(source);
            for (project_id, work) in records {
                x.record(
                    crate::mandates::Record {
                        project_id: Some(project_id),
                        views: work.views,
                        likes: work.likes,
                        comments: work.comments,
                        follows: work.follower_change,
                        note: "官方 CLI 自有作品快照".into(),
                        ..Default::default()
                    },
                    date,
                )?;
            }
            Ok(())
        })?;
        Ok(())
    }

    /// External benchmarks only. Any TikHub request requires the user's own
    /// configured Key, even if it could be answered from an old cache left by
    /// an earlier configuration. Missing Key => no network, no cached query.
    pub async fn external_lookup(&self, request: TikhubQueryRequest) -> Result<TikhubResult> {
        if !self.tikhub_status()?.configured {
            return Err(FrameError::Capability(format!(
                "TikHub 仅用于别人/公开外部数据，需你主动配置自己的 API Key（环境变量 {}）后才会启用。自己的作品、收藏和互动请使用官方 CLI，不需要 TikHub。",
                self.cfg().tikhub.api_key_env
            )));
        }
        let query = crate::studio::build_tikhub_query(&request)?;
        if matches!(
            query,
            TikhubQuery::UserProfile { .. } | TikhubQuery::UserVideos { .. }
        ) {
            let own_ids: Vec<String> = self
                .list_accounts()?
                .into_iter()
                .filter_map(|a| a.external_id)
                .filter_map(|id| {
                    id.split_whitespace()
                        .find(|v| v.starts_with("MS4w"))
                        .map(str::to_string)
                })
                .collect();
            let own_sec = request.sec_user_id.as_deref().map(str::trim).unwrap_or("");
            if !own_sec.is_empty() && own_ids.iter().any(|id| id == own_sec) {
                return Err(FrameError::Validation(
                    "这是已登记的本机账号。自己的资料、作品和互动请用官方 CLI 的「我的数据」，不要使用 TikHub。外部对标账号可继续查询。".into(),
                ));
            }
        }
        self.tikhub_lookup(request).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_real_own_shape_without_inventing_views_or_zeroes() {
        let raw = json!({"ok":true,"data":{"data":{"HasMore":false,"FilterReason":{},"AwemeList":[
            {"ItemInfo":{"BaseInfo":{"Id":7720460393776287027_i64,"ItemTitle":"标题","Desc":"描述","CreateTime":1797559769_i64,"OpenUserId":"owner"},
             "StatisticsInfo":{"DiggCountI64":6,"CommentCountI64":1,"ShareCountI64":2,"CollectCount":3},
             "VideoInfo":{"Cover":{"UrlList":["https://example.test/cover.jpg"]}}},"RelatedUserInfo":{"x":{"BaseInfo":{"OpenId":"owner","Nickname":"昵称"}}}},
            {"ItemInfo":{"BaseInfo":{"Id":7719473264258551074_i64,"Desc":"图片作品","CreateTime":1797500000_i64},"Images":[{"UrlList":["https://example.test/image.jpg"]}]},"RelatedUserInfo":{"x":{"BaseInfo":{"OpenId":"owner"}}}}
        ]}}});
        let s = normalize_own_response("works", &raw).unwrap();
        assert_eq!(s.items.len(), 2);
        let first = s.items.iter().find(|w| w.title == "标题").unwrap();
        assert_eq!(
            (
                first.views,
                first.likes,
                first.comments,
                first.shares,
                first.favorites
            ),
            (None, Some(6), Some(1), Some(2), Some(3))
        );
        assert_eq!(
            first.cover_url.as_deref(),
            Some("https://example.test/cover.jpg")
        );
        assert!(first
            .published_at
            .as_deref()
            .unwrap()
            .starts_with("2026-12-18"));
        let second = s.items.iter().find(|w| w.title == "图片作品").unwrap();
        assert_eq!(second.likes, None);
        assert!(!second.is_video);
        assert_eq!(s.author.unwrap().nickname.as_deref(), Some("昵称"));
        assert!(normalize_own_response(
            "works",
            &json!({"ok":true,"data":{"data":{"AwemeList":[{"weird":1}]}}})
        )
        .unwrap()
        .items
        .is_empty());
        assert!(normalize_own_response("works", &json!({"ok":true,"data":{"data":{}}})).is_err());
        assert!(normalize_own_response("works", &json!({"ok":false})).is_err());
    }
}
