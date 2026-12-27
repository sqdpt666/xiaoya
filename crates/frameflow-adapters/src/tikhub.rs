//! TikHub Douyin App V3 adapter.
//!
//! Fixed read-only App V3 GET endpoints:
//! * `/api/v1/douyin/app/v3/fetch_hot_search_list` — daily trend candidates
//!
//! * `/api/v1/douyin/app/v3/fetch_one_video` — work details by `aweme_id`
//! * `/api/v1/douyin/app/v3/handler_user_profile` — user profile by `sec_user_id`
//! * `/api/v1/douyin/app/v3/fetch_user_post_videos` — user homepage works
//! * `/api/v1/douyin/app/v3/fetch_video_comments` — works' comments
//!
//! Docs: <https://docs.tikhub.io/186826219e0>. The user's own TikHub token is
//! read from an environment variable only; it is never accepted from a query,
//! never persisted, and never included in an error message.

use frameflow_core::config::TikhubConfig;
use frameflow_core::error::{FrameError, Result};
use serde_json::{json, Value};
use std::time::Duration;

pub const TIKHUB_DOCS_URL: &str = "https://docs.tikhub.io/186826219e0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TikhubQuery {
    HotSearch,
    Video {
        aweme_id: String,
    },
    UserProfile {
        sec_user_id: String,
    },
    UserVideos {
        sec_user_id: String,
        max_cursor: u64,
        count: u32,
        sort_type: u32,
        channel: String,
    },
    VideoComments {
        aweme_id: String,
        cursor: u64,
        count: u32,
    },
}

impl TikhubQuery {
    pub fn video(aweme_id: &str) -> Result<Self> {
        Ok(Self::Video {
            aweme_id: normalize_aweme_id(aweme_id)?,
        })
    }

    pub fn user_profile(sec_user_id: &str) -> Result<Self> {
        Ok(Self::UserProfile {
            sec_user_id: normalize_sec_user_id(sec_user_id)?,
        })
    }

    pub fn user_videos(
        sec_user_id: &str,
        max_cursor: u64,
        count: u32,
        sort_type: u32,
        channel: &str,
    ) -> Result<Self> {
        let sec_user_id = normalize_sec_user_id(sec_user_id)?;
        let count = normalize_count(count, 20)?;
        if sort_type > 1 {
            return Err(FrameError::Validation(
                "sort_type 只能是 0（最新排序）或 1（最热排序）。".into(),
            ));
        }
        let channel = channel.trim().to_ascii_lowercase();
        if channel.is_empty() {
            // Treat an omitted/blank channel as the documented default.
            return Ok(Self::UserVideos {
                sec_user_id,
                max_cursor,
                count,
                sort_type,
                channel: "normal".into(),
            });
        }
        if !matches!(channel.as_str(), "normal" | "lite") {
            return Err(FrameError::Validation(
                "channel 只能是 normal（正常版）或 lite（极速版）。".into(),
            ));
        }
        Ok(Self::UserVideos {
            sec_user_id,
            max_cursor,
            count,
            sort_type,
            channel,
        })
    }

    pub fn video_comments(aweme_id: &str, cursor: u64, count: u32) -> Result<Self> {
        Ok(Self::VideoComments {
            aweme_id: normalize_aweme_id(aweme_id)?,
            cursor,
            count: normalize_count(count, 20)?,
        })
    }

