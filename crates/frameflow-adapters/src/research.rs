//! Free-first topic research sources.
//!
//! TikHub is intentionally only one selectable provider (and lives behind its
//! own opt-in switch in the application layer). This module implements the
//! zero-key offline pool and a small dependency-free RSS/Atom reader for
//! operator-chosen feeds (official labs/journals, arXiv, etc.). Feed contents
//! are untrusted data: they are parsed as plain text, never executed, and
//! never treated as verified facts. Commercial use must check each feed's
//! terms; Bing News RSS restricts its output to personal non-commercial use
//! and is deliberately not a default.

use frameflow_core::config::{ResearchConfig, ResearchSourceKind};
use frameflow_core::error::{FrameError, Result};
use frameflow_core::util::now_rfc3339;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrendItem {
    pub rank: usize,
    pub title: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub hot_value: Option<u64>,
    pub source: String,
    #[serde(default)]
    pub published_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrendDigest {
    pub source: ResearchSourceKind,
    pub source_label: String,
    pub query: String,
    pub fetched_at: String,
    pub items: Vec<TrendItem>,
    pub note: String,
}

pub struct ResearchClient {
    config: ResearchConfig,
    client: reqwest::Client,
}

impl ResearchClient {
    pub fn new(config: &ResearchConfig) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs.max(1)))
            .user_agent(format!("FrameFlow/{}", frameflow_core::VERSION))
            .build()
            .map_err(|err| FrameError::External(format!("无法初始化研究数据源客户端：{err}")))?;
        Ok(Self {
            config: config.clone(),
            client,
        })
    }

    pub async fn fetch(&self, query: &str) -> Result<TrendDigest> {
        let query = query.trim();
        match self.config.source {
            ResearchSourceKind::Builtin => Ok(self.builtin(query)),
            ResearchSourceKind::Rss => self.fetch_rss(query).await,
            ResearchSourceKind::Tikhub => Err(FrameError::Capability(
                "TikHub 数据源由应用层调用，以便经过开关、密钥和本地缓存校验。".into(),
            )),
        }
    }

    fn builtin(&self, query: &str) -> TrendDigest {
        let templates: [(&str, &str); 10] = [
            (
                "让 AI 改稿前，先把任务、对象和验收标准说清楚",
                "用一个具体改稿任务，演示三段式指令：现状、目标、怎么判断合格。",
            ),
            (
                "AI 输出怎么查错：先找结论，再找证据",
                "把一段 AI 回答拆成事实、推理和待确认项，逐项对照原始材料。",
            ),
            (
                "同一个任务，怎样公平比较两个 AI 的结果",
                "控制输入、评判标准和输出格式，只改变模型或提示词中的一个变量。",
            ),
            (
                "把长文档交给 AI 前，先做这三步整理",
                "去重、标日期、划清哪些内容可公开，再让 AI 做摘要或提取。",
            ),
            (
                "为什么 AI 越自信，越要你补上原始资料",
                "从一句没有出处的结论出发，演示如何要求 AI 标注依据和未知项。",
            ),
            (
                "用 AI 做会议纪要：保留决定，删掉寒暄",
                "给出固定提取模板：决定、负责人、截止时间、未决问题。",
            ),
            (
                "不会写提示词，先把需求拆成这四格",
                "任务、材料、限制、验收标准四格填完，再让 AI 输出第一版。",
            ),
            (
                "让 AI 做表格整理，先给它看三行样例",
                "用输入、处理规则和期望输出各一行示例，减少格式跑偏。",
            ),
            (
                "AI 给出的方案能不能用？用一张检查表决定",
                "从正确性、可执行性、成本和风险四个维度打分，再决定是否采用。",
            ),
            (
                "把重复工作交给 AI：先画出流程，再谈自动化",
                "用触发条件、输入、处理、检查、交付五步找出真正值得自动化的环节。",
            ),
        ];
        let selected: Vec<_> = if query.is_empty() {
            templates.iter().collect()
        } else {
            let lowered = query.to_lowercase();
            let terms: Vec<&str> = lowered
                .split(|c: char| !c.is_alphanumeric())
                .filter(|term| term.chars().count() >= 2)
                .collect();
            let mut matched: Vec<_> = templates
                .iter()
                .filter(|(title, summary)| {
                    let hay = format!("{title} {summary}").to_lowercase();
                    terms.iter().any(|term| hay.contains(term))
                })
                .collect();
            if matched.is_empty() {
                matched = templates.iter().collect();
            }
            matched
        };
        let items = selected
            .into_iter()
            .take(self.config.max_items.clamp(1, 30))
            .enumerate()
            .map(|(index, (title, summary))| TrendItem {
                rank: index + 1,
                title: (*title).into(),
                summary: Some((*summary).into()),
                url: None,
                hot_value: None,
                source: "内置离线选题池".into(),
                published_at: None,
            })
            .collect();
        TrendDigest {
            source: ResearchSourceKind::Builtin,
            source_label: ResearchSourceKind::Builtin.label().into(),
            query: query.into(),
            fetched_at: now_rfc3339(),
            items,
            note: "离线常青选题，不代表实时热点；没有外部事实或数字，可直接作为选题起点。".into(),
        }
    }

    async fn fetch_rss(&self, query: &str) -> Result<TrendDigest> {
        let url = rss_request_url(&self.config.rss_url, query)?;
        let response = self
            .client
            .get(&url)
            .header(reqwest::header::ACCEPT, "application/rss+xml, application/atom+xml, application/xml, text/xml")
            .send()
            .await
            .map_err(|err| {
                FrameError::External(format!(
                    "RSS 数据源请求失败：{}。可改用内置离线选题，或将 research.rss_url 换成你有权访问的 RSS/Atom 地址。",
                    err.without_url()
                ))
            })?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| FrameError::External(format!("读取 RSS 响应失败：{err}")))?;
        if !status.is_success() {
            return Err(FrameError::External(format!(
                "RSS 数据源返回 HTTP {}：{}",
                status.as_u16(),
                truncate(&text, 200)
            )));
        }
        if text.len() > 5 * 1024 * 1024 {
            return Err(FrameError::Validation(
                "RSS 响应超过 5 MiB，已停止解析；请换用更精简的订阅地址。".into(),
            ));
        }
        let mut items = parse_feed(&text, "RSS")?;
        items.truncate(self.config.max_items.clamp(1, 30));
        for (index, item) in items.iter_mut().enumerate() {
            item.rank = index + 1;
        }
        if items.is_empty() {
            return Err(FrameError::External(
                "RSS 数据源返回成功，但没有解析到任何标题；该地址可能不是 RSS/Atom。".into(),
            ));
        }
        Ok(TrendDigest {
            source: ResearchSourceKind::Rss,
            source_label: ResearchSourceKind::Rss.label().into(),
            query: query.into(),
            fetched_at: now_rfc3339(),
            items,
            note: "RSS 标题与摘要仅作为线索，未经核实；写稿前请打开原文核对发布时间、主体与事实。".into(),
        })
    }
}

