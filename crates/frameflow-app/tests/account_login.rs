//! Explicit official scan-login state machine. Uses a local Node fixture for
//! every CLI call; no real login, publishing or paid service is touched.
use frameflow_app::{AddAccountRequest, StudioService};
use frameflow_core::config::{AiProviderKind, AppConfig, TtsProviderKind};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn fixture(dir: &tempfile::TempDir, name: &str, png: &std::path::Path) -> StudioService {
    let script = dir.path().join(format!("{name}.cjs"));
    let lines = [
        "(function(){",
        "const fs=require('node:fs'),path=require('node:path');",
        "const args=process.argv.slice(2), root=__dirname, state=path.join(root, 'state.json');",
        "const get=()=>fs.existsSync(state)?JSON.parse(fs.readFileSync(state,'utf8')):{};",
        "const put=(v)=>fs.writeFileSync(state,JSON.stringify(v));",
        "const out=(v)=>{process.stdout.write(JSON.stringify(v));process.exitCode=v.ok===false?1:0};",
        "if(args.includes('--version')) return out({ok:true,text:'douyin-open-cli version 1.0.12'});",
        "if(args.includes('--help')) return console.log('Usage:\\ndouyin-open-cli [command]\\n\\nAvailable Commands:\\n  auth  login\\n  video  list\\n\\nFlags:');",
        "const s=get();",
        "if(args[0]==='auth'&&args[1]==='status') return out({ok:true,data:{logged_in:!!s.logged_in,credential_status:s.logged_in?'valid':'expired',open_id:s.logged_in?s.account.open_id:null,reauthorization_required:!s.logged_in,expires_at:'2027-01-01T00:00:00+08:00',raw_secret:'private-marker'}});",
        "if(args[0]==='auth'&&args[1]==='login'&&args.includes('--begin')) {",
        " if(s.logged_in&&!args.includes('--force')) return out({ok:true,data:{reused:true,logged_in:true}});",
        " s.pending=true; s.attempts=0; put(s); return out({ok:true,data:{qr_image_path:path.join(root,'qr.png'),login_key:'private-marker-login-key'}});",
        "}",
        "if(args[0]==='auth'&&args[1]==='login'&&args.includes('--complete')) {",
        " if(!s.pending) return out({ok:false,error:{code:'AUTH_NO_PENDING',message:'no pending login '+s.raw_secret}});",
        " s.attempts=(s.attempts||0)+1;",
        " if(s.attempts<2) {put(s);return out({ok:true,data:{logged_in:false,status:s.scanned?'scanned':'pending',key:'private-marker-login-key'}})}",
        " s.pending=false;s.logged_in=true; if(!s.account) s.account={open_id:'open-fixture-primary',nickname:'风景笔记',short_id:100086,signature:'记录日常',token:'private-marker'}; put(s);",
        " return out({ok:true,data:{logged_in:true,expires_at:'2027-01-01T00:00:00+08:00'}});",
        "}",
        "if(args[0]==='video'&&args[1]==='list') {",
        " if(s.works_denied) return out({ok:false,error:{code:'AUTH_REQUIRED',message:'missing scope private-marker'}});",
        " if(!s.logged_in) return out({ok:false,error:{code:'AUTH_REQUIRED',message:'need login'}});",
        " return out({ok:true,data:{data:{HasMore:false,FilterReason:{},AwemeList:[{ItemInfo:{BaseInfo:{Id:7720460393776287027,ItemTitle:'第一条自有作品',Desc:'内容',CreateTime:1797559769},StatisticsInfo:{DiggCountI64:8,CommentCountI64:1,ShareCountI64:0,CollectCountI64:2},VideoInfo:{Cover:{UrlList:['https://example.test/cover.jpg']}}},RelatedUserInfo:{x:{BaseInfo:{OpenId:s.account.open_id,Nickname:s.account.nickname,ShortId:s.account.short_id,Signature:s.account.signature}}}}]}}});",
        "}",
        "out({ok:false,error:{code:'NOT_FOUND',message:'unexpected '+args.join(' ')}});",
        "})();",
    ];
    fs::write(&script, lines.join("\n")).unwrap();
    let mut cfg = AppConfig::default();
    cfg.ai.provider = AiProviderKind::Builtin;
    cfg.tts.provider = TtsProviderKind::Silence;
    cfg.publishers.douyin.enabled = true;
    cfg.publishers.douyin.program =
        Some(std::env::var("FRAMEFLOW_TEST_NODE").unwrap_or_else(|_| "node.exe".into()));
    cfg.publishers.douyin.prefix_args = vec![script.to_string_lossy().to_string()];
    cfg.publishers.external.enabled = false;
    cfg.jianying.enabled = false;
    cfg.tikhub.base_url = "http://127.0.0.1:1".into();
    cfg.tikhub.api_key_env = "FRAMEFLOW_TEST_LOGIN_NO_TIKHUB".into();
    cfg.save(&dir.path().join("config.toml")).unwrap();
    fs::copy(png, dir.path().join("qr.png")).unwrap();
    fs::write(
        dir.path().join("state.json"),
        json!({"logged_in":false,"account":null,"scanned":true}).to_string(),
    )
    .unwrap();
    StudioService::open(dir.path()).unwrap()
}

