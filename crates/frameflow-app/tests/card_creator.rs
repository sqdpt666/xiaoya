use frameflow_app::StudioService;
use serde_json::{json, Value};

async fn run(service: &StudioService, request: Value) -> Value {
    service
        .card_creator(serde_json::from_value(request).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn offline_cards_round_trip_without_cli_or_platform_projects() {
    let tmp = tempfile::tempdir().unwrap();
    let service = StudioService::open(tmp.path()).unwrap();
    for kind in ["quiz", "checklist", "choice"] {
        for topic in ["旅行", "手机摄影", "木工", "AI 提示词"] {
            let gen = run(
                &service,
                json!({"action":"generate","kind":kind,"topic":topic}),
            )
            .await;
            assert_eq!(gen["source"], "offline");
            assert_eq!(gen["card"]["kind"], kind);
            assert!(gen["card"]["items"].as_array().unwrap().len() >= 3);
            let preview = run(&service, json!({"action":"preview","card":gen["card"]})).await;
            assert_eq!(preview["suggestions"], json!([]), "{kind}: {topic}");
        }
        let material = if kind == "quiz" {
            "上海 | 直辖市\n*北京 | 中国首都"
        } else {
            "擦镜头 | 用镜头布\n检查高光 | 看天空的纹理"
        };
        let gen = run(
            &service,
            json!({"action":"generate","kind":kind,"topic":"示例","material":material}),
        )
        .await;
        let card = &gen["card"];
        if kind == "quiz" {
            assert_eq!(card["answer"], 1);
            assert_eq!(card["items"][1]["label"], "北京");
        } else {
            assert_eq!(card["items"][1]["detail"], "看天空的纹理");
        }
        let saved = run(&service, json!({"action":"save","card":card})).await;
        let loaded = run(&service, json!({"action":"load","id":saved["id"]})).await;
        assert_eq!(&loaded["card"], card);
    }
    drop(service);
    let service = StudioService::open(tmp.path()).unwrap();
    let drafts = run(&service, json!({"action":"list"})).await;
    assert_eq!(drafts["drafts"].as_array().unwrap().len(), 3);
    assert_eq!(drafts["skipped"], 0);
    assert!(service.interest_card_local().unwrap().is_empty());
    assert!(service.list_projects().unwrap().is_empty());
}

#[tokio::test]
async fn preview_advises_without_changing_or_blocking_the_card() {
    let tmp = tempfile::tempdir().unwrap();
    let service = StudioService::open(tmp.path()).unwrap();
    let mut card = json!({"kind":"quiz","title":"中国的首都是哪座城市？","intro":"答案是北京。",
        "items":[{"label":"北京","detail":"这是首都。"},{"label":"上海","detail":" 这是首都！"}],"answer":0});
    let preview = run(&service, json!({"action":"preview","card":card})).await;
    let notes = preview["suggestions"].as_array().unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0]["field"], "intro");
    assert_eq!(notes[1]["field"], "detail");
    assert_eq!(notes[1]["index"], 1);
    assert!(notes[1]["message"].as_str().unwrap().contains("第 1 项"));
    let saved = run(&service, json!({"action":"save","card":card})).await;
    assert_eq!(
        run(&service, json!({"action":"load","id":saved["id"]})).await["card"],
        card
    );
    let exported = run(&service, json!({"action":"export","card":card})).await;
    let html = std::fs::read_to_string(exported["path"].as_str().unwrap()).unwrap();
    assert_eq!(html, preview["html"]);
    assert!(!html.contains("反馈重复"));
    assert!(html.contains("seen.add(i)") && html.contains("seen.clear()"));
    card["intro"] = json!("北京和上海，哪座城市是中国首都？");
    card["items"][1]["detail"] = json!("上海是直辖市，但不是首都。");
    assert_eq!(
        run(&service, json!({"action":"preview","card":card})).await["suggestions"],
        json!([])
    );
    card["title"] = json!("正确答案：A");
    card["intro"] = json!("字".repeat(101));
    card["items"][1]["detail"] = json!("TODO");
    let preview = run(&service, json!({"action":"preview","card":card})).await;
    assert_eq!(preview["suggestions"][0]["field"], "title");
    assert!(preview["suggestions"][1]["message"]
        .as_str()
        .unwrap()
        .contains("101 字"));
    assert!(preview["suggestions"][2]["message"]
        .as_str()
        .unwrap()
        .contains("占位"));
}