fn truncate(text: &str, max_chars: usize) -> String {
    let cleaned = text.trim().replace(['\r', '\n'], " ");
    let mut chars: Vec<char> = cleaned.chars().collect();
    if chars.len() > max_chars {
        chars.truncate(max_chars);
        format!("{}…", chars.into_iter().collect::<String>())
    } else {
        chars.into_iter().collect()
    }
}

/// Build the concrete feed URL. `{query}` is percent-encoded as UTF-8; a URL
/// without a placeholder is fetched unchanged (a normal curated RSS feed).
pub fn rss_request_url(template: &str, query: &str) -> Result<String> {
    let template = template.trim();
    if template.is_empty() {
        return Err(FrameError::Validation("research.rss_url 不能为空。".into()));
    }
    let concrete = template.replace("{query}", &percent_encode(query.trim()));
    let parsed = reqwest::Url::parse(&concrete)
        .map_err(|_| FrameError::Validation("research.rss_url 不是有效的 URL。".into()))?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(FrameError::Validation(
            "research.rss_url 必须是公开的 http(s) 地址，不能包含账号或密码。".into(),
        ));
    }
    Ok(concrete)
}

fn percent_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Minimal RSS 2.0 / Atom text parser. Only text fields used by the UI are
/// extracted; XML entities and a single CDATA wrapper are decoded.
pub fn parse_feed(xml: &str, fallback_source: &str) -> Result<Vec<TrendItem>> {
    let lower = xml.to_ascii_lowercase();
    let (open, close) = if lower.contains("<item") {
        ("<item", "</item>")
    } else if lower.contains("<entry") {
        ("<entry", "</entry>")
    } else {
        return Err(FrameError::Validation(
            "内容不是可识别的 RSS/Atom：缺少 <item> 或 <entry>。".into(),
        ));
    };
    let mut items = Vec::new();
    let mut cursor = 0usize;
    while items.len() < 100 {
        let Some(rel_start) = lower[cursor..].find(open) else {
            break;
        };
        let start = cursor + rel_start;
        let Some(rel_end) = lower[start..].find(close) else {
            break;
        };
        let end = start + rel_end + close.len();
        let block = &xml[start..end];
        let title = tag_text(block, "title")
            .map(|text| strip_html(&text))
            .filter(|text| !text.is_empty());
        if let Some(title) = title {
            let title = truncate(&title, 120);
            let summary = tag_text(block, "description")
                .or_else(|| tag_text(block, "summary"))
                .or_else(|| tag_text(block, "content"))
                .map(|text| truncate(&strip_html(&text), 220))
                .filter(|text| !text.is_empty() && text != &title);
            let url = link_from_block(block).filter(|url| safe_http_url(url));
            let source = tag_text(block, "source")
                .map(|text| strip_html(&text))
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| fallback_source.to_string());
            let published_at = tag_text(block, "pubDate")
                .or_else(|| tag_text(block, "published"))
                .or_else(|| tag_text(block, "updated"))
                .map(|text| truncate(&text, 64));
            items.push(TrendItem {
                rank: items.len() + 1,
                title,
                summary,
                url,
                hot_value: None,
                source,
                published_at,
            });
        }
        cursor = end;
    }
    Ok(items)
}

