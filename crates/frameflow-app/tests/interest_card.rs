//! 兴趣卡官方 CLI 契约测试：每个 CLI 都是本地 Node 假进程，不联网、不读取
//! 真实登录凭据、不创建真实平台项目。
use frameflow_app::{InterestCardActionRequest, StudioService};
use frameflow_core::config::{AppConfig, InterestCardConfig};
use frameflow_core::error::FrameError;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

const FAKE_CLI: &str = r#"
const fs = require('node:fs');
const path = require('node:path');
const dir = fs.readFileSync(path.join(__dirname, 'fixture-path.txt'), 'utf8').trim();
const calls = path.join(dir, 'calls.jsonl');
const args = process.argv.slice(2);
fs.appendFileSync(calls, JSON.stringify(args) + '\n');
const statePath = path.join(dir, 'mode.json');
const mode = fs.existsSync(statePath) ? JSON.parse(fs.readFileSync(statePath, 'utf8')) : {};
const out = (value, code = 0) => { process.stdout.write(JSON.stringify(value) + '\n'); process.exitCode = code; };
const nested = (args[0] === 'create' && args[1] === 'status') ? 'create-status' : (args[0] === 'publish' || args[0] === 'review') ? args[0] + ':' + args[1] : args[0] === 'dev' ? 'dev:' + args[1] : args[0];
const cmd = nested;
if (mode.fail && mode.fail[cmd]) { out({ ok: false, error: mode.fail[cmd] }, 1); }
else if (cmd === 'status') { out({ ok: true, command: 'card-status', data: { projectId: 'proj-1', unsynced: { changed: [], deleted: [] }, conflicts: [], sandboxOnline: true } }); }
else if (cmd === 'push') { out({ ok: true, command: 'card-push', data: { committed: true, files: 1 } }); }
else if (cmd === 'verify') { out({ ok: true, command: 'card-verify', data: { ok: true, full: args.includes('--full') } }); }
else if (cmd === 'dev:restart') { out({ ok: true, command: 'card-dev', data: { previewReady: true } }); }
else if (cmd === 'dev:status') { out({ ok: true, command: 'card-dev', data: { previewReady: true, response: { running: true } } }); }
else if (cmd === 'publish:config') { out({ ok: true, command: 'card-publish', data: { name: '三分钟测一测', coverEditable: true, canSubmit: true } }); }
else if (cmd === 'precheck') { out({ ok: true, command: 'card-precheck', data: { canSubmit: true, checks: [] } }); }
else if (cmd === 'publish:submit') { out(mode.submitReply || { ok: true, command: 'card-publish', data: { submitted: true } }); }
else if (cmd === 'review:status') { out({ ok: true, command: 'card-review', data: { status: 'reviewing' } }); }
else if (cmd === 'rename') { out({ ok: true, command: 'card-rename', data: { name: args[args.indexOf('--name') + 1] } }); }
else if (cmd === 'list') { out({ ok: true, command: 'card-list', data: { total: 1, page: 1, pageSize: 20, projects: mode.projects || [{ id: 'proj-1', name: '三分钟测一测', url: 'https://creator.douyin.com/creator-micro/ai-application/project/detail/proj-1' }] } }); }
else if (cmd === 'create') { out(mode.createReply || { ok: true, command: 'card-create', data: { status: 'seeded', projectId: 'proj-1', projectName: args[args.indexOf('--name') + 1] || '空白兴趣卡' } }); }
else if (cmd === 'create-status') { out({ ok: true, command: 'card-create', data: { status: 'seeded', projectId: args[args.indexOf('--project') + 1] } }); }
else if (cmd === 'pull') {
  const target = args[2];
  fs.mkdirSync(target, { recursive: true });
  fs.writeFileSync(path.join(target, 'package.json'), JSON.stringify({ name: 'card-app' }));
  fs.mkdirSync(path.join(target, 'node_modules'), { recursive: true });
  fs.writeFileSync(path.join(target, 'node_modules', 'ignored.txt'), 'ignored');
  fs.mkdirSync(path.join(target, 'src'), { recursive: true });
  fs.writeFileSync(path.join(target, 'src', 'index.js'), 'console.log(1);');
  out({ ok: true, command: 'card-pull', data: { projectId: args[1], projectName: '三分钟测一测', projectUrl: 'https://creator.douyin.com/creator-micro/ai-application/project/detail/' + args[1] } });
}
else if (cmd === 'version') { out({ ok: true, command: 'version', data: { version: '0.1.21' } }); }
else if (cmd === 'whoami') { out({ ok: true, command: 'whoami', data: { uid: '10001' } }); }
else if (cmd === 'login') { out({ ok: true, command: 'login', data: { status: 'awaiting_authorization', verifyUrl: 'https://creator.douyin.com/creator-micro/ai-application/cli-auth?code=test', userMessage: '请在已登录抖音创作者中心的浏览器里打开授权链接', expiresAtText: '17:32:46', expiresInSeconds: 900 } }); }
else if (cmd === 'open') { out({ ok: true, command: 'card-open', data: { url: 'https://creator.douyin.com/creator-micro/ai-application/project/detail/proj-1' } }); }
else { out({ ok: false, error: { code: 'UNKNOWN', message: 'unexpected command ' + cmd } }, 1); }
"#;

