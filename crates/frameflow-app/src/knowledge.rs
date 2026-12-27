//! Local, offline-first knowledge retrieval for FrameFlow.
//!
//! Design choice for this product: a wiki-style card store plus an asset
//! index, searched with a deterministic local hybrid retriever:
//!
//! 1. CJK character bigrams + lowercase ASCII words (no external tokenizer);
//! 2. weighted BM25 over title, tags and body (title/tag boosts);
//! 3. exact-phrase bonus for precision on names/IDs;
//! 4. a lightweight knowledge-graph expansion through shared tags and linked
//!    assets (one hop, heavily discounted);
//! 5. scope filtering happens before scoring in the application layer.
//!
//! This avoids a mandatory vector database, embedding model or cloud service
//! for a local video workspace whose corpus is typically tens to thousands of
//! items. Results remain inspectable, deterministic and citable; the copy-ready
//! context bundle is what a configured LLM receives as RAG grounding.

use crate::types::KnowledgeHit;
use frameflow_core::models::AssetScope;
use std::collections::{HashMap, HashSet};

pub const RETRIEVAL_STRATEGY: &str =
    "local-hybrid: cjk-bigram/word weighted-bm25 + exact-phrase + tag/asset-graph (1-hop) + scope-filter";

#[derive(Debug, Clone)]
pub struct SearchDocument {
    pub id: String,
    /// `knowledge` or `asset`
    pub source_type: String,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
    pub source_url: Option<String>,
    pub asset_id: Option<String>,
    pub asset_kind: Option<String>,
    pub license: Option<String>,
    pub scope: AssetScope,
    pub scope_ids: Vec<String>,
}

struct PreparedDoc<'a> {
    doc: &'a SearchDocument,
    title_tf: HashMap<String, f64>,
    tag_tf: HashMap<String, f64>,
    body_tf: HashMap<String, f64>,
    length: f64,
    title_compact: String,
    tag_compact: String,
    body_compact: String,
}

/// Split text into searchable terms. ASCII words are lowercased and kept whole;
/// each contiguous CJK run becomes character bigrams (single-character runs are
/// kept as unigrams). No language-specific dependency is required.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut ascii = String::new();
    let mut cjk: Vec<char> = Vec::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            flush_cjk(&mut cjk, &mut tokens);
            ascii.push(ch.to_ascii_lowercase());
        } else if is_cjk(ch) {
            flush_ascii(&mut ascii, &mut tokens);
            cjk.push(ch);
        } else {
            flush_ascii(&mut ascii, &mut tokens);
            flush_cjk(&mut cjk, &mut tokens);
        }
    }
    flush_ascii(&mut ascii, &mut tokens);
    flush_cjk(&mut cjk, &mut tokens);
    tokens
}

fn flush_ascii(word: &mut String, tokens: &mut Vec<String>) {
    if !word.is_empty() {
        tokens.push(std::mem::take(word));
    }
}

fn flush_cjk(chars: &mut Vec<char>, tokens: &mut Vec<String>) {
    if chars.is_empty() {
        return;
    }
    if chars.len() == 1 {
        tokens.push(chars[0].to_string());
    } else {
        for pair in chars.windows(2) {
            let mut term = String::new();
            term.push(pair[0]);
            term.push(pair[1]);
            tokens.push(term);
        }
    }
    chars.clear();
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x3040..=0x30FF
            | 0xAC00..=0xD7AF
    )
}

fn count_tokens(tokens: Vec<String>) -> HashMap<String, f64> {
    let mut counts: HashMap<String, f64> = HashMap::new();
    for token in tokens {
        *counts.entry(token).or_insert(0.0) += 1.0;
    }
    counts
}

fn compact_lower(text: &str) -> String {
    text.chars()
        .filter(|ch| !ch.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn prepare<'a>(doc: &'a SearchDocument) -> PreparedDoc<'a> {
    let title_tokens = tokenize(&doc.title);
    let tag_tokens = tokenize(&doc.tags.join(" "));
    let body_tokens = tokenize(&doc.body);
    let length =
        3.0 * title_tokens.len() as f64 + 2.5 * tag_tokens.len() as f64 + body_tokens.len() as f64;
    let body_lower = doc.body.to_lowercase();
    PreparedDoc {
        title_tf: count_tokens(title_tokens),
        tag_tf: count_tokens(tag_tokens),
        body_tf: count_tokens(body_tokens),
        length,
        title_compact: compact_lower(&doc.title),
        tag_compact: compact_lower(&doc.tags.join(" ")),
        body_compact: compact_lower(&body_lower),
        doc,
    }
}

