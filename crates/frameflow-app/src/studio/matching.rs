use super::*;
use frameflow_core::models::{Scene, VisualMatch};

fn normalized(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn contains_term(text: &str, tag: &str) -> bool {
    text.match_indices(tag).any(|(i, _)| {
        let prefix = &text[..i];
        let suffix = &text[i + tag.len()..];
        !["不是", "没有", "不要", "禁止", "不用", "避免", "并非", "无"]
            .iter()
            .any(|s| prefix.ends_with(s))
            && (!tag.is_ascii()
                || (!prefix
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric())
                    && !suffix
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_alphanumeric())))
    })
}

fn eligible(a: &Asset) -> bool {
    matches!(a.kind, AssetKind::Image | AssetKind::Video)
        && a.license.as_deref().is_some_and(|v| !v.trim().is_empty())
        && ["允许画面展示", "允许托管使用"]
            .iter()
            .all(|t| a.tags.iter().any(|v| v == t))
        && (a.kind != AssetKind::Video
            || matches!(
                Path::new(&a.path).extension().and_then(|v| v.to_str()),
                Some("mp4" | "mov" | "mkv" | "webm" | "m4v" | "avi")
            ))
}

fn score(scene: &Scene, a: &Asset) -> Option<(usize, String)> {
    let query = normalized(scene.b_roll_query.as_deref().unwrap_or_default());
    let speech = normalized(&scene.narration);
    let mut hits = Vec::new();
    for term in a.tags.iter().map(|t| normalized(t)) {
        let len = term.chars().count();
        if len < 2
            || !term.chars().any(char::is_alphabetic)
            || matches!(
                term.as_str(),
                "允许画面展示"
                    | "允许托管使用"
                    | "已授权"
                    | "已购买"
                    | "可商用"
                    | "自制"
                    | "图片"
                    | "视频"
                    | "背景"
                    | "素材"
                    | "实拍"
                    | "配图"
                    | "截图"
                    | "ai"
                    | "演示"
                    | "产品"
                    | "使用"
                    | "步骤"
                    | "教程"
                    | "短视频"
                    | "产品截图"
                    | "操作演示"
                    | "竖屏视频"
            )
        {
            continue;
        }
        if len >= 3 && term == query {
            return Some((200, format!("镜头检索词完全匹配「{term}」")));
        }
        let in_query = contains_term(&query, &term);
        if in_query || contains_term(&speech, &term) {
            hits.push((term, in_query, len));
        }
    }
    hits.sort_by_key(|v| std::cmp::Reverse(v.2));
    let mut terms: Vec<String> = Vec::new();
    let mut points = 0;
    for (term, q, len) in hits {
        if terms.iter().any(|other| other.contains(&term)) {
            continue;
        }
        points += len.min(9) * 5 + if q { 7 } else { 0 };
        terms.push(term);
        if terms.len() == 3 {
            break;
        }
    }
    if terms.is_empty()
        || (terms.len() == 1 && (terms[0].chars().count() < 4 || terms[0].is_ascii()))
    {
        return None;
    }
    Some((points, format!("旁白或检索词命中「{}」", terms.join("、"))))
}

/// Assets are already scoped to this project. Never break a near-tie by
/// library order, and reserve each asset for its strongest shot first.
pub(super) fn bind_evidence(script: &mut Script, assets: &[Asset]) -> Vec<VisualMatch> {
    let mut used: HashSet<_> = script
        .scenes
        .iter()
        .filter_map(|s| s.visual_asset.clone())
        .collect();
    let pool: Vec<_> = assets
        .iter()
        .filter(|a| eligible(a) && !used.contains(&a.id))
        .collect();
    let mut proposals = Vec::new();
    for (i, s) in script.scenes.iter().enumerate() {
        if s.visual_asset.is_some()
            || s.narration.trim() == frameflow_core::editorial::PROMO_LINE
            || matches!(
                s.visual_kind.as_deref(),
                Some("compare" | "number" | "checklist" | "diagram" | "steps")
            )
        {
            continue;
        }
        let mut ranked: Vec<_> = pool
            .iter()
            .filter_map(|a| score(s, a).map(|(n, reason)| (n, reason, &a.id)))
            .collect();
        ranked.sort_by_key(|v| std::cmp::Reverse(v.0));
        if let Some((n, why, id)) = ranked.first() {
            if ranked.get(1).is_none_or(|v| *n >= v.0 + 5) {
                proposals.push((*n, i, why.clone(), (*id).clone()));
            }
        }
    }
    proposals.sort_by_key(|v| std::cmp::Reverse(v.0));
    let mut result = Vec::new();
    for (_, i, reason, asset_id) in proposals {
        if used.insert(asset_id.clone()) {
            let s = &mut script.scenes[i];
            s.visual_kind = Some("demo".into());
            s.visual_asset = Some(asset_id.clone());
            result.push(VisualMatch {
                scene_id: s.id.clone(),
                asset_id,
                reason,
            });
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_match_requires_specific_non_overlapping_tags() {
        let a:Asset=serde_json::from_value(json!({"id":"a","name":"图","kind":"image","path":"a.png","bytes":1,"sha256":"x","created_at":"","license":"自制","tags":["允许托管使用","允许画面展示","雨伞","公交站"]})).unwrap();
        let mut s = sample_script();
        s.scenes.truncate(2);
        for x in &mut s.scenes {
            x.visual_asset = None;
            x.visual_kind = None;
            x.narration = "公交站没有雨伞".into();
            x.b_roll_query = None;
        }
        assert!(bind_evidence(&mut s, std::slice::from_ref(&a)).is_empty());
        s.scenes[0].narration = "公交站挂着一把雨伞".into();
        s.scenes[1].b_roll_query = Some("公交站".into());
        let hits = bind_evidence(&mut s, &[a]);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].scene_id, s.scenes[1].id);
    }
}