struct Fixture {
    dir: tempfile::TempDir,
    node: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("fixture-path.txt"),
            dir.path().to_string_lossy().as_bytes(),
        )
        .unwrap();
        fs::write(dir.path().join("fake-cli.cjs"), FAKE_CLI).unwrap();
        let node = std::env::var("FRAMEFLOW_TEST_NODE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("node.exe"));
        let mut cfg = AppConfig::default();
        cfg.publishers.interest_card = InterestCardConfig {
            enabled: true,
            program: Some(node.to_string_lossy().to_string()),
            prefix_args: vec![dir
                .path()
                .join("fake-cli.cjs")
                .to_string_lossy()
                .to_string()],
            discover: false,
            timeout_secs: 20,
            create_timeout_secs: 20,
            ..Default::default()
        };
        // 默认关闭其它需要外部程序的集成；兴趣卡走的是自己的配置。
        cfg.publishers.douyin.enabled = false;
        cfg.jianying.enabled = false;
        cfg.tikhub.api_key_env = "FRAMEFLOW_TEST_INTEREST_CARD_NO_KEY".into();
        cfg.save(&dir.path().join("config.toml")).unwrap();
        Self { dir, node }
    }

    fn service(&self) -> StudioService {
        StudioService::open(self.dir.path()).unwrap()
    }

    fn set_mode(&self, mode: Value) {
        fs::write(self.dir.path().join("mode.json"), mode.to_string()).unwrap();
    }

    fn calls(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.dir.path().join("calls.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn action(&self, _service: &StudioService, action: &str) -> InterestCardActionRequest {
        InterestCardActionRequest {
            action: action.into(),
            ..Default::default()
        }
    }
}

#[tokio::test]
async fn list_is_read_only_and_maps_official_project_fields() {
    let fixture = Fixture::new();
    let service = fixture.service();
    let list = service
        .interest_card_list(Some("测"), Some(1), Some(10))
        .await
        .unwrap();
    assert_eq!(list.projects[0].id, "proj-1");
    assert_eq!(list.projects[0].name, "三分钟测一测");
    assert_eq!(list.total, 1);
    assert!(list.local.is_empty());
    let calls = fixture.calls();
    assert_eq!(calls.len(), 1);
    let args = &calls[0];
    assert_eq!(&args[..4], &["list", "--keyword", "测", "--page"]);
    assert_eq!(args.last().unwrap(), "--json");
    assert!(
        !args.iter().any(|a| a.contains("--caller-agent")),
        "list 不带调用者标记"
    );
}

#[tokio::test]
async fn create_requires_explicit_confirmation_and_preserves_project_id() {
    let fixture = Fixture::new();
    let service = fixture.service();
    let mut request = fixture.action(&service, "create");
    request.name = Some("每日灵感签".into());
    let error = service
        .interest_card_action(request.clone())
        .await
        .unwrap_err();
    assert!(matches!(error, FrameError::PermissionDenied(_)), "{error}");
    assert!(fixture.calls().is_empty(), "未确认不得调用 create");

    request.confirmed = true;
    let value = service.interest_card_action(request).await.unwrap();
    assert_eq!(value["result"]["status"], "seeded");
    assert_eq!(value["result"]["project_id"], "proj-1");
    let args = fixture.calls().remove(0);
    assert_eq!(args.last().unwrap(), "--json");
    assert!(args.iter().any(|a| a == "--caller-agent=xiaoya"));
    assert!(args.contains(&"--blank".to_string()));
}

