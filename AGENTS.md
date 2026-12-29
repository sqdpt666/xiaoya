# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

小芽 (FrameFlow / Xiaoya) — a **Windows-only** local short-video creation workbench: Rust workspace + **Tauri 2 (WebView2)** + **framework-free HTML/CSS/JS** (no bundler, no npm dependencies for the UI). Frames, covers and mascot overlays are painted in Rust (`tiny-skia` + `fontdue`) and piped as raw RGBA into **FFmpeg**; FFmpeg only encodes/mixes/probes, never draws text.

UI copy, domain terms and user-facing `FrameError` messages are in Chinese. Keep new user-visible strings and error messages in Chinese.

**Removed legacy surfaces — do not reintroduce or target them:**
- There is **no product CLI** (`frameflow init/produce/publish ...` does not exist) and **no HTTP server / Axum / `http://127.0.0.1:8765`**. `[server]` in `config.toml` is vestigial.
- `/api/...` strings still exist everywhere, but only as **in-process operation IDs** passed to `frameflow_bridge::dispatch` (and as path suffixes for the `ff://` protocol).
- `frameflow-testkit` is a **test-only helper binary**, never bundled by Tauri and never a user-facing entry point.

## Common commands (Windows)

Prerequisites: Windows 10/11 x64, Rust stable MSVC, VS C++ Build Tools + Windows SDK, WebView2 Runtime, Node.js 20+ (22+ for smoke scripts and the interest-card CLI), Python 3, and FFmpeg/FFprobe (required by rendering integration tests; `tests/pipeline.rs` invokes `ffmpeg` from `PATH`). In-app FFmpeg download (`POST /api/engine/install`) installs into a workspace's `tools/ffmpeg/bin`, not system `PATH`.

```bash
# Build & run desktop (binary name is frameflow, package is frameflow-desktop)
cargo build -p frameflow-desktop          # -> target/debug/frameflow.exe
cargo build --release -p frameflow-desktop
FRAMEFLOW_WORKSPACE=/path/to/ws ./target/debug/frameflow.exe   # override workspace

# Same exe in headless stdio MCP mode (stdout = JSON-RPC only, logs -> stderr)
./target/debug/frameflow.exe --workspace /path/to/ws mcp serve

# Tests (workspace default is bundled SQLite via rusqlite)
cargo test --workspace
cargo check --workspace --tests
cargo test -p frameflow-app --test channels                 # one integration file: crates/frameflow-app/tests/channels.rs
cargo test -p frameflow-app --test pipeline clip_is_visible_only_during_its_shot_and_holds_last_frame
cargo test -p frameflow-core --lib config                   # unit tests by substring

# UI bundle (usually unnecessary manually: build.rs runs on cargo build)
python scripts/build_ui.py

# Desktop release bundle (run from crates/frameflow-desktop so tauri.conf.json is found)
cd crates/frameflow-desktop && npx --yes @tauri-apps/cli@2.13.1 build --bundles nsis --ci --no-binary-patching
```

Notes on building/testing/releasing:
- **`.cargo/config.toml` is local/gitignored** and points crates-io at `rsproxy-sparse`. Tests and docs reference `--offline` / `--locked` — both work once deps are cached.
- There is **no CI running `cargo test`, `clippy`, or `fmt`** (`.github/workflows/release.yml` runs only on `v*` tags; no `clippy.toml`/`rustfmt.toml`).
- `frameflow-app` tests use `tempfile` workspaces, `AiProviderKind::Builtin` + `TtsProviderKind::Silence` (or `mock` HTTP servers), and reduced canvas/fps so real FFmpeg renders run fast. The real FFmpeg-download test in `src/engine_install.rs` is `#[ignore]` (hits GitHub network).
- **Do not pass `--no-sign`** to Tauri CLI: it also disables Tauri Updater `.sig` generation. Local signed builds need `TAURI_SIGNING_PRIVATE_KEY` (+ optional `_PASSWORD`); release CI requires the tag to equal `v<tauri.conf.json version>`.
- **Release version bump:** update both root `Cargo.toml` `[workspace.package].version` and `crates/frameflow-desktop/tauri.conf.json` `version`, run `cargo check` to refresh `Cargo.lock`. If dependencies changed, run `python scripts/third_party_notices.py` and sync its output into `crates/frameflow-desktop/resources/third-party/` (those files are bundled into NSIS via `tauri.conf.json` `bundle.resources`). Updater manifest: `python scripts/make_update_manifest.py`.

