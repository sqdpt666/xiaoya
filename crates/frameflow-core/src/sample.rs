use crate::models::{CoverCopy, Scene, Script};

/// A hand-written launch sample. It intentionally avoids invented metrics or
/// external claims, so it is safe to render and inspect offline.
pub fn sample_script() -> Script {
    Script {
        title: "视频自动出片，不靠某个智能体".into(),
        description: "每次换一个智能体，整套视频流程就要重搭一遍。\n① 先定稿，再配音，时间轴跟着真实声音走\n② 用统一的画面引擎出片，不靠反复抽卡\n③ 发布前做质量检查，把重复环节交给流水线\n这条视频本身，就是一条流水线的产物。".into(),
        tags: vec!["AI工具".into(), "视频创作".into(), "效率提升".into()],
        cover: CoverCopy {
            eyebrow: "从脚本到发布".into(),
            title: "把视频生产线\n装进一个应用".into(),
            subtitle: "一个人也能开视频工厂".into(),
        },
        scenes: vec![
            Scene {
                id: "S01".into(),
                headline: "别再换个智能体重来".into(),
                subheadline: Some("把稳定流程，做成自己的应用".into()),
                narration: "每次换一个智能体，整套视频流程就要重搭一遍？".into(),
                visual_asset: None,
                accent: None,
                visual_kind: Some("hook".into()),
                visual_points: vec!["换人重来？".into(), "卡点在流程".into()],
                b_roll_query: Some("ai workflow diagram".into()),
            },
            Scene {
                id: "S02".into(),
                headline: "先写稿，再配音".into(),
                subheadline: Some("时间轴从真实声音里量出来".into()),
                narration: "先定稿，再合成配音，字幕时间轴跟着声音走。".into(),
                visual_asset: None,
                accent: None,
                visual_kind: Some("steps".into()),
                visual_points: vec!["先定稿".into(), "再配音".into(), "最后对齐时间轴".into()],
                b_roll_query: None,
            },
            Scene {
                id: "S03".into(),
                headline: "画面不靠反复抽卡".into(),
                subheadline: Some("主题和素材都可以替换".into()),
                narration: "画面由程序稳定渲染，换素材、换主题，也不用从头再来。".into(),
                visual_asset: None,
                accent: None,
                visual_kind: Some("compare".into()),
                visual_points: vec!["反复抽卡".into(), "稳定渲染".into()],
                b_roll_query: None,
            },
            Scene {
                id: "S04".into(),
                headline: "发布前先做体检".into(),
                subheadline: Some("分辨率、时长、标题标签逐项核对".into()),
                narration: "发布之前先过一遍质量检查，不把明显的问题交给平台。".into(),
                visual_asset: None,
                accent: None,
                visual_kind: Some("checklist".into()),
                visual_points: vec!["分辨率".into(), "时长".into(), "标题与话题".into()],
                b_roll_query: None,
            },
            Scene {
                id: "S05".into(),
                headline: "把重复的事交给流水线".into(),
                subheadline: Some("你只负责判断和创作".into()),
                narration: "工具会更新，平台会变化，能沉淀下来的，是你自己的生产线。".into(),
                visual_asset: None,
                accent: None,
                visual_kind: Some("quote".into()),
                visual_points: vec!["工具会变".into(), "流程留下".into()],
                b_roll_query: None,
            },
        ],
        sources: Vec::new(),
        ai_generated: true,
        language: "zh-CN".into(),
    }
}