#[tokio::test]
async fn running_create_follows_up_with_create_status_instead_of_creating_again() {
    let fixture = Fixture::new();
    fixture.set_mode(json!({"createReply": {"ok": true, "command": "card-create", "data": {"status": "running", "projectId": "proj-77"}}}));
    let mut request = fixture.action(&fixture.service(), "create");
    request.confirmed = true;
    let value = fixture
        .service()
        .interest_card_action(request)
        .await
        .unwrap();
    assert_eq!(value["result"]["status"], "running");
    assert_eq!(value["result"]["follow_up"]["status"], "seeded");
    let calls = fixture.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(&calls[1][..3], &["create", "status", "--project"]);
    assert_eq!(calls[1][3], "proj-77");
    assert!(calls[1].contains(&"--wait".to_string()));
}

#[tokio::test]
async fn pull_registers_local_copy_and_refuses_to_overwrite_it() {
    let fixture = Fixture::new();
    let service = fixture.service();
    let mut request = fixture.action(&service, "pull");
    request.project_id = Some("proj-1".into());
    let value = service.interest_card_action(request.clone()).await.unwrap();
    assert_eq!(value["result"]["project"]["name"], "三分钟测一测");
    assert_eq!(value["result"]["project"]["dir"], "interest-cards/proj-1");
    let revision = value["result"]["revision"].as_str().unwrap().to_string();
    assert_eq!(revision.len(), 32);
    // node_modules 不参与版本哈希；修改 src 文件才会改变版本。
    let src = fixture
        .dir
        .path()
        .join("interest-cards/proj-1/src/index.js");
    fs::write(&src, "console.log(2);").unwrap();
    assert_ne!(
        StudioService::interest_card_revision(src.parent().unwrap().parent().unwrap()).unwrap(),
        revision
    );
    let again = service.interest_card_action(request).await.unwrap_err();
    assert!(matches!(again, FrameError::Conflict(_)), "{again}");
    let pull_calls = fixture.calls().iter().filter(|a| a[0] == "pull").count();
    assert_eq!(pull_calls, 1, "已登记的工程不得重复 pull");
}

#[tokio::test]
async fn pull_rejects_path_like_project_ids_before_calling_cli() {
    let fixture = Fixture::new();
    let service = fixture.service();
    for bad in ["../../outside", "a/b", "C:\\Windows", "", ".hidden"] {
        let mut request = fixture.action(&service, "pull");
        request.project_id = Some(bad.into());
        let _ = service.interest_card_action(request).await.unwrap_err();
    }
    assert!(fixture.calls().is_empty());
}

#[tokio::test]
async fn submit_requires_confirmation_and_matching_revision() {
    let fixture = Fixture::new();
    let service = fixture.service();
    let mut pull = fixture.action(&service, "pull");
    pull.project_id = Some("proj-1".into());
    let pulled = service.interest_card_action(pull).await.unwrap();
    let revision = pulled["result"]["revision"].as_str().unwrap().to_string();

    let mut submit = fixture.action(&service, "submit");
    submit.project_id = Some("proj-1".into());
    let denied = service
        .interest_card_action(submit.clone())
        .await
        .unwrap_err();
    assert!(
        matches!(denied, FrameError::PermissionDenied(_)),
        "{denied}"
    );
    assert!(
        !fixture.calls().iter().any(|a| a[0] == "publish"),
        "未确认不得提交"
    );

    submit.confirmed = true;
    let missing = service
        .interest_card_action(submit.clone())
        .await
        .unwrap_err();
    assert!(matches!(missing, FrameError::Validation(_)), "{missing}");

    submit.confirmed_revision = Some("00000000000000000000000000000000".into());
    let mismatch = service
        .interest_card_action(submit.clone())
        .await
        .unwrap_err();
    assert!(matches!(mismatch, FrameError::Conflict(_)), "{mismatch}");

    submit.confirmed_revision = Some(revision.clone());
    let ok = service.interest_card_action(submit.clone()).await.unwrap();
    assert_eq!(ok["result"]["confirmed_revision"], revision);
    assert_eq!(ok["result"]["data"]["submitted"], true);

    // 本地改动后旧确认失效。
    fs::write(
        fixture
            .dir
            .path()
            .join("interest-cards/proj-1/src/index.js"),
        "console.log(3);",
    )
    .unwrap();
    let stale = service
        .interest_card_action(submit.clone())
        .await
        .unwrap_err();
    assert!(matches!(stale, FrameError::Conflict(_)), "{stale}");

    // 平台拒绝时如实返回 ok=false，而不伪造成功。
    fixture.set_mode(json!({"submitReply": {"ok": false, "error": {"code": "CARD_VERSION_IN_FLIGHT", "message": "已有版本在审"}}}));
    let new_revision =
        StudioService::interest_card_revision(&fixture.dir.path().join("interest-cards/proj-1"))
            .unwrap();
    submit.confirmed_revision = Some(new_revision);
    let rejected = service.interest_card_action(submit).await.unwrap();
    assert_eq!(rejected["result"]["ok"], false);
    assert_eq!(
        rejected["result"]["error"]["code"],
        "CARD_VERSION_IN_FLIGHT"
    );
}