### Black-box and desktop smoke scripts (local, gitignored)

Build test binaries first: `cargo build -p frameflow-desktop -p frameflow-testkit` (several scripts look for `frameflow-testkit.exe` next to `--exe`, or take `--helper-exe`).

- `python scripts/mcp_smoke.py --exe target/debug/frameflow.exe --workspace .research/mcp-smoke-ws` (use a fresh workspace dir). **Watch out:** `mcp_smoke.py` currently asserts `len(names) == 31` at line ~213 while `frameflow-mcp` defines **33** tools; `docs/architecture.md` says 28. All three disagree — update the local script's count if running it.
- `python scripts/capability_acceptance.py --exe target/debug/frameflow-testkit.exe --workspace <new-empty-dir>` — bridge-level capability/provider-protocol acceptance via testkit's `api <METHOD> <PATH> [JSON]` against local mock servers (no paid API calls).
- `node scripts/desktop_smoke.mjs --exe target/debug/frameflow.exe --workspace demo-workspace` — launches the real Tauri window against a **temp copy** of `--workspace` with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=...` and drives it over CDP (no Chrome needed). Variants: `channels_desktop_smoke.mjs` (same flags, `--report` optional; spins up its own mock provider HTTP server) and `ai_probe_desktop_smoke.mjs` (requires `--exe`, `--workspace`, `--report`; optional `--shots <dir>`).
- `python scripts/release_gate.py --exe target/release-quality/release/frameflow.exe [--full]` — multi-step quality gate into a fresh `.research/gate-*` dir (~10 min). It expects `frameflow-testkit.exe` beside `--exe`. Per `docs/QUALITY_STANDARD.md`: **never make a gate pass by weakening product assertions or silencing QA checks.**

## Architecture

### Crate boundaries and call flow

```
frameflow-core        models, AppConfig, SQLite (store.rs), validation, layout, secrets, FrameError
   ├─ frameflow-media     MediaEngine: tiny-skia/fontdue frame painting -> ffmpeg raw pipe, covers, SRT
   ├─ frameflow-adapters  external I/O: ai, tts/volc_tts/jianying_tts, douyin CLI, external_publisher,
   │                      interest_card CLI, tikhub, jianying MCP client, process spawning
   └─ frameflow-app       StudioService: THE ONLY business entry point + domain rules
          ├─ frameflow-bridge    transport-free dispatch(method, "/api/...", body, range)
          │      └─ frameflow-desktop   Tauri window, api_call IPC, ff:// protocol, updates; same exe runs MCP
          └─ frameflow-mcp       stdio JSON-RPC 2.0 server (frameflow_* tools)
