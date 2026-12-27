"""Generate a third-party license inventory for the Windows desktop build.

Reads Cargo metadata offline for the x86_64-pc-windows-msvc target, copies the
LICENSE/COPYING/NOTICE files shipped inside each cached crate, and writes a
human-readable notices file plus machine-readable inventory. This is an
inventory of declared licenses and supplied texts, not legal advice. A few
crates declare an SPDX license but ship no license-like file in their package;
they are listed explicitly as needing follow-up before public distribution.
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LICENSE_HINTS = ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")


def release_version() -> str:
    """Read the workspace version so generated notices follow release bumps."""
    text = (ROOT / "Cargo.toml").read_text(encoding="utf8")
    match = re.search(r'(?ms)^\[workspace\.package\][^\[]*?^version\s*=\s*"([^"]+)"', text)
    return match.group(1) if match else "dev"


def main() -> int:
    version = release_version()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", default=str(ROOT / f"dist/third-party-{version}"))
    parser.add_argument("--platform", default="x86_64-pc-windows-msvc")
    args = parser.parse_args()
    out = Path(args.out).resolve()
    if out in (ROOT, ROOT / "dist") or ROOT not in out.parents:
        print(f"refusing to write license inventory outside dist/: {out}", file=sys.stderr)
        return 2
    env = dict(os.environ)
    cargo_bin = Path(os.environ.get("USERPROFILE", str(Path.home()))) / ".cargo" / "bin"
    if cargo_bin.is_dir():
        path_key = next((key for key in env if key.upper() == "PATH"), "PATH")
        env[path_key] = str(cargo_bin) + os.pathsep + env.get(path_key, "")
    cargo = str(cargo_bin / "cargo.exe") if (cargo_bin / "cargo.exe").is_file() else "cargo"
    cmd = [cargo, "metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", args.platform]
    done = subprocess.run(cmd, cwd=str(ROOT), env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120)
    if done.returncode != 0:
        print(done.stderr.decode("utf8", "replace")[-2000:], file=sys.stderr)
        return done.returncode or 1
    metadata = json.loads(done.stdout.decode("utf8"))
    workspace = set(metadata["workspace_members"])
    packages = sorted((p for p in metadata["packages"] if p["id"] not in workspace), key=lambda p: (p["name"].lower(), p["version"]))
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    lic_dir = out / "licenses"
    lic_dir.mkdir()
    rows = []
    license_counts: collections.Counter[str] = collections.Counter()
    missing_files = []
    total_bytes = 0
    crate_files_count = 0
    supplemental_count = 0
    override_dir = ROOT / "licenses-overrides"
    for pkg in packages:
        crate_dir = Path(pkg["manifest_path"]).parent
        files = []
        copied = []
        if crate_dir.is_dir():
            for source_file in sorted(crate_dir.iterdir()):
                if source_file.is_file() and any(hint in source_file.name.upper() for hint in LICENSE_HINTS):
                    safe = re.sub(r"[^A-Za-z0-9._+-]", "_", f"{pkg['name']}-{pkg['version']}__{source_file.name}")
                    target = lic_dir / safe
                    shutil.copyfile(source_file, target)
                    digest = hashlib.sha256(target.read_bytes()).hexdigest()
                    files.append({"name": source_file.name, "bundled_as": f"licenses/{safe}", "bytes": target.stat().st_size, "sha256": digest, "origin": "crate-package"})
                    total_bytes += target.stat().st_size
                    copied.append(target.name)
                    crate_files_count += 1
        if override_dir.is_dir():
            for source_file in sorted(override_dir.glob(f"{pkg['name']}-{pkg['version']}__*")):
                if not source_file.is_file():
                    continue
                target = lic_dir / source_file.name
                shutil.copyfile(source_file, target)
                digest = hashlib.sha256(target.read_bytes()).hexdigest()
                files.append({
                    "name": source_file.name, "bundled_as": f"licenses/{source_file.name}",
                    "bytes": target.stat().st_size, "sha256": digest,
                    "origin": "upstream-supplement", "provenance": "licenses-overrides/manifest.json",
                })
                total_bytes += target.stat().st_size
                copied.append(target.name)
                supplemental_count += 1
        if not copied:
            missing_files.append({"name": pkg["name"], "version": pkg["version"], "license": pkg.get("license"), "repository": pkg.get("repository")})
        license_text = pkg.get("license") or "UNDECLARED"
        license_counts[license_text] += 1
        rows.append({
            "name": pkg["name"], "version": pkg["version"], "license": license_text,
            "repository": pkg.get("repository"), "authors": pkg.get("authors", []),
            "license_files": files,
        })
    generated = datetime.now(timezone.utc).isoformat()
    lock_sha = hashlib.sha256((ROOT / "Cargo.lock").read_bytes()).hexdigest()
    lines = [
        f"小芽 · 视频创作 {version} — THIRD-PARTY SOFTWARE NOTICES",
        "=" * 72,
        f"生成时间（UTC）：{generated}",
        f"平台范围：{args.platform}（Windows 桌面构建）",
        f"来源：Cargo.lock（SHA-256 {lock_sha}）与 cargo metadata 的已声明许可字段",
        f"第三方 Rust crate 数量：{len(rows)}（不含 8 个 workspace 内小芽自有 crate，它们声明为 MIT）",
        "",
        "重要说明",
        "- 本文件是依赖清单与许可证文本索引，不是法律意见，也不替代许可证全文/律师复核。",
        "- 下表列出的许可证是各 crate 在自身 Cargo.toml 中声明的 SPDX 表达；双许可 crate 的具体选择以各项目许可证为准。",
        f"- 从本地 crate 包内复制 LICENSE/LICENCE/COPYING/COPYRIGHT/NOTICE 文件 {crate_files_count} 份；另从可追溯的上游来源补充 {supplemental_count} 份（inventory.json 的 origin 字段区分；来源与哈希见仓库 licenses-overrides/manifest.json）；合计 {sum(len(r['license_files']) for r in rows)} 份、{total_bytes} 字节到 ./licenses/，文件名以 crate 名与版本开头。",
        f"- 补充上游文本后仍有 {len(missing_files)} 个 crate 没有可用许可文本（列在第二节）；补充文本不冒充 crate 包内自带文件，也不是法律意见。",
        "- 小芽自有项目采用根目录 MIT LICENSE（Copyright (c) 2026 sqdpt666），并随安装器分发；它不属于第三方清单。",
        "",
        "一、许可证声明分布",
    ]
    for license_text, count in license_counts.most_common():
        lines.append(f"  {count:3d}  {license_text}")
    lines += ["", f"二、补充来源后仍缺许可文本的 crate（{len(missing_files)} 个）"]
    lines += [f"  {item['name']} {item['version']} — {item['license']} — {item['repository'] or '（无仓库字段）'}" for item in missing_files] or ["  （无）"]
    lines += ["", "三、第三方 Rust crate 清单（按名称排序）", ""]
    for row in rows:
        lines.append(f"{row['name']} {row['version']} | {row['license']} | {row['repository'] or '（无仓库字段）'}")
    lines += [
        "",
        "四、不随安装包分发的系统/运行时组件（这里只列事实，不把它们误算作 Rust crate）",
        "- Microsoft Edge WebView2 Runtime：Windows 系统/用户已安装的浏览器运行时；本安装包不捆绑其二进制。",
        "- ffmpeg / ffprobe：制作成片所需，从用户 PATH 或配置路径发现；便携包与安装器均不包含其二进制。",
        "- Windows PowerShell（System.Speech）：Windows 系统语音 TTS 使用；本安装包不捆绑 PowerShell。",
        "",
        "五、演示工作区中引用的外部素材（不属于应用二进制；仅作为可复现证据）",
        "- NASA Image Library ISS007-E-14296 公版照片：https://images.nasa.gov/details/iss007e14296 （不暗示 NASA 背书）。",
        "- NASA ScienceCasts: Observing Lightning from the International Space Station 的 2.6 秒无声摘录（片内保留 ESA/NASA 署名）：https://images.nasa.gov/details/311_ScienceCasts-observing-lightning-ISS",
        "- Britannica、科普中国网页仅作为文字来源链接，不随包分发其内容。",
        "",
        "六、清单文件",
        "- THIRD_PARTY_NOTICES.txt：本文件。",
        "- licenses/：各 crate 随包许可证/版权/声明文本副本，以及带来源记录的上游补充文本。",
        "- inventory.json：机器可读清单、每条许可证文件哈希、origin 字段、缺失项与生成参数。",
        "- licenses-overrides/manifest.json（仓库内）：上游补充文本的来源 URL/说明与哈希；补充文本本身已复制进 ./licenses/。",
        "",
    ]
    (out / "THIRD_PARTY_NOTICES.txt").write_text("\n".join(lines), encoding="utf8")
    inventory = {
        "schema": 1, "generated_at_utc": generated, "platform": args.platform, "lock_sha256": lock_sha,
        "generator": "scripts/third_party_notices.py", "generator_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        "package_count": len(rows), "license_text_file_count": sum(len(r["license_files"]) for r in rows),
        "crate_license_file_count": crate_files_count, "supplemental_license_file_count": supplemental_count,
        "license_overrides_manifest_sha256": hashlib.sha256((ROOT / "licenses-overrides" / "manifest.json").read_bytes()).hexdigest() if (ROOT / "licenses-overrides" / "manifest.json").is_file() else None,
        "license_text_bytes": total_bytes, "licenses_missing_text": missing_files,
        "license_distribution": dict(license_counts.most_common()),
        "external_components": ["Microsoft Edge WebView2 Runtime", "ffmpeg/ffprobe (not bundled)", "Windows PowerShell System.Speech (not bundled)"],
        "packages": rows,
    }
    (out / "inventory.json").write_text(json.dumps(inventory, ensure_ascii=False, indent=2), encoding="utf8")
    readme = (
        "# 小芽第三方依赖清单（Windows 桌面构建）\n\n"
        f"生成时间（UTC）：{generated}\n\n"
        f"- `THIRD_PARTY_NOTICES.txt`：人类可读清单，含 {len(rows)} 个第三方 Rust crate、许可证声明及仓库。\n"
        f"- `inventory.json`：机器可读版本，附每个已复制许可证文件的 SHA-256。\n"
        f"- `licenses/`：{sum(len(r['license_files']) for r in rows)} 份许可证/声明文件（{total_bytes} 字节）：crate 包内自带 {crate_files_count} 份、带 origin 标记的上游补充 {supplemental_count} 份。\n\n"
        "这不是法律意见；补充后仍有 " + str(len(missing_files)) + " 个 crate 缺许可文本（见清单第二节）；请法务/维护者复核并保留补充来源记录。\n"
    )
    (out / "README.md").write_text(readme, encoding="utf8")
    print(f"third-party crates: {len(rows)}; license files: {sum(len(r['license_files']) for r in rows)}; missing text: {len(missing_files)}; bytes copied: {total_bytes}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