    /// Stable operation name used in cache keys, API responses and audit logs.
    pub fn operation(&self) -> &'static str {
        match self {
            Self::HotSearch => "hot_search",
            Self::Video { .. } => "video",
            Self::UserProfile { .. } => "user_profile",
            Self::UserVideos { .. } => "user_videos",
            Self::VideoComments { .. } => "video_comments",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::HotSearch => "热搜榜",
            Self::Video { .. } => "作品详情",
            Self::UserProfile { .. } => "用户资料",
            Self::UserVideos { .. } => "用户主页作品",
            Self::VideoComments { .. } => "作品评论",
        }
    }

    /// Fixed TikHub Douyin App V3 path (never accepts a caller-supplied URL).
    pub fn endpoint(&self) -> &'static str {
        match self {
            Self::HotSearch => "/api/v1/douyin/app/v3/fetch_hot_search_list",
            Self::Video { .. } => "/api/v1/douyin/app/v3/fetch_one_video",
            Self::UserProfile { .. } => "/api/v1/douyin/app/v3/handler_user_profile",
            Self::UserVideos { .. } => "/api/v1/douyin/app/v3/fetch_user_post_videos",
            Self::VideoComments { .. } => "/api/v1/douyin/app/v3/fetch_video_comments",
        }
    }

    /// Normalized parameters. Defaults are always materialized so a request
    /// using defaults and one repeating the defaults explicitly share a cache
    /// entry. The JSON object is used both for cache identity and display.
    pub fn params(&self) -> Value {
        match self {
            Self::HotSearch => json!({}),
            Self::Video { aweme_id } => json!({ "aweme_id": aweme_id }),
            Self::UserProfile { sec_user_id } => json!({ "sec_user_id": sec_user_id }),
            Self::UserVideos {
                sec_user_id,
                max_cursor,
                count,
                sort_type,
                channel,
            } => json!({
                "sec_user_id": sec_user_id,
                "max_cursor": max_cursor,
                "count": count,
                "sort_type": sort_type,
                "channel": channel,
            }),
            Self::VideoComments {
                aweme_id,
                cursor,
                count,
            } => json!({ "aweme_id": aweme_id, "cursor": cursor, "count": count }),
        }
    }

    /// HTTP query parameters in the same normalized shape as `params()`.
    pub fn query_pairs(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::HotSearch => Vec::new(),
            Self::Video { aweme_id } => vec![("aweme_id", aweme_id.clone())],
            Self::UserProfile { sec_user_id } => vec![("sec_user_id", sec_user_id.clone())],
            Self::UserVideos {
                sec_user_id,
                max_cursor,
                count,
                sort_type,
                channel,
            } => vec![
                ("sec_user_id", sec_user_id.clone()),
                ("max_cursor", max_cursor.to_string()),
                ("count", count.to_string()),
                ("sort_type", sort_type.to_string()),
                ("channel", channel.clone()),
            ],
            Self::VideoComments {
                aweme_id,
                cursor,
                count,
            } => vec![
                ("aweme_id", aweme_id.clone()),
                ("cursor", cursor.to_string()),
                ("count", count.to_string()),
            ],
        }
    }
}

fn normalize_aweme_id(raw: &str) -> Result<String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(FrameError::Validation(
            "作品 ID（aweme_id）不能为空。".into(),
        ));
    }
    if value.len() > 32 || !value.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(FrameError::Validation(
            "作品 ID（aweme_id）必须是纯数字（可来自抖音作品/分享链接，最多 32 位）。".into(),
        ));
    }
    Ok(value.to_string())
}

fn normalize_sec_user_id(raw: &str) -> Result<String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(FrameError::Validation(
            "用户 sec_user_id 不能为空。可从用户主页链接或作品详情中的作者信息获取。".into(),
        ));
    }
    if value.len() > 512
        || !value.chars().all(|ch| ch.is_ascii_graphic())
        || value.chars().any(|ch| ch.is_ascii_whitespace())
    {
        return Err(FrameError::Validation(
            "sec_user_id 格式无效：应为 TikHub 要求的 ASCII 标识（不要传入昵称、抖音号或整段链接）。"
                .into(),
        ));
    }
    Ok(value.to_string())
}

fn normalize_count(raw: u32, default: u32) -> Result<u32> {
    let count = if raw == 0 { default } else { raw };
    if count > 20 {
        return Err(FrameError::Validation(
            "count 不能超过 20（TikHub 文档建议使用默认值 20）。".into(),
        ));
    }
    Ok(count)
}

/// Thin HTTP client for the four App V3 endpoints. Cache lookup and persistence
/// deliberately live in the application layer (`StudioService`).
pub struct TikhubClient {
    config: TikhubConfig,
    client: reqwest::Client,
    api_key: Option<String>,
}