```

- **`StudioService` (`crates/frameflow-app/src/studio.rs` + `src/studio/*`) owns all domain rules** — validation, review gates, asset scope, hash invalidation, idempotency. Desktop IPC, `ff://`, and MCP all go through it. Never duplicate or bypass gates in bridge, MCP, or JS.
- **`frameflow-bridge::dispatch`** matches `(method, segs.as_slice())` (percent-decoded path segments) and returns `BridgeOutput::Json(Value)` or `BridgeOutput::File(FilePayload)`. `FilePayload` carries status/Range headers (200/206/416) needed for `<video>` seeking. `FrameError` maps to stable `err.code()` strings and to `{code, message}` in JS (HTTP-like status mapping for `ff://` is in `protocol_error` in `desktop/src/main.rs`).
- **Desktop IPC (`crates/frameflow-desktop/src/main.rs`):**
  - `api_call(method, path, body)` → `bridge::dispatch` (JSON only; binary payloads are rejected with `VALIDATION_ERROR` — use `mediaUrl()` instead).
  - `ff://` protocol (Windows origin `http://ff.localhost`, served from `main.rs` via `dispatch` GET with the request's `Range` header) serves project files (`/api/projects/{id}/files/{kind}`), asset thumbnails (`/api/assets/{id}/thumbnail`), and TTS previews. `kind` is whitelisted (`video`, `cover`, `subtitles`, `package-metadata`); arbitrary disk paths are never exposed.
  - Other Tauri commands: `workspace_info`, `choose_workspace`, `save_project_file` (system save dialog + Rust write), `open_project_file` (OS default app), `open_external` (http/https only, system browser), updater commands in `desktop/src/updates.rs`.
  - `StudioService` is opened lazily off the UI thread via `tokio::sync::OnceCell` (`ensure_service`) so the window paints immediately.
  - Security posture: Tauri capabilities are only `core:default`; `withGlobalTauri: true`; `csp: null`; plugins (`dialog`, `opener`, `updater`) are called from Rust, not JS. External child processes in `frameflow-adapters` are spawned **directly with argv, never via shell strings** (`process.rs`), with timeouts.
- **Dual-mode `frameflow.exe`:** `main()` scans `std::env::args()` for `mcp serve` **before Tauri initializes** and runs `frameflow_mcp::serve_mcp` on `--workspace <dir>` (or `--workspace=...`, else `FRAMEFLOW_WORKSPACE`, else app-data default). Release builds set `windows_subsystem = "windows"`.
- **MCP (`crates/frameflow-mcp/src/lib.rs`):** newline-delimited JSON-RPC 2.0 over stdio. To add a tool, update **both** `tool_definitions()` (JSON schema) and the tool-name `match` in the call handler (currently 33 each). Hard MCP boundaries:
  - **No** human review approve/reject, **no** QR-login confirm/link, **no** settings writes, **no** TikHub cache clear. Those are desktop-only.
  - `execute_publication` via MCP requires `policy.allow_remote_publish = true` (default `false`) even with `confirmed=true`. Desktop per-account confirmation dialogs are exempt from `allow_remote_publish` (the dialog IS the human confirmation).
  - Jianying MCP tools exposed over 小芽 MCP are read-only (`frameflow_jianying_list_tools` / `frameflow_jianying_read_tool`).

### Workspace, config & concurrency

- Workspace directory contains: `config.toml`, `data/frameflow.db` (SQLite), `data/config.backup.toml` (auto backup before settings changes), `data/tmp/` (temp files + per-project write locks `project-<id>.lock`), `projects/<id>/` (`audio/`, `renders/`, `cover.png`, `subtitles.srt`, `package/`), `assets/` (SHA-256 content-addressed blobs), `generated/`, `tools/` (workspace-local ffmpeg and interest-card CLI), `trash/`, `interest-cards/<id>/` + `data/interest-cards.json`.
- Desktop and MCP processes **can open the same workspace simultaneously**: SQLite uses WAL + 5s `busy_timeout` + foreign keys, and `StudioService` takes per-project file locks for writes.
- `StudioService` keeps its `AppConfig` snapshot in memory. Desktop settings saves apply immediately to the desktop process; **running MCP processes do not hot-reload config** (restart MCP after changing `config.toml` or desktop settings). Hand-editing `config.toml` also requires restarting the desktop app.
- Workspace resolution (desktop): `FRAMEFLOW_WORKSPACE` → `<app_config_dir>/workspace.txt` (written by `choose_workspace`, which then calls `app.restart()`) → legacy `com.frameflow.desktop` fallback → `%APPDATA%\top.pengtao666.xiaoya\workspace` (package identifier `top.pengtao666.xiaoya` is not a domain you control — don't rename casually). `choose_workspace` refuses while `FRAMEFLOW_WORKSPACE` is set.
- **Secrets (`frameflow-core/src/secrets.rs`):** `config.toml` and API payloads only ever store `api_key_env` (a variable **name**, validated strictly, rejecting `sk-...` values and URLs with `?key=`/userinfo credentials). Resolution order: process env var → Windows Credential Manager entry `top.pengtao666.xiaoya/<NAME>`. `PUT /api/secrets/{NAME}` / `DELETE /api/secrets/{NAME}` write/remove vault entries and only return `{name, present}` — values are never returned. Secret values must never appear in logs, DB, audit entries, probe responses, or generated JS.
  - External CLI `command`/`args` patches are only applied in `settings.rs` when the corresponding provider is `cli` (`apply_cli_patch`).

### Model channels, protocols & non-billing guarantees

- **Channels (`[[channels.items]]` in `AppConfig.channels`, managed in `studio/channels.rs`):** an ordered priority list. One channel (`base_url`, `api_key_env`) can declare any of `llm`, `image`, `video`, `speech`, each with its own `enabled`, model and optional `base_url`/`api_key_env` overrides.
  - Config compatibility (`config.rs` `AppConfig::load`): `[channels]` table **absent** in TOML → `migrate_legacy_channels()` builds an in-memory `id = "default"` channel from legacy `[ai]`/`[tts]`/`[capabilities.*]`. `[channels]` table **present** → `refresh_legacy_mirror()` copies each capability from the first declaring channel back into `ai`/`tts`/`capabilities` (and syncs back on settings edits) so legacy readers keep working. An explicitly emptied channel list is never resurrected; default-empty `channels` is skipped on serialization.
  - Channel chains are only used when the mode switch selects them: LLM channels when `ai.provider == "openai"`; speech channels when `tts.provider` is `openai` or `volc`. `builtin`, `cli`, `system`, `jianying`, `silence` bypass channels.
- **Automatic fallback (`channels.fallback`, default `true`) — avoid double billing:**
  - Fallback to the next channel only on **clear pre-result refusals**: quota/balance/credit exhaustion, rate limit (429), auth (401/402/403), missing key, context overflow (LLM), or unreachable host. Implementations: `ScriptService::from_candidates` (`adapters/src/ai.rs`), `tts_fallback_eligible` (`adapters/src/tts.rs`), `generate_*_with_fallback` (`app/src/studio/capabilities.rs`).
  - **Never fall back on timeout or ambiguous connection failure**, and **never fall back or re-submit a video job once `remote_id` exists** (provider accepted the task and may be billing). Results record `channel_id`, `channel_name`, `fallback_used`.
- **Media protocols (`studio/capabilities/providers.rs`, `job_providers.rs`):** `openai_images`/`openai_videos`, `minimax_image`/`minimax_video`, `volc_image`/`volc_video` (火山方舟), `qwen_image`/`qwen_video` (阿里云百炼万相, async `X-DashScope-Async`). TTS speech protocols cover OpenAI-compatible and Volc speech (see `SpeechProtocol` in `config.rs`). Downloading result media from a returned URL must **not** send the provider's `Authorization` header. Generated files are magic-byte/size verified, written to `generated/`, then ingested into `assets/blobs/` with `AI生成` / `能力接入` / `模型：<model>` tags and AI license text. Native (non-OpenAI) "test connection" only validates local config + key presence (no free `/models` endpoint).
- **Per-scene generation jobs (`media_generation_jobs` table, `capabilities/jobs.rs`):**
  - `confirm_cost: true` required to start; duplicate active job for the same `(project, scene, kind)` returns `409 Conflict`.
  - States: `prepared → submitting → submitted (remote_id) → running → downloading → succeeded` (plus `failed`, `timeout`, `outcome_unknown`). `submitting` is persisted **before** the POST; `remote_id` saved immediately on receipt.
  - On startup `tick_generation_jobs()` resumes: `prepared` → `failed`; `submitting` without `remote_id` → `outcome_unknown` (never auto-resubmit); anything with `remote_id` only polls/downloads (`resume` endpoint is also poll-only).
  - Prompts are built by the **pure, deterministic** `capabilities/scene_prompt.rs` (no LLM call; per-protocol size/duration tables; user edits only `scene_description`). Precedence: `scene_description` → `scene.image_prompt` → derived from headline/narration/visual_points. `Scene.source_refs` (1-based into `Script.sources`) are author claims, not fact-checking.
  - **Render behavior differs by asset origin:** AI-tagged **video** (`AI生成`) shorter than the scene loops (`-stream_loop -1`) and records informational QA item `ai_clip_loop`; human video keeps trim-from-start + hold-last-frame.
  - AI strategy mode (`capabilities/strategy.rs`) runs a native `tool_calls` loop (`generate_image`, `generate_video`) with a hard tool-call budget. Script-model probe (`POST /api/settings/ai/test`) sends at most 2 tiny requests against **unsaved draft** settings and never persists or echoes secrets.

### Lifecycle, review gates & rework invalidation

- **Four stages:** create (`create_project` — no AI, no render; target Douyin accounts optional for local-only export, but publication requires ≥1 account) → produce (`produce_project`: script with knowledge `[n]` context → TTS timed to real audio length → render 1080×1920/cover/SRT/BGM → hard QA → package → AI pre-review) → review (AI pre-review + human verdict) → publish (`preview_publication` freezes per-account snapshots without uploading; `execute_publication` uploads).
- **Hard review gates:**
  - Human approve/reject is writable **only from the desktop window**.
  - Package, AI pre-review, human verdict, and publication snapshots bind to the current content hash (`subject_hash`); changing script, bound assets, or account ownership invalidates them. `confirmed=true` never substitutes for human approval.
  - High-risk AI review items cannot be human-approved. AI review is **text-only** (it never sees rendered frames); provider failure means "AI 预审未完成", never a fabricated pass.
  - Publication `outcome_unknown` is **never auto-retried**. Status `submitted` ≠ publicly visible on Douyin. Note: `douyin-open-cli` v1.0.12 has **no upload command** (read-only `auth`/`self`/`video list` etc.), so real publishing uses configured `[publishers.external]` bridges (`{payload_file}` placeholders, per-account).
  - `douyin-open-cli` holds **one** logged-in account at a time; switching login never deletes local accounts/projects/reviews.
- **Rework granularity & caches (`studio.rs`):**
  - `voice_script_hash(script)` hashes only ordered `(scene.id, narration.trim())`; voice cache fingerprint combines that with TTS config + fps (+ viseme marker for System TTS).
  - `edit_storyboard` preserves cached `timeline` and `voice.wav` when only title/cover/description/tags/visual fields/BGM change (`refresh_timeline_presentation` refreshes cached timeline presentation fields), invalidating only render fingerprint, QA, reviews, and rendered artifacts. Narration changes trigger full `reset_downstream` (re-TTS, re-render, re-review). Changing a line still re-synthesizes the whole script (no per-scene TTS cache).
  - Render cache identity includes `RENDERER_FINGERPRINT_VERSION` — bump it when changing rendering output semantics in `frameflow-media`.
- **Asset scope & licensing (`frameflow-core/src/models.rs`, `studio.rs`):** assets and knowledge entries have `AssetScope` (`全部项目` / specific projects / specific accounts). Projects may only bind `all` + own project + owning-account assets; scope is re-checked on render and account-ownership change, and narrowing scope is rejected if it breaks existing referencing projects. Binding an asset without a `license` is rejected.

### Content strategies & knowledge

- **Unified 5-stage pipeline (`core/src/content.rs`, `app/src/pipeline.rs`):** `ContentKind` (`video`, `interest_card`) shares fixed stages `research → topic → production → review → publish`. Each kind implements `ProjectStrategy` (`list` / `workflow` / `action`), registered via `strategy_for(kind)` whose `match` is **exhaustive** — adding a `ContentKind` variant fails compilation until a strategy exists. Do not put `if kind == ...` branches in bridge, MCP, or pipeline plumbing; derive stage states from underlying data (for interest cards, compare local revision hash against recorded `verify`/`precheck`/`submit` success hashes). `content_action` is for the in-process desktop bridge only; human review and real publish still use the original gated endpoints. Interest cards use the external official CLI (`@open-dy/interest-card-cli`, installed per-workspace on demand); `create` and `submit` require explicit `confirmed` (+ matching `confirmed_revision` for `submit`).
- **Knowledge (`app/src/knowledge.rs`):** offline hybrid retrieval — BM25 (Chinese bigrams + English words) + exact phrase + 1-hop links. No vector DB / embeddings / OCR. Script generation only injects knowledge entries in scope for the project, with `[n]` numbered citations.

## Frontend conventions (`crates/frameflow-desktop/ui/`)

- `index.html` loads **only** `app.bundle.js` and `app.bundle.css` (`tauri.conf.json` `frontendDist` = `"ui"`).
- **`app.bundle.js` and `app.bundle.css` are generated AND git-tracked.** Never hand-edit them. Edit source modules and run `python scripts/build_ui.py` (or `cargo build`, which runs `build.rs`), and commit the updated bundles together with source changes.
- `build.rs` and `scripts/build_ui.py` each contain their own hardcoded `modules` / `CSS_MODULES` arrays — **update both when adding a module**, plus `ui/app.js`'s `/* WORKBENCH_MODULES */` marker does the JS insertion.
- All JS module files (`settings.js`, `capabilities.js`, `channels_ui.js`, etc.) are concatenated **inside one IIFE** in `app.js` (`(() => { "use strict"; ... /* WORKBENCH_MODULES */ ... })()`). There are no imports/exports: top-level `const`/`function` names share one scope — avoid collisions (existing modules prefix helpers like `settings...`).
- Hash routing (`#/overview`, `#/interest-cards/<id>`, etc., parsed in `app.js` around `location.hash`). UI renders HTML template strings and dispatches via `data-action` / `data-id` delegated listeners; escape interpolated text with existing `esc(...)`.
- Network/data calls go through `api(path, options)` in `app.js` → `window.__TAURI__.core.invoke("api_call", { method, path, body })`. Media/image/video `src` URLs must use `mediaUrl("/api/...")` (maps to `http://ff.localhost/api/...` on Windows), not `fetch` or raw `ff://` strings. Use `save_project_file` / `open_project_file` / `open_external` for downloads, opening artifacts, and external links — global click capture in `app.js` also rewrites `<a download>` and `target="_blank"`.

