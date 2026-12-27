# 应用内更新（当前仅 GitHub Releases）

小芽从 **v0.1.1** 起内置 GitHub 在线更新。用户只需要在 GitHub 公开仓库发布带 `latest.json` 的 Release，应用内即可完成：

> 设置 → 关于与更新 → 检查更新 → 下载 → 签名校验 → 启动 NSIS 安装 → 自动重启

当前只配置 GitHub 一个来源：`https://github.com/sqdpt666/xiaoya/releases/latest/download/latest.json`。没有配置 Gitee 更新源。

> 说明：应用的包/应用标识为反向域名形式 **`top.pengtao666.xiaoya`**（用于 `tauri.conf.json` 的 `identifier`、Windows 应用配置目录等包路径），它不是需要解析的公网域名，也不作为更新源。更新源仍然只有上面的 GitHub Releases；旧占位标识 `com.frameflow.desktop` 对应的本地工作区会在升级后继续被识别。

## 用户怎么用

1. 打开「设置」，滚动到底部的「关于与更新」。
2. 看到当前版本和「检查更新」按钮。点击后通过 HTTPS 访问 GitHub Releases 上最新正式发布的 `latest.json`。
3. 有新版时显示版本号、发布日期和更新说明；点击「下载、校验并安装 vX.Y.Z」，确认后应用会下载更新包并显示进度。
4. 下载完成后，Rust 后端用内置公钥校验 Tauri/minisign 签名；**只有校验通过才会启动安装程序**。随后小芽退出，NSIS 安装器被动模式安装，并在完成后重启到新版本。
5. 项目、素材、工作区配置保存在工作区目录，更新不会删除。

注意：

- 只有点击「检查更新」时才会访问 GitHub；不会在后台上传工作区数据。
- 如果 GitHub 无法访问（断网、被网络环境阻断、仓库没有 Release 等），界面会显示错误，不会安装任何文件；可稍后重试或在浏览器打开 GitHub Releases 手动下载安装。
- 首个带更新模块的版本需要**手动安装一次**（v0.1.0 及更早版本没有更新模块）；从 v0.1.1 起，后续版本可以应用内更新。
- 面向 Windows x64，使用 NSIS 安装器。其他平台尚未配置。
- 更新包签名用于防止篡改；它不等同于 Windows Authenticode 代码签名，SmartScreen 仍可能对未做 Authenticode 签名的安装包给出提示。

## 签名密钥与 GitHub Secrets

密钥已在本机生成（无需把私钥放进仓库或聊天）：

- 私钥：`.secrets/xiaoya-updater.key`（被 `.gitignore` 忽略，**不要提交**）
- 公钥：`.secrets/xiaoya-updater.key.pub`（公钥已写入 `crates/frameflow-desktop/tauri.conf.json` 的 `plugins.updater.pubkey`，公钥可以公开）

请立刻把私钥文件安全备份到 GitHub Actions Secrets 和离线位置；丢失私钥后将无法再给已安装用户发布可验证的新版本。若给私钥设置了密码，还要设置对应密码 Secret。

在 GitHub 仓库 **Settings → Secrets and variables → Actions → New repository secret** 添加：

| Secret | 内容 |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | 私钥文件的完整文本（`.secrets/xiaoya-updater.key` 的内容，不要公开发送） |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 生成密钥时设置的密码；本次生成的密钥未设密码，可留空不创建 |

`GITHUB_TOKEN` 由 GitHub Actions 自动提供，用于上传 Release；不需要手动创建（仓库 `Workflow permissions` 需允许 Actions 读写，工作流已声明 `contents: write`）。

## 发布新版本的步骤