impl TikhubClient {
    pub fn new(config: &TikhubConfig) -> Result<Self> {
        let base = config.base_url.trim().trim_end_matches('/');
        let parsed = reqwest::Url::parse(base).map_err(|err| {
            FrameError::Validation(format!(
                "tikhub.base_url 配置无效：{err}。默认应为 https://api.tikhub.io"
            ))
        })?;
        if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
            return Err(FrameError::Validation(
                "tikhub.base_url 必须是 http(s) 地址，默认应为 https://api.tikhub.io。".into(),
            ));
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs.max(1)))
            .user_agent(format!("FrameFlow/{}", frameflow_core::VERSION))
            .build()
            .map_err(|err| FrameError::External(format!("无法初始化 TikHub HTTP 客户端：{err}")))?;
        let env_name = config.api_key_env.trim();
        let api_key = if env_name.is_empty() {
            None
        } else {
            std::env::var(env_name)
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .filter(|value| value.chars().all(|c| c.is_ascii_graphic()))
        };
        Ok(Self {
            config: config.clone(),
            client,
            api_key,
        })
    }

    pub fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    /// Execute one GET request. A missing token fails before any network I/O.
    /// Successful responses are returned raw; cache handling is the caller's job.
    pub async fn fetch(&self, query: &TikhubQuery) -> Result<Value> {
        let token = self.api_key.as_deref().ok_or_else(|| {
            FrameError::Capability(format!(
                "尚未配置 TikHub API Token：请在环境变量 `{}` 中设置你自己的 TikHub Token 后重启工作台/CLI（Token 不写入配置、数据库或日志）。",
                self.config.api_key_env
            ))
        })?;
        let url = format!(
            "{}{}",
            self.config.base_url.trim().trim_end_matches('/'),
            query.endpoint()
        );
        let response = self
            .client
            .get(&url)
            .bearer_auth(token)
            .header(reqwest::header::ACCEPT, "application/json")
            .query(&query.query_pairs())
            .send()
            .await
            .map_err(|err| {
                FrameError::External(format!(
                    "TikHub 请求失败（{} {}）：{}。没有缓存结果，请检查网络或 base_url 后重试。",
                    query.operation(),
                    query.endpoint(),
                    err.without_url()
                ))
            })?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| FrameError::External(format!("TikHub 响应读取失败：{err}")))?;
        let body: Value = serde_json::from_str(&text).map_err(|_| {
            FrameError::External(format!(
                "TikHub 返回了无法解析的响应（HTTP {}）：{}",
                status.as_u16(),
                truncate_message(&text, 220)
            ))
        })?;
        let code = body.get("code").and_then(|value| {
            value
                .as_i64()
                .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        });
        if !status.is_success() || matches!(code, Some(code) if code != 200) {
            let message = body
                .get("message_zh")
                .and_then(Value::as_str)
                .filter(|text| !text.trim().is_empty())
                .or_else(|| body.get("message").and_then(Value::as_str))
                .or_else(|| body.get("detail").and_then(Value::as_str))
                .unwrap_or("上游返回错误");
            let hint = match status.as_u16() {
                401 | 403 => "。请检查 TikHub Token 是否正确、是否失效。",
                402 | 429 => "。可能是 TikHub 额度不足或请求被限流，请检查账户额度。",
                422 => "。请检查 aweme_id、sec_user_id 等参数格式。",
                _ => "",
            };
            let message = message.to_string();
            let safe_message = if let Some(token) = &self.api_key {
                if !token.is_empty() && message.contains(token.as_str()) {
                    "上游错误文本已隐藏"
                } else {
                    message.as_str()
                }
            } else {
                message.as_str()
            };
            return Err(FrameError::External(format!(
                "TikHub 请求失败（HTTP {}，code {}）：{}{}",
                status.as_u16(),
                code.map(|value| value.to_string())
                    .unwrap_or_else(|| "—".into()),
                truncate_message(safe_message, 300),
                hint
            )));
        }
        Ok(body)
    }
}