## Git & repo layout gotchas

- **`.gitignore` uses whitelists for `docs/` and `scripts/`.** Only 8 docs (`UPDATES.md`, `CAPABILITY_HUB.md`, `CONFIGURATION.md`, `architecture.md`, `SCRIPT_FORMAT.md`, `THIRD_PARTY.md`, `INTEREST_CARDS.md`, `DESKTOP_MCP_MIGRATION.md`) and 3 scripts (`build_ui.py`, `third_party_notices.py`, `make_update_manifest.py`) are tracked. Other files you see on disk — `OPERATIONS.md`, `QUALITY_STANDARD.md`, `SCENE_GENERATION.md`, `VERIFICATION.md`, `mcp_smoke.py`, `release_gate.py`, `desktop_smoke.mjs`, etc. — **are local-only and ignored by git**. Don't assume edits to them land in commits, and don't put essential public build instructions solely in ignored files.
- Also gitignored (local machine state — don't commit): `/config.toml` (root workspace config), `/data/`, `/assets/`, `/projects/`, `/demo-workspace/`, `/.cargo/`, `/.research/`, `/.secrets/`, `/dist/`, `*.db`, `*.key`, `*.sig`, `.env*`. Note: several non-public docs predate current code — verify claims against source (e.g., tool counts, CLI settings restrictions, default workspace id).
- Default desktop workspace lives in `%APPDATA%\top.pengtao666.xiaoya\workspace` — never point automated tests or smoke scripts at a user's real workspace; pass a fresh temp/`FRAMEFLOW_WORKSPACE` dir.