/// Return up to `limit` hits ordered by local hybrid relevance. Scope filtering
/// is the caller's responsibility: pass only documents allowed for the context.
pub fn search_documents(query: &str, docs: &[SearchDocument], limit: usize) -> Vec<KnowledgeHit> {
    let limit = limit.clamp(1, 20);
    if docs.is_empty() {
        return Vec::new();
    }
    let query_tokens = tokenize(query);
    let mut unique_query_tokens: Vec<String> = Vec::new();
    for token in &query_tokens {
        if !unique_query_tokens.contains(token) {
            unique_query_tokens.push(token.clone());
        }
    }
    let prepared: Vec<PreparedDoc<'_>> = docs.iter().map(prepare).collect();
    let total = prepared.len() as f64;
    let avgdl = (prepared.iter().map(|doc| doc.length).sum::<f64>() / total).max(1.0);
    let query_compact = compact_lower(query);
    let (k1, b) = (1.2_f64, 0.65_f64);

    // Document frequency over all allowed candidates (scope was already applied).
    let mut df: HashMap<&str, f64> = HashMap::new();
    for token in &unique_query_tokens {
        let count = prepared
            .iter()
            .filter(|doc| {
                doc.title_tf.contains_key(token)
                    || doc.tag_tf.contains_key(token)
                    || doc.body_tf.contains_key(token)
            })
            .count() as f64;
        df.insert(token.as_str(), count);
    }

    let mut scores = vec![0.0_f64; prepared.len()];
    for (index, doc) in prepared.iter().enumerate() {
        let mut score = 0.0_f64;
        for token in &unique_query_tokens {
            let tf = 3.0 * doc.title_tf.get(token).copied().unwrap_or(0.0)
                + 2.5 * doc.tag_tf.get(token).copied().unwrap_or(0.0)
                + doc.body_tf.get(token).copied().unwrap_or(0.0);
            if tf <= 0.0 {
                continue;
            }
            let token_df = df.get(token.as_str()).copied().unwrap_or(0.0);
            let idf = (1.0 + (total - token_df + 0.5) / (token_df + 0.5)).ln();
            let denominator = tf + k1 * (1.0 - b + b * doc.length.max(1.0) / avgdl);
            score += idf * (tf * (k1 + 1.0)) / denominator.max(1e-9);
        }
        if !query_compact.is_empty() {
            let title_or_tags_match = doc.title_compact.contains(&query_compact)
                || doc.tag_compact.contains(&query_compact);
            if title_or_tags_match {
                score += 2.2;
            } else if doc.body_compact.contains(&query_compact) {
                score += 0.8;
            }
        }
        scores[index] = score;
    }

    // Lightweight one-hop knowledge graph: related items that share a
    // meaningful tag or the same linked asset inherit a discounted score from
    // strong seeds. This surfaces useful context even without exact query words.
    let seed_indices: Vec<usize> = {
        let mut indices: Vec<usize> = (0..scores.len()).filter(|idx| scores[*idx] > 0.0).collect();
        indices.sort_by(|a, b| {
            scores[*b]
                .partial_cmp(&scores[*a])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        indices.truncate(5);
        indices
    };
    let mut related_to: HashMap<usize, String> = HashMap::new();
    for seed_idx in seed_indices {
        let seed = &prepared[seed_idx];
        let seed_tags: HashSet<String> = seed
            .doc
            .tags
            .iter()
            .map(|tag| tag.trim().to_lowercase())
            .filter(|tag| tag.chars().count() >= 2)
            .collect();
        let seed_score = scores[seed_idx];
        for (other_idx, other) in prepared.iter().enumerate() {
            if other_idx == seed_idx || scores[other_idx] > 0.0 {
                continue;
            }
            let shares_tag = seed_tags.iter().any(|tag| {
                other
                    .doc
                    .tags
                    .iter()
                    .filter(|candidate| candidate.chars().count() >= 2)
                    .any(|candidate| candidate.trim().to_lowercase() == *tag)
            });
            let shares_asset =
                seed.doc.asset_id.is_some() && seed.doc.asset_id == other.doc.asset_id;
            if shares_tag || shares_asset {
                let expanded = seed_score * 0.18;
                if expanded > scores[other_idx] {
                    scores[other_idx] = expanded;
                    related_to.insert(other_idx, seed.doc.title.clone());
                }
            }
        }
    }

    let mut ranked: Vec<usize> = (0..scores.len()).filter(|idx| scores[*idx] > 0.0).collect();
    ranked.sort_by(|a, b| {
        scores[*b]
            .partial_cmp(&scores[*a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| prepared[*a].doc.id.cmp(&prepared[*b].doc.id))
    });
    ranked.truncate(limit);
    ranked
        .into_iter()
        .map(|idx| {
            let doc = prepared[idx].doc;
            KnowledgeHit {
                id: doc.id.clone(),
                source_type: doc.source_type.clone(),
                title: doc.title.clone(),
                snippet: make_snippet(&doc.body, &query_tokens, &doc.title),
                tags: doc.tags.clone(),
                source_url: doc.source_url.clone(),
                asset_id: doc.asset_id.clone(),
                asset_kind: doc.asset_kind.clone(),
                license: doc.license.clone(),
                scope: doc.scope,
                scope_ids: doc.scope_ids.clone(),
                score: (scores[idx] * 1000.0).round() / 1000.0,
                related_to: related_to.get(&idx).cloned(),
            }
        })
        .collect()
}

fn make_snippet(body: &str, query_tokens: &[String], fallback: &str) -> String {
    let text = body.trim();
    if text.is_empty() {
        return truncate_chars(fallback.trim(), 160);
    }
    let lower = text.to_lowercase();
    let mut byte_pos: Option<usize> = None;
    for token in query_tokens {
        if token.is_empty() {
            continue;
        }
        if let Some(pos) = lower.find(token.as_str()) {
            if byte_pos.map(|existing| pos < existing).unwrap_or(true) {
                byte_pos = Some(pos);
            }
        }
    }
    let total_chars = text.chars().count();
    let start_char = match byte_pos {
        Some(pos) if text.is_char_boundary(pos) => {
            let matched_char = text[..pos].chars().count();
            matched_char.saturating_sub(36)
        }
        _ => 0,
    };
    let window: String = text.chars().skip(start_char).take(180).collect();
    let mut snippet = String::new();
    if start_char > 0 {
        snippet.push('…');
    }
    snippet.push_str(window.trim());
    if start_char + 180 < total_chars {
        snippet.push('…');
    }
    snippet.replace(['\r', '\n'], " ")
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    if chars.len() > max_chars {
        chars.truncate(max_chars);
        format!("{}…", chars.into_iter().collect::<String>())
    } else {
        chars.into_iter().collect()
    }
}

/// Build a copy-ready, numbered context bundle. Titles, scope, source and
/// excerpts are explicit so an LLM/user can cite them; no claims are invented.
pub fn format_context(hits: &[KnowledgeHit]) -> String {
    let mut out = String::new();
    for (index, hit) in hits.iter().enumerate() {
        let source_label = if hit.source_type == "asset" {
            "素材索引"
        } else {
            "知识卡片"
        };
        out.push_str(&format!(
            "[{}] {}（{}）\n",
            index + 1,
            hit.title,
            source_label
        ));
        out.push_str(&format!("适用范围：{}", hit.scope.label()));
        if !hit.scope_ids.is_empty() {
            out.push_str(&format!("（{}）", hit.scope_ids.join(", ")));
        }
        out.push('\n');
        if let Some(asset_kind) = &hit.asset_kind {
            out.push_str(&format!("素材类型：{asset_kind}\n"));
        }
        if let Some(asset_id) = &hit.asset_id {
            out.push_str(&format!("关联素材：{asset_id}\n"));
        }
        if let Some(url) = &hit.source_url {
            out.push_str(&format!("来源：{url}\n"));
        }
        if let Some(related) = &hit.related_to {
            out.push_str(&format!("关联自：{related}\n"));
        }
        out.push_str("摘录：");
        out.push_str(&truncate_chars(&hit.snippet.replace('\n', " "), 420));
        out.push_str("\n\n");
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(id: &str, kind: &str, title: &str, body: &str, tags: &[&str]) -> SearchDocument {
        SearchDocument {
            id: id.into(),
            source_type: kind.into(),
            title: title.into(),
            body: body.into(),
            tags: tags.iter().map(|tag| tag.to_string()).collect(),
            source_url: None,
            asset_id: None,
            asset_kind: None,
            license: None,
            scope: AssetScope::Global,
            scope_ids: Vec::new(),
        }
    }

    #[test]
    fn tokenizes_chinese_bigrams_and_ascii_words() {
        let tokens = tokenize("AI 视频制作 Workflow2");
        assert_eq!(tokens, vec!["ai", "视频", "频制", "制作", "workflow2"]);
        assert_eq!(tokenize("视"), vec!["视"]);
        assert_eq!(tokenize("C++/Rust"), vec!["c", "rust"]);
    }

    #[test]
    fn weighted_bm25_prefers_title_and_tags() {
        let docs = vec![
            doc(
                "a",
                "knowledge",
                "AI 视频工作流",
                "用 Rust 把脚本、配音、画面和审核串起来。",
                &["工作流", "Rust"],
            ),
            doc(
                "b",
                "knowledge",
                "配色笔记",
                "画面使用暖纸色与朱砂红。",
                &["设计"],
            ),
            doc(
                "c",
                "asset",
                "暖纸背景",
                "一张暖纸底纹的图片。",
                &["背景", "暖纸"],
            ),
        ];
        let hits = search_documents("AI 视频工作流", &docs, 5);
        assert_eq!(hits[0].id, "a");
        assert!(hits[0].score > 0.0);
        assert!(hits.iter().all(|hit| !hit.snippet.is_empty()));
    }

    #[test]
    fn exact_phrase_bonus_handles_ids_and_names() {
        let docs = vec![
            doc(
                "a",
                "asset",
                "发布回执图",
                "截图包含作品 ID 7720460393776287027",
                &["回执"],
            ),
            doc(
                "b",
                "knowledge",
                "随机记录",
                "没有提到那个数字。",
                &["其他"],
            ),
        ];
        let hits = search_documents("7720460393776287027", &docs, 3);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "a");
    }

    #[test]
    fn shares_asset_and_tags_create_one_hop_context() {
        let mut asset = doc(
            "asset-1",
            "asset",
            "品牌色卡",
            "朱砂红与暖纸色的品牌规范。",
            &["品牌", "配色"],
        );
        asset.asset_id = Some("asset-1".into());
        // The related card shares the linked asset and a tag, but none of its
        // own text matches the query "色卡"; it can only surface via the graph.
        let mut related = doc(
            "kb-1",
            "knowledge",
            "主视觉用法",
            "版式应保留充足留白。",
            &["品牌", "视觉"],
        );
        related.asset_id = Some("asset-1".into());
        let unrelated = doc("kb-2", "knowledge", "天气", "今天晴天。", &["天气"]);
        let hits = search_documents("色卡", &[asset, related, unrelated], 5);
        assert!(hits.iter().any(|hit| hit.id == "asset-1"));
        let related_hit = hits
            .iter()
            .find(|hit| hit.id == "kb-1")
            .expect("linked asset should expand into related card");
        assert_eq!(related_hit.related_to.as_deref(), Some("品牌色卡"));
        assert!(hits.iter().all(|hit| hit.id != "kb-2"));
    }

    #[test]
    fn context_bundle_is_numbered_and_citable() {
        let mut hit = KnowledgeHit {
            id: "kb-1".into(),
            source_type: "knowledge".into(),
            title: "品牌口吻".into(),
            snippet: "语气克制，先给结论。".into(),
            tags: vec![],
            source_url: Some("https://example.invalid/brand".into()),
            asset_id: None,
            asset_kind: None,
            license: None,
            scope: AssetScope::Global,
            scope_ids: vec![],
            score: 1.0,
            related_to: None,
        };
        let text = format_context(&[hit.clone()]);
        assert!(text.starts_with("[1] 品牌口吻"));
        assert!(text.contains("来源：https://example.invalid/brand"));
        assert!(text.contains("摘录：语气克制"));
        hit.source_url = None;
        assert!(format_context(&[hit]).contains("知识卡片"));
    }
}