fn tag_text(block: &str, tag: &str) -> Option<String> {
    let lower = block.to_ascii_lowercase();
    let open = format!("<{tag}");
    let mut search_from = 0usize;
    while let Some(rel) = lower[search_from..].find(&open) {
        let start = search_from + rel;
        let after = lower.as_bytes().get(start + open.len()).copied();
        if after.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            search_from = start + open.len();
            continue;
        }
        let gt = lower[start..].find('>')? + start;
        if lower[start..gt].ends_with('/') {
            search_from = gt + 1;
            continue;
        }
        let close = format!("</{tag}>");
        let Some(rel_close) = lower[gt + 1..].find(&close) else {
            return None;
        };
        let content_start = gt + 1;
        let content_end = gt + 1 + rel_close;
        let raw = block[content_start..content_end].trim();
        let raw = raw
            .strip_prefix("<![CDATA[")
            .and_then(|value| value.strip_suffix("]]>"))
            .unwrap_or(raw);
        return Some(decode_entities(raw));
    }
    None
}

fn link_from_block(block: &str) -> Option<String> {
    if let Some(text) = tag_text(block, "link") {
        let decoded = decode_entities(&text);
        let trimmed = decoded.trim();
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            return Some(trimmed.to_string());
        }
    }
    let lower = block.to_ascii_lowercase();
    let mut from = 0usize;
    while let Some(rel) = lower[from..].find("<link") {
        let start = from + rel;
        let Some(gt) = lower[start..].find('>') else {
            break;
        };
        let tag = &block[start..start + gt];
        if let Some(href) = attr_value(tag, "href") {
            let href = decode_entities(&href);
            if href.starts_with("http://") || href.starts_with("https://") {
                return Some(href);
            }
        }
        from = start + gt + 1;
    }
    None
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let pattern = format!("{name}=");
    let pos = lower.find(&pattern)? + pattern.len();
    let rest = tag[pos..].trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let rest = &rest[quote.len_utf8()..];
    let end = rest.find(quote)?;
    Some(rest[..end].to_string())
}

fn safe_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.len() > 2048 || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    reqwest::Url::parse(trimmed)
        .map(|parsed| {
            matches!(parsed.scheme(), "http" | "https")
                && parsed.host_str().is_some()
                && parsed.username().is_empty()
                && parsed.password().is_none()
        })
        .unwrap_or(false)
}