fn state(dir: &tempfile::TempDir, state: Value) {
    fs::write(dir.path().join("state.json"), state.to_string()).unwrap();
}

fn png(dir: &tempfile::TempDir) -> PathBuf {
    let path = dir.path().join("fixture.png");
    image::GrayImage::from_fn(25, 25, |x, y| {
        let value = if x == 0
            || y == 0
            || x == 24
            || y == 24
            || ((x * 7 + y * 11) % 5 == 0 && x > 3 && y > 3)
        {
            0
        } else {
            255
        };
        image::Luma([value])
    })
    .save(&path)
    .unwrap();
    path
}

#[tokio::test]
async fn official_scan_discovers_account_and_own_works_without_manual_ids() {
    let dir = tempfile::tempdir().unwrap();
    let png = png(&dir);
    let service = fixture(&dir, "scan", &png);
    assert!(
        service.refresh_douyin_account().await.is_err(),
        "logged-out refresh must not create a ghost account"
    );
    assert!(service.list_accounts().unwrap().is_empty());
    let begun = service.begin_douyin_login(false).await.unwrap();
    let url = begun
        .pointer("/data/qr_image_url")
        .unwrap()
        .as_str()
        .unwrap();
    assert!(url.starts_with("data:image/png;base64,"));
    let bytes = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        url.strip_prefix("data:image/png;base64,").unwrap(),
    )
    .unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("private-marker"));
    assert!(!begun.to_string().contains("private-marker"));
    assert!(!begun.to_string().contains("qr.png"));
    let waiting = service.poll_douyin_login().await.unwrap();
    assert!(waiting.state == "pending" || waiting.state == "scanned");
    assert!(!waiting.authorized);
    assert!(!waiting.message.contains("private-marker"));
    let final_poll = service.poll_douyin_login().await.unwrap();
    assert!(final_poll.authorized && final_poll.state == "authorized");
    let result = service.finish_douyin_login().await.unwrap();
    assert_eq!(result["works_loaded"], true);
    let account = &result["account"];
    assert_eq!(account["display_name"], "风景笔记");
    assert_eq!(account["credential_status"], "active");
    assert!(account["id"].as_str().unwrap().starts_with("douyin-"));
    assert!(account["id"].as_str().unwrap().len() < 28);
    assert!(!result.to_string().contains("private-marker"));
    let accounts = service.list_accounts().unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].metadata["short_id"], "100086");
    assert_eq!(
        service.own_data().unwrap().works.unwrap().items[0].title,
        "第一条自有作品"
    );
    assert_eq!(service.tikhub_status().unwrap().cache_entries, 0);
    // An expired login marks the known official account instead of creating a
    // second placeholder identity or deleting its cache/history.
    state(
        &dir,
        json!({"logged_in":false,"pending":false,"account":{"open_id":"open-fixture-primary","nickname":"风景笔记","short_id":100086}}),
    );
    let stale = service.refresh_douyin_account().await.unwrap();
    assert_eq!(stale.id, account["id"].as_str().unwrap());
    assert_eq!(stale.credential_status, "auth_required");
    assert_eq!(stale.metadata["logged_in"], false);
    assert_eq!(service.list_accounts().unwrap().len(), 1);
    assert!(
        service.own_data().unwrap().works.is_some(),
        "expiry must not erase their cached works"
    );
}

#[tokio::test]
async fn missing_own_works_scope_still_registers_and_retry_is_explicit() {
    let dir = tempfile::tempdir().unwrap();
    let png = png(&dir);
    let service = fixture(&dir, "scope", &png);
    state(
        &dir,
        json!({"logged_in":true,"pending":false,"account":{"open_id":"open-scope","nickname":"另一昵称","short_id":200010}, "works_denied":true}),
    );
    let result = service.finish_douyin_login().await.unwrap();
    assert_eq!(result["works_loaded"], false);
    assert!(result["warning"]
        .as_str()
        .unwrap()
        .contains("账号已自动登记"));
    // Official auth status does not include the nickname. If own-works scope
    // is missing, the account is still registered, but the UI must not invent
    // a profile; a later successful read can discover the real nickname.
    assert_eq!(result["account"]["display_name"], "抖音账号");
    assert_eq!(service.list_accounts().unwrap().len(), 1);
    assert!(service.own_data().unwrap().works.is_none());
    assert!(!result.to_string().contains("private-marker"));
}