#[tokio::test]
async fn verify_and_dev_use_official_flags_and_status_updates_preview_state() {
    let fixture = Fixture::new();
    let service = fixture.service();
    let mut pull = fixture.action(&service, "pull");
    pull.project_id = Some("proj-1".into());
    service.interest_card_action(pull).await.unwrap();

    let mut verify = fixture.action(&service, "verify");
    verify.project_id = Some("proj-1".into());
    verify.full = true;
    let verified = service.interest_card_action(verify).await.unwrap();
    assert_eq!(verified["result"]["ok"], true);
    assert_eq!(verified["result"]["data"]["full"], true);

    let mut dev = fixture.action(&service, "dev");
    dev.project_id = Some("proj-1".into());
    let restarted = service.interest_card_action(dev).await.unwrap();
    assert_eq!(restarted["result"]["ok"], true);
    let local = service
        .interest_card_list(None, None, None)
        .await
        .unwrap()
        .local;
    let entry = local.iter().find(|e| e.project_id == "proj-1").unwrap();
    assert_eq!(entry.last_action, "dev restart");
    assert_eq!(entry.preview_ready, Some(true));
    let calls = fixture.calls();
    assert!(calls.iter().any(|a| a[0] == "dev" && a[1] == "restart"));
    assert!(calls.iter().any(|a| a[0] == "dev" && a[1] == "status"));
}

#[tokio::test]
async fn login_begin_returns_raw_link_message_without_credentials() {
    let fixture = Fixture::new();
    let service = fixture.service();
    let value = service
        .interest_card_action(fixture.action(&service, "login"))
        .await
        .unwrap();
    assert_eq!(value["result"]["status"], "awaiting_authorization");
    assert!(value["result"]["user_message"]
        .as_str()
        .unwrap()
        .contains("授权链接"));
    assert_eq!(value["result"]["expires_at_text"], "17:32:46");
    assert_eq!(
        value["result"]["verify_url"],
        "https://creator.douyin.com/creator-micro/ai-application/cli-auth?code=test"
    );
    assert_eq!(value["result"]["expires_in_seconds"], 900);
    let calls = fixture.calls();
    assert_eq!(calls[0][..4], ["login", "--platform", "creator", "--json"]);
    let whoami = service.interest_card_whoami().await.unwrap();
    assert_eq!(whoami["logged_in"], true);
}

#[tokio::test]
async fn status_reports_cli_version_without_network() {
    let fixture = Fixture::new();
    let status = fixture.service().interest_card_status().await;
    assert!(status.cli_available);
    assert_eq!(status.cli_version.as_deref(), Some("0.1.21"));
    let calls = fixture.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0][..2], ["version", "--json"]);
}

#[tokio::test]
async fn local_actions_refuse_unknown_projects_and_cli_failures_are_structured() {
    let fixture = Fixture::new();
    let service = fixture.service();
    let mut push = fixture.action(&service, "push");
    push.project_id = Some("missing".into());
    let error = service.interest_card_action(push).await.unwrap_err();
    assert!(matches!(error, FrameError::NotFound(_)), "{error}");
    assert!(fixture.calls().is_empty());

    fixture.set_mode(
        json!({"fail": {"list": {"code": "CARD_AUTH_EXPIRED", "message": "login expired"}}}),
    );
    let error = service
        .interest_card_list(None, None, None)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("CARD_AUTH_EXPIRED"), "{error}");
}