fn truncate_message(text: &str, max_chars: usize) -> String {
    let cleaned = text.trim().replace(['\r', '\n'], " ");
    let mut chars: Vec<char> = cleaned.chars().collect();
    if chars.len() > max_chars {
        chars.truncate(max_chars);
        format!("{}…", chars.into_iter().collect::<String>())
    } else {
        chars.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_defaults_and_keeps_them_in_cache_params() {
        let videos = TikhubQuery::user_videos(" MS4wLjABAAAA_test ", 0, 0, 0, "").unwrap();
        assert_eq!(videos.operation(), "user_videos");
        assert_eq!(
            videos.endpoint(),
            "/api/v1/douyin/app/v3/fetch_user_post_videos"
        );
        assert_eq!(videos.params()["sec_user_id"], "MS4wLjABAAAA_test");
        assert_eq!(videos.params()["max_cursor"], 0);
        assert_eq!(videos.params()["count"], 20);
        assert_eq!(videos.params()["sort_type"], 0);
        assert_eq!(videos.params()["channel"], "normal");
        let pairs = videos.query_pairs();
        assert!(pairs.contains(&("count", "20".into())));
        assert!(pairs.contains(&("channel", "normal".into())));

        let comments = TikhubQuery::video_comments(" 7448118827402972455 ", 0, 0).unwrap();
        assert_eq!(comments.params()["aweme_id"], "7448118827402972455");
        assert_eq!(comments.params()["count"], 20);
    }

    #[test]
    fn rejects_invalid_identifiers_and_out_of_range_values() {
        assert!(matches!(
            TikhubQuery::video("abc"),
            Err(FrameError::Validation(_))
        ));
        assert!(matches!(
            TikhubQuery::video(""),
            Err(FrameError::Validation(_))
        ));
        assert!(matches!(
            TikhubQuery::user_profile("张三 不是 sec_user_id"),
            Err(FrameError::Validation(_))
        ));
        assert!(matches!(
            TikhubQuery::user_videos("MS4wLjABAAAA_test", 0, 21, 0, "normal"),
            Err(FrameError::Validation(_))
        ));
        assert!(matches!(
            TikhubQuery::user_videos("MS4wLjABAAAA_test", 0, 20, 2, "normal"),
            Err(FrameError::Validation(_))
        ));
        assert!(matches!(
            TikhubQuery::user_videos("MS4wLjABAAAA_test", 0, 20, 0, "other"),
            Err(FrameError::Validation(_))
        ));
        assert!(matches!(
            TikhubQuery::video_comments("7448118827402972455", 0, 99),
            Err(FrameError::Validation(_))
        ));
        assert_eq!(
            TikhubQuery::video(" 7448118827402972455 ")
                .unwrap()
                .params()["aweme_id"],
            "7448118827402972455"
        );
        assert_eq!(
            TikhubQuery::user_videos("MS4wLjABAAAA_test", 3, 10, 1, "LITE")
                .unwrap()
                .params()["channel"],
            "lite"
        );
    }

    #[test]
    fn missing_token_fails_closed_before_network_and_never_echoes_token() {
        let mut config = TikhubConfig::default();
        config.api_key_env = "FRAMEFLOW_TEST_TIKHUB_SURELY_ABSENT_TOKEN".into();
        config.base_url = "http://127.0.0.1:9".into();
        let client = TikhubClient::new(&config).unwrap();
        assert!(!client.is_configured());
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let error = runtime
            .block_on(client.fetch(&TikhubQuery::video("7448118827402972455").unwrap()))
            .unwrap_err();
        assert!(matches!(error, FrameError::Capability(_)), "{error}");
        assert!(error
            .to_string()
            .contains("FRAMEFLOW_TEST_TIKHUB_SURELY_ABSENT_TOKEN"));
    }

    #[test]
    fn rejects_non_http_base_urls() {
        let mut config = TikhubConfig::default();
        config.base_url = "file:///C:/secrets".into();
        assert!(matches!(
            TikhubClient::new(&config),
            Err(FrameError::Validation(_))
        ));
    }
}