1. 修改版本号（三处保持一致）：仓库根 `Cargo.toml` 的 `[workspace.package].version`、`crates/frameflow-desktop/tauri.conf.json` 的 `version`，然后运行 `cargo check` 更新 `Cargo.lock` 中工作区版本。
2. 如果新增/升级了依赖，重新生成并同步第三方许可清单（见 `scripts/third_party_notices.py` 与 `crates/frameflow-desktop/resources/third-party/`）。
3. 本地验证：`python scripts/build_ui.py`、`cargo test --offline -p frameflow-app --lib` 等；更新相关改动建议再跑构建检查。
4. 提交并推送 `main`，然后打标签并推送：

   ```powershell
   git add -A
   git commit -m "release: v0.1.1 — GitHub in-app updates"
   git tag v0.1.1
   git push origin main
   git push origin v0.1.1
   ```

5. GitHub Actions 的 `Release Windows updater artifacts` 工作流会自动：
   - 校验标签 `vX.Y.Z` 与 `tauri.conf.json` 版本一致、签名 Secret 存在；
   - 用 Tauri 2.13.1 构建 NSIS 安装器，并利用 `TAURI_SIGNING_PRIVATE_KEY` 生成 `.sig`（`createUpdaterArtifacts: true`）；
   - 用 `scripts/make_update_manifest.py` 生成 `latest.json` 与 `SHA256SUMS.txt`；
   - 先创建 **草稿 Release** 上传 `xiaoya_X.Y.Z_x64-setup.exe`、同名 `.sig`、`latest.json`、`SHA256SUMS.txt`，全部完成后再发布并标记 Latest。这样客户端不会在安装包还没上传完时读到新清单。
6. 发布完成后，已安装 v0.1.1+ 的用户打开「设置 → 关于与更新」点击「检查更新」即可。

> 为什么不直接把 GitHub 仓库代码自动当更新？代码包没有构建好的安装器和签名，用户端无法直接安装。必须发布带签名安装包的 GitHub Release 与 `latest.json`。

## 本地构建与更新清单

PowerShell 示例（私钥路径请替换为自己的位置，避免把私钥写进命令历史/仓库）：

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = (Resolve-Path ".secrets/xiaoya-updater.key").Path
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
Push-Location crates/frameflow-desktop
# 不要加 --no-sign：它会同时跳过 Tauri Updater 的 .sig 生成
npx --yes @tauri-apps/cli@2.13.1 build --bundles nsis --ci --no-binary-patching
Pop-Location

python scripts/make_update_manifest.py `
  --version 0.1.1 `
  --tag v0.1.1 `
  --repo sqdpt666/xiaoya `
  --installer "target/release/bundle/nsis/小芽_0.1.1_x64-setup.exe" `
  --asset-name "xiaoya_0.1.1_x64-setup.exe" `
  --notes "小芽 v0.1.1 Windows x64 更新" `
  --out dist/latest.json
```

更新包签名使用 Tauri/minisign；`latest.json` 结构：

```json
{
  "version": "0.1.1",
  "notes": "更新说明",
  "pub_date": "2026-12-27T00:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "<由 Tauri 签名生成的 .sig 内容>",
      "url": "https://github.com/sqdpt666/xiaoya/releases/download/v0.1.1/xiaoya_0.1.1_x64-setup.exe"
    }
  }
}
```

## 安全约束

- 应用内置的是**公钥**；私钥只应在本地安全目录与 GitHub Actions Secrets 中。
- 更新清单来自 GitHub HTTPS，但应用不把清单本身当作可信：安装前强制做签名校验。`requireSignedVersion: true` 要求签名携带对应版本，防止用旧版已签名安装包冒充新版。
- 更新只能升级（Tauri Updater 默认只接受比当前版本更高的版本），不会自动降级。
- 下载失败、签名校验失败或安装启动失败都会显示错误并停止；不会安装未验签文件。
- 更新安装前请保存正在编辑的内容。更新包签名不是 Authenticode；若需要消除 SmartScreen 警告，应另行配置 Windows 代码签名。
- 仅配置 GitHub 一个来源；若以后增加 Gitee，应保持同一签名公钥与同一份签名安装包字节，并重新评估多源逻辑（Tauri `endpoints` 只在非 2xx 时回退，不能处理返回 200 的陈旧清单）。