/// 模拟 npm：记录参数，成功时在 `--prefix` 下写出官方包入口和一个可运行的
/// 假兴趣卡 CLI；失败行为由 `npm-mode.json` 控制。不会访问网络。
const FAKE_NPM: &str = r#"
const fs = require('node:fs');
const path = require('node:path');
const dir = fs.readFileSync(path.join(__dirname, 'fixture-path.txt'), 'utf8').trim();
const args = process.argv.slice(2);
fs.appendFileSync(path.join(dir, 'npm-calls.jsonl'), JSON.stringify(args) + '\n');
const modePath = path.join(dir, 'npm-mode.json');
const mode = fs.existsSync(modePath) ? JSON.parse(fs.readFileSync(modePath, 'utf8')) : {};
if (mode.fail) { process.stderr.write(mode.fail + '\n'); process.exit(mode.code || 1); }
if (args[0] !== 'install' || !args.includes('--global')) { process.stderr.write('unexpected npm args: ' + args.join(' ')); process.exit(2); }
const prefix = args[args.indexOf('--prefix') + 1];
const pkg = path.join(prefix, 'node_modules', '@open-dy', 'interest-card-cli');
fs.mkdirSync(path.join(pkg, 'dist', 'bin'), { recursive: true });
fs.writeFileSync(path.join(pkg, 'package.json'), JSON.stringify({ name: '@open-dy/interest-card-cli', version: mode.version || '0.1.22' }));
if (!mode.noScript) {
  fs.writeFileSync(path.join(pkg, 'dist', 'bin', 'interest-card-cli.js'), [
    "const fs = require('node:fs');",
    "const a = process.argv.slice(2);",
    "fs.appendFileSync(" + JSON.stringify(path.join(dir, 'calls.jsonl')) + ", JSON.stringify(a) + '\\n');",
    "if (a[0] === 'version') process.stdout.write(JSON.stringify({ ok: true, command: 'version', data: { version: '0.1.22' } }));",
    "else if (a[0] === 'whoami') process.stdout.write(JSON.stringify({ ok: true, command: 'whoami', data: { uid: '42' } }));",
    "else process.stdout.write(JSON.stringify({ ok: false, error: { code: 'UNKNOWN', message: 'unexpected ' + a[0] } }));",
  ].join('\n'));
}
process.stdout.write('added 31 packages\n');
"#;

const FAKE_NODE: &str = "process.stdout.write('v20.11.0\\n');\n";

impl Fixture {
    /// 没有可发现的 CLI，只有测试配置的 Node/npm 替身；安装目录位于工作区。
    fn installer() -> Self {
        let fixture = Self::new();
        let dir = fixture.dir.path();
        fs::write(dir.join("fake-npm.cjs"), FAKE_NPM).unwrap();
        fs::write(dir.join("fake-node.cjs"), FAKE_NODE).unwrap();
        // 用安装场景的配置重写 fixture：不指定 program，也不做宿主 PATH 发现。
        let mut cfg = AppConfig::default();
        cfg.publishers.interest_card = InterestCardConfig {
            enabled: true,
            program: None,
            prefix_args: vec![],
            discover: false,
            install_prefix: Some("tools/interest-card-cli".into()),
            npm_program: Some(fixture.node.to_string_lossy().to_string()),
            npm_prefix_args: vec![dir.join("fake-npm.cjs").to_string_lossy().to_string()],
            node_program: Some(fixture.node.to_string_lossy().to_string()),
            node_prefix_args: vec![],
            timeout_secs: 20,
            create_timeout_secs: 20,
        };
        cfg.publishers.douyin.enabled = false;
        cfg.jianying.enabled = false;
        cfg.tikhub.api_key_env = "FRAMEFLOW_TEST_INTEREST_CARD_NO_KEY".into();
        cfg.save(&dir.join("config.toml")).unwrap();
        fixture
    }