#[tokio::test]
async fn missing_material_feedback_gets_kind_specific_guidance() {
    let tmp = tempfile::tempdir().unwrap();
    let service = StudioService::open(tmp.path()).unwrap();
    for (kind, rows, tip) in [
        ("quiz", "*北京\n上海", "为什么"),
        ("choice", "跑步\n散步", "具体行动"),
        ("checklist", "带水\n看天气", "怎样才算完成"),
    ] {
        let gen = run(
            &service,
            json!({"action":"generate","kind":kind,"topic":"活动","material":rows}),
        )
        .await;
        let preview = run(&service, json!({"action":"preview","card":gen["card"]})).await;
        let notes = preview["suggestions"].as_array().unwrap();
        assert_eq!(notes.len(), 2);
        for (index, note) in notes.iter().enumerate() {
            assert_eq!(note["index"], index);
            assert!(note["message"].as_str().unwrap().contains(tip));
        }
    }
}

#[tokio::test]
async fn export_is_the_preview_and_untrusted_text_is_inert() {
    let tmp = tempfile::tempdir().unwrap();
    let service = StudioService::open(tmp.path()).unwrap();
    let topic = "</ScRiPt><script>alert(1)</script>";
    let gen = run(
        &service,
        json!({"action":"generate","topic":topic,"kind":"choice"}),
    )
    .await;
    let card = &gen["card"];
    let preview = run(&service, json!({"action":"preview","card":card})).await;
    let exported = run(&service, json!({"action":"export","card":card})).await;
    let file = std::path::Path::new(exported["path"].as_str().unwrap());
    assert!(file.starts_with(tmp.path().join("card-exports")));
    let html = std::fs::read_to_string(file).unwrap();
    assert_eq!(html, preview["html"]);
    assert!(!html.contains(topic));
    assert!(html.contains("\\u003c/ScRiPt>"));
    assert!(html.contains("default-src 'none'"));
    assert!(html.contains("b.onclick="));
    assert!(!html.contains("innerHTML"));
    assert_ne!(
        exported["path"],
        run(&service, json!({"action":"export","card":card})).await["path"]
    );
}

#[tokio::test]
async fn reject_unsafe_ids_ambiguous_quizzes_and_invalid_data() {
    let tmp = tempfile::tempdir().unwrap();
    let service = StudioService::open(tmp.path()).unwrap();
    for request in [
        json!({"action":"load","id":"../test"}),
        json!({"action":"generate","kind":"quiz","topic":"   "}),
        json!({"action":"generate","kind":"quiz","topic":"城市","material":"上海\n北京"}),
        json!({"action":"generate","kind":"quiz","topic":"城市","material":"*上海\n*北京"}),
        json!({"action":"generate","kind":"choice","topic":"城市","material":"上海\n上海"}),
        json!({"action":"generate","kind":"choice","topic":"城市","material":"甲".repeat(6001)}),
        json!({"action":"export","card":{"kind":"quiz","title":"测试","intro":"问题","items":[{"label":"1","detail":"a"},{"label":"2","detail":"b"}],"answer":2}}),
    ] {
        assert!(service
            .card_creator(serde_json::from_value(request).unwrap())
            .await
            .is_err());
    }
    assert!(serde_json::from_value::<frameflow_app::CardCreatorRequest>(
        json!({"action":"generate","kind":"choice","topic":"城市","code":"run"})
    )
    .is_err());
    assert!(!tmp.path().join("card-exports").exists());
}
