# 应用内更新（GitHub Releases）

小芽内置 GitHub 在线更新（Windows x64）。在 GitHub 公开仓库发布带 `latest.json` 的正式 Release 后，用户即可在应用内完成：

> 设置 → 关于与更新 → 检查更新 → 下载 → 签名校验 → 启动 NSIS 安装 → 自动重启

唯一更新源：`https://github.com/sqdpt666/xiaoya/releases/latest/download/latest.json`。

> 说明：应用的包/应用标识为反向域名形式 **`top.pengtao666.xiaoya`**（用于 `tauri.conf.json` 的 `identifier`、Windows 应用配置目录等包路径），它不是需要解析的公网域名，也不作为更新源。

## 用户怎么用

1. 打开「设置」，滚动到底部的「关于与更新」。
2. 点击「检查更新」，通过 HTTPS 读取 GitHub Releases 上最新的 `latest.json`。
3. 有新版时显示版本号、发布日期和更新说明；点击「下载、校验并安装 vX.Y.Z」，确认后应用下载更新包并显示进度。
4. 下载完成后，Rust 后端使用内置公钥校验 Tauri/minisign 签名；**只有校验通过才会启动安装程序**。随后小芽退出，NSIS 安装器以被动模式安装，并在完成后重启到新版本。
5. 项目、素材、工作区配置保存在工作区目录，更新不会删除。

注意：

- 只有点击「检查更新」时才会访问 GitHub，不会在后台上传工作区数据。
- 如果 GitHub 无法访问（断网、网络受限，或仓库尚未发布 Release），界面会显示错误，不会安装任何文件；可以稍后重试，或在浏览器打开 [GitHub Releases](https://github.com/sqdpt666/xiaoya/releases) 手动下载安装。
- 首次安装请手动下载安装包；安装 1.0.0 或更高版本后，后续版本可直接应用内更新。
- 仅支持 Windows x64 的 NSIS 安装包。
- 更新包签名用于验证来源与完整性，不等同于 Windows Authenticode 代码签名；SmartScreen 仍可能提示。

## 签名密钥与 GitHub Secrets

应用内置验证更新所用公钥，并写在 `crates/frameflow-desktop/tauri.conf.json` 的 `plugins.updater.pubkey`（公钥可以公开）。对应的私钥由维护者离线保管，**不要提交到仓库或发送到聊天、Issue**。

发布前，在 GitHub 仓库 **Settings → Secrets and variables → Actions → New repository secret** 添加：

| Secret | 内容 |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | 更新签名私钥文件的完整文本 |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 私钥设置了密码时填写；未设密码可不创建 |

`GITHUB_TOKEN` 由 GitHub Actions 自动提供，用于上传 Release；不需要手动创建（工作流已声明 `contents: write`）。请妥善备份私钥；丢失私钥后将无法再给已安装用户发布可验证的新版本。

## 发布新版本

1. 同步修改版本号：仓库根 `Cargo.toml` 的 `[workspace.package].version` 与 `crates/frameflow-desktop/tauri.conf.json` 的 `version`，然后运行 `cargo check` 更新 `Cargo.lock`。
2. 如新增或升级了依赖，用 `python scripts/third_party_notices.py` 重新生成许可清单，并同步到 `crates/frameflow-desktop/resources/third-party/`。
3. 提交并推送 `main`，然后创建并推送版本标签：

   ```powershell
   git add -A
   git commit -m "release: v1.0.0"
   git tag v1.0.0
   git push origin main
   git push origin v1.0.0
   ```

4. GitHub Actions 工作流 `Release Windows updater artifacts` 会自动：
   - 校验标签 `vX.Y.Z` 与 `tauri.conf.json` 版本一致、签名 Secret 存在；
   - 使用 Tauri CLI 构建 NSIS 安装器，并通过 `TAURI_SIGNING_PRIVATE_KEY` 生成 `.sig`（`createUpdaterArtifacts: true`）；
   - 通过 `scripts/make_update_manifest.py` 生成 `latest.json` 与 `SHA256SUMS.txt`；
   - 先创建**草稿 Release**，上传 `xiaoya_X.Y.Z_x64-setup.exe`、同名 `.sig`、`latest.json`、`SHA256SUMS.txt`，全部完成后再正式发布。这样客户端不会在安装包尚未上传完整时读到新清单。
5. 发布完成后，已安装 1.0.0 或更高版本的用户在「设置 → 关于与更新」点击「检查更新」即可收到新版本。

> 仅推送代码标签不会提供可安装更新：客户端需要 Release 中已签名的安装器与 `latest.json`。

## 本地构建与更新清单

PowerShell 示例（先设置好签名私钥路径；不要将私钥内容写进仓库或命令历史）：

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "<私钥文件路径>"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
Push-Location crates/frameflow-desktop
# 不要加 --no-sign：它也会跳过 Tauri Updater 的 .sig 生成
npx --yes @tauri-apps/cli@2.13.1 build --bundles nsis --ci --no-binary-patching
Pop-Location

python scripts/make_update_manifest.py `
  --version 1.0.0 `
  --tag v1.0.0 `
  --repo sqdpt666/xiaoya `
  --installer "target/release/bundle/nsis/小芽_1.0.0_x64-setup.exe" `
  --asset-name "xiaoya_1.0.0_x64-setup.exe" `
  --notes "小芽 v1.0.0 Windows x64 更新" `
  --out dist/latest.json
```

`latest.json` 结构：

```json
{
  "version": "1.0.0",
  "notes": "更新说明",
  "pub_date": "2026-12-27T00:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "<由 Tauri 签名生成的 .sig 内容>",
      "url": "https://github.com/sqdpt666/xiaoya/releases/download/v1.0.0/xiaoya_1.0.0_x64-setup.exe"
    }
  }
}
```

## 安全约束

- 应用只内置**公钥**；私钥仅保存在维护者安全存储与 GitHub Actions Secrets 中。
- 更新清单来自 GitHub HTTPS，但应用不把清单本身当作可信：安装前强制做签名校验。`requireSignedVersion: true` 要求签名携带对应版本，防止用旧版已签名安装包冒充新版。
- Tauri Updater 只接受高于当前版本的更新，不会自动降级。
- 下载失败、签名校验失败或安装启动失败都会显示错误并停止，不会安装未验签文件。
- 更新安装前请保存正在编辑的内容。更新包签名不等同于 Authenticode；如需减少 SmartScreen 提示，应另行配置 Windows 代码签名。
- 当前仅配置 GitHub Releases 一个来源。