fn strip_html(text: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_entities(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        let Some(semi) = after.find(';').filter(|semi| *semi <= 12) else {
            out.push('&');
            rest = &after[1..];
            continue;
        };
        let entity = &after[1..semi];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "nbsp" => Some(' '),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => {
                entity[1..].parse::<u32>().ok().and_then(char::from_u32)
            }
            _ => None,
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &after[semi + 1..];
        } else {
            out.push('&');
            rest = &after[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Convert a raw TikHub hot-search payload into the shared digest shape.
pub fn tikhub_hot_digest(response: &serde_json::Value, max_items: usize) -> Vec<TrendItem> {
    fn find<'a>(value: &'a serde_json::Value, pointers: &[&str]) -> Option<&'a serde_json::Value> {
        pointers.iter().find_map(|pointer| value.pointer(pointer))
    }
    let list = find(
        response,
        &["/data/data/word_list", "/data/word_list", "/data/data/trending_list"],
    )
    .and_then(serde_json::Value::as_array);
    list.into_iter()
        .flatten()
        .filter_map(|item| {
            let title = item
                .get("word")
                .or_else(|| item.get("title"))
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())?;
            Some(TrendItem {
                rank: 0,
                title: truncate(title, 100),
                summary: None,
                url: None,
                hot_value: item
                    .get("hot_value")
                    .or_else(|| item.get("hotValue"))
                    .and_then(serde_json::Value::as_u64),
                source: "TikHub · 抖音热榜".into(),
                published_at: None,
            })
        })
        .take(max_items.clamp(1, 30))
        .enumerate()
        .map(|(index, mut item)| {
            item.rank = index + 1;
            item
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_pool_works_offline_and_respects_limit() {
        let mut cfg = ResearchConfig::default();
        cfg.max_items = 3;
        let client = ResearchClient::new(&cfg).unwrap();
        let digest = client.builtin("AI");
        assert_eq!(digest.source, ResearchSourceKind::Builtin);
        assert_eq!(digest.items.len(), 3);
        assert_eq!(digest.items[0].rank, 1);
        assert!(digest.items.iter().all(|item| item.url.is_none()));
    }

    #[test]
    fn rss_url_encodes_unicode_and_rejects_credentials() {
        let url = rss_request_url(
            "https://www.bing.com/news/search?q={query}&format=rss",
            "AI 科普",
        )
        .unwrap();
        assert!(url.contains("q=AI%20%E7%A7%91%E6%99%AE"), "{url}");
        assert!(rss_request_url("http://u:p@example.com/feed", "").is_err());
        assert!(rss_request_url("file:///c:/secret", "").is_err());
    }

    #[test]
    fn parses_rss_with_cdata_entities_html_and_unsafe_links() {
        let xml = r#"<?xml version="1.0"?><rss><channel>
          <item><title><![CDATA[AI &amp; 科普：3 个技巧]]></title>
          <link>https://example.com/a?x=1&amp;y=2</link>
          <description>&lt;p&gt;先看&lt;b&gt;原文&lt;/b&gt;再下结论&lt;/p&gt;</description>
          <pubDate>Wed, 24 Dec 2026 10:00:00 GMT</pubDate></item>
          <item><title>危险链接</title><link>javascript:alert(1)</link></item>
          <item><title>缺少链接</title></item>
        </channel></rss>"#;
        let parsed = parse_feed(xml, "RSS").unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].title, "AI & 科普：3 个技巧");
        assert_eq!(
            parsed[0].url.as_deref(),
            Some("https://example.com/a?x=1&y=2")
        );
        assert_eq!(parsed[0].summary.as_deref(), Some("先看 原文 再下结论"));
        assert!(parsed[1].url.is_none());
        assert!(parsed[2].url.is_none());
    }

    #[test]
    fn parses_atom_entries_with_href_links() {
        let xml = r#"<feed><title>Feed</title><entry>
          <title>AI 新工具</title><link rel="alternate" href="https://example.com/post"/>
          <summary>简介 &#x4E2D; 文</summary><updated>2026-12-24T10:00:00Z</updated>
        </entry></feed>"#;
        let parsed = parse_feed(xml, "RSS").unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(
            parsed[0].url.as_deref(),
            Some("https://example.com/post")
        );
        assert_eq!(parsed[0].summary.as_deref(), Some("简介 中 文"));
    }

    #[test]
    fn tikhub_hot_payload_is_normalized() {
        let payload = serde_json::json!({
            "data": {"word_list": [
                {"word": "AI 教育", "hot_value": 12345},
                {"word": "国产模型"}
            ]}
        });
        let items = tikhub_hot_digest(&payload, 8);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].rank, 1);
        assert_eq!(items[0].hot_value, Some(12345));
        assert_eq!(items[1].title, "国产模型");
    }
}