#[tokio::test]
async fn switching_current_login_keeps_historical_accounts_and_publications_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let png = png(&dir);
    let service = fixture(&dir, "switch", &png);
    state(
        &dir,
        json!({"logged_in":true,"pending":false,"account":{"open_id":"open-old","nickname":"旧账号","short_id":111111}}),
    );
    let previous = service.finish_douyin_login().await.unwrap();
    let old_id = previous["account"]["id"].as_str().unwrap().to_string();
    // Give the historical account a project ownership relation; this must survive a switch.
    service
        .add_account(AddAccountRequest {
            display_name: "外部发布账号".into(),
            account_id: None,
            external_id: None,
        })
        .unwrap();
    // A second scan is explicitly forced; begin without force reuses the current login.
    let reused = service.begin_douyin_login(false).await.unwrap();
    assert_eq!(reused["data"]["reused"], true);
    assert!(reused["data"].get("qr_image_url").is_none());
    state(
        &dir,
        json!({"logged_in":true,"pending":false,"account":{"open_id":"open-new","nickname":"新账号","short_id":222222}}),
    );
    let begun = service.begin_douyin_login(true).await.unwrap();
    assert!(begun["data"].get("qr_image_url").is_some());
    // Swap the fixture's active account, representing a confirmed QR for another Douyin user.
    state(
        &dir,
        json!({"logged_in":true,"pending":true,"attempts":1,"scanned":true,"account":{"open_id":"open-new","nickname":"新账号","short_id":222222}}),
    );
    let _completed = service.poll_douyin_login().await.unwrap();
    let current = service.finish_douyin_login().await.unwrap();
    let accounts = service.list_accounts().unwrap();
    assert_eq!(accounts.len(), 3, "old and manual records must remain");
    let old = accounts.iter().find(|a| a.id == old_id).unwrap();
    assert_eq!(old.credential_status, "signed_out");
    assert_eq!(old.metadata["current_official_login"], false);
    let active: Vec<_> = accounts
        .iter()
        .filter(|a| {
            a.credential_status == "active"
                && a.metadata.get("current_official_login") == Some(&json!(true))
        })
        .collect();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].display_name, "新账号");
    assert_ne!(active[0].id, old_id);
    assert_eq!(current["account"]["external_id"], "open-new");
    // All provider availability remains unrelated to TikHub.
    assert!(!service.tikhub_status().unwrap().configured);
}

#[tokio::test]
async fn link_confirms_identity_preserves_local_id_and_rejects_ambiguous_links() {
    let dir = tempfile::tempdir().unwrap();
    let png = png(&dir);
    let service = fixture(&dir, "link", &png);
    let manual = service
        .add_account(AddAccountRequest {
            display_name: "我的旧发布桥".into(),
            account_id: Some("legacy-bridge".into()),
            external_id: None,
        })
        .unwrap();
    state(
        &dir,
        json!({"logged_in":true,"pending":false,"account":{"open_id":"open-link","nickname":"实际昵称","short_id":313131}}),
    );
    let result = service.finish_douyin_login().await.unwrap();
    assert_eq!(result["unlinked_accounts"][0]["id"], manual.id);
    let temp_id = result["account"]["id"].as_str().unwrap().to_string();
    assert!(
        service.link_official_account(&temp_id).await.is_err(),
        "same record link is invalid"
    );
    let linked = service
        .link_official_account("legacy-bridge")
        .await
        .unwrap();
    assert_eq!(linked["account"]["id"], "legacy-bridge");
    assert_eq!(linked["account"]["display_name"], "实际昵称");
    assert_eq!(linked["account"]["external_id"], "open-link");
    let accounts = service.list_accounts().unwrap();
    assert_eq!(
        accounts.len(),
        1,
        "temporary discovered record is merged into the original"
    );
    assert_eq!(accounts[0].id, "legacy-bridge");
    assert!(accounts[0].metadata["bridge_configured"].as_bool() == Some(false));
    // A different platform ID must not overwrite an already-linked manual record.
    state(
        &dir,
        json!({"logged_in":true,"pending":false,"account":{"open_id":"open-another","nickname":"别人","short_id":414141}}),
    );
    let another = service.finish_douyin_login().await.unwrap();
    assert!(another["account"]["id"] != "legacy-bridge");
    assert!(service
        .link_official_account("legacy-bridge")
        .await
        .is_err());
}