    fn npm_calls(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.dir.path().join("npm-calls.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

#[tokio::test]
async fn one_click_install_uses_official_source_and_registers_managed_cli() {
    let fixture = Fixture::installer();
    let service = fixture.service();
    let before = service.interest_card_status().await;
    assert!(!before.cli_available);
    assert!(before.installer.can_install, "{}", before.installer.detail);
    assert!(before.installer.node_supported);
    assert!(before
        .installer
        .node_version
        .as_deref()
        .unwrap()
        .starts_with('v'));

    let outcome = service.interest_card_install().await.unwrap();
    assert!(outcome.installed_now);
    assert!(!outcome.already_installed);
    assert_eq!(outcome.version, "0.1.22");
    assert!(outcome.status.cli_available);
    assert_eq!(outcome.status.cli_version.as_deref(), Some("0.1.22"));

    let npm_calls = fixture.npm_calls();
    assert_eq!(npm_calls.len(), 1, "只应调用一次 npm");
    let args = &npm_calls[0];
    assert_eq!(&args[..2], ["install", "--global"]);
    let prefix = &args[args.iter().position(|a| a == "--prefix").unwrap() + 1];
    assert_eq!(
        PathBuf::from(prefix),
        fixture.dir.path().join("tools").join("interest-card-cli")
    );
    // npm 12 要求作用域源用等号形式；分开写会被当作位置参数并报 EALLOWREMOTE。
    assert!(
        args.contains(&"--registry=https://registry.npmjs.org/".to_string()),
        "{args:?}"
    );
    assert!(
        args.contains(&"--@open-dy:registry=https://registry.npmjs.org/".to_string()),
        "{args:?}"
    );
    assert!(args.contains(&"@open-dy/interest-card-cli@beta".to_string()));
    assert!(args.contains(&"--no-audit".to_string()));
    assert!(args.contains(&"--no-fund".to_string()));

    // 安装后的真实探测走官方 version/whoami 命令，且用的是托管脚本。
    let calls = fixture.calls();
    assert!(calls
        .iter()
        .any(|a| a[0] == "version" && a.last().unwrap() == "--json"));
    let whoami = service.interest_card_whoami().await.unwrap();
    assert_eq!(whoami["logged_in"], true);
    assert_eq!(whoami["uid"], "42");

    // 二次点击不重复下载；工作区重新打开后无需重启仍能发现。
    let again = service.interest_card_install().await.unwrap();
    assert!(again.already_installed);
    assert!(!again.installed_now);
    assert_eq!(fixture.npm_calls().len(), 1);
    let reopened = fixture.service();
    let status = reopened.interest_card_status().await;
    assert!(
        status.cli_available,
        "重新打开工作区后应仍能发现一键安装的 CLI"
    );
    let record: Value = serde_json::from_str(
        &fs::read_to_string(fixture.dir.path().join("data/interest-card-cli.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(record["version"], "0.1.22");
    assert_eq!(record["registry"], "https://registry.npmjs.org/");
    assert_eq!(record["package"], "@open-dy/interest-card-cli@beta");
    assert!(record["script"]
        .as_str()
        .unwrap()
        .ends_with("interest-card-cli.js"));
}

#[tokio::test]
async fn one_click_install_reports_npm_failure_and_never_fakes_success() {
    let fixture = Fixture::installer();
    fs::write(
        fixture.dir.path().join("npm-mode.json"),
        json!({"fail": "npm error code E404\nnpm error 404 Not Found - GET https://registry.npmjs.org/@open-dy%2finterest-card-cli", "code": 1}).to_string(),
    )
    .unwrap();
    let service = fixture.service();
    let error = service.interest_card_install().await.unwrap_err();
    let message = error.to_string();
    assert!(message.contains("安装失败"), "{message}");
    assert!(message.contains("E404"), "{message}");
    assert_eq!(fixture.npm_calls().len(), 1);
    let status = service.interest_card_status().await;
    assert!(!status.cli_available);
    assert!(!fixture
        .dir
        .path()
        .join("data/interest-card-cli.json")
        .exists());
}

#[tokio::test]
async fn one_click_install_does_not_claim_success_without_the_official_entrypoint() {
    let fixture = Fixture::installer();
    fs::write(
        fixture.dir.path().join("npm-mode.json"),
        json!({"noScript": true}).to_string(),
    )
    .unwrap();
    let service = fixture.service();
    let error = service.interest_card_install().await.unwrap_err();
    assert!(error.to_string().contains("未在"), "{error}");
    let status = service.interest_card_status().await;
    assert!(!status.cli_available);
    assert!(!fixture
        .dir
        .path()
        .join("data/interest-card-cli.json")
        .exists());
}

#[tokio::test]
async fn one_click_install_requires_node_22_and_does_not_run_npm_before_that() {
    let fixture = Fixture::installer();
    let mut cfg = AppConfig::load(&fixture.dir.path().join("config.toml")).unwrap();
    cfg.publishers.interest_card.node_prefix_args = vec![fixture
        .dir
        .path()
        .join("fake-node.cjs")
        .to_string_lossy()
        .to_string()];
    cfg.save(&fixture.dir.path().join("config.toml")).unwrap();
    let service = fixture.service();
    let status = service.interest_card_status().await;
    assert!(!status.installer.node_supported);
    assert!(!status.installer.can_install);
    assert_eq!(status.installer.node_version.as_deref(), Some("v20.11.0"));
    assert!(
        status.installer.detail.contains("22+"),
        "{}",
        status.installer.detail
    );
    let error = service.interest_card_install().await.unwrap_err();
    assert!(matches!(error, FrameError::Capability(_)), "{error}");
    assert!(error.to_string().contains("22+"), "{error}");
    assert!(
        fixture.npm_calls().is_empty(),
        "Node 版本不够时不得启动 npm"
    );
}
