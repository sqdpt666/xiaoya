#!/usr/bin/env python3
"""Generate the Tauri v2 updater latest.json for a GitHub Release.

The signature is the Tauri/minisign ``.sig`` produced by a signed build. The
private key never enters this script or the repository; only the public
signature travels in the manifest.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path
import sys


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True, help="release version, without leading v")
    parser.add_argument("--tag", default="", help="GitHub release tag (default: v<version>)")
    parser.add_argument("--repo", default="sqdpt666/xiaoya", help="public GitHub owner/repo")
    parser.add_argument("--asset-name", default="", help="release asset filename (default: xiaoya_<version>_x64-setup.exe)")
    parser.add_argument("--installer", required=True, help="path to the signed-updater NSIS installer bytes")
    parser.add_argument("--signature", default="", help="path to the Tauri .sig file (default: <installer>.sig)")
    parser.add_argument("--notes", default="", help="inline release notes")
    parser.add_argument("--notes-file", default="", help="read release notes from a UTF-8 file")
    parser.add_argument("--pub-date", default="", help="RFC3339 UTC date (default: now)")
    parser.add_argument("--out", required=True, help="output latest.json path")
    parser.add_argument("--sha256-out", default="", help="optional output SHA256SUMS file")
    args = parser.parse_args()

    version = args.version.strip().lstrip("v")
    tapata = Path("crates/frameflow-desktop/tauri.conf.json")
    if tapata.is_file():
        expected = json.loads(tapata.read_text(encoding="utf-8")).get("version")
        if str(expected) != version:
            print(f"version mismatch: --version {version} != tauri.conf.json {expected}", file=sys.stderr)
            return 2
    tag = args.tag.strip() or f"v{version}"
    repo = args.repo.strip().strip("/")
    if repo.count("/") != 1:
        print("--repo must be owner/repo", file=sys.stderr)
        return 2
    installer = Path(args.installer).resolve()
    if not installer.is_file() or installer.stat().st_size == 0:
        print(f"installer not found or empty: {installer}", file=sys.stderr)
        return 2
    signature_path = Path(args.signature).resolve() if args.signature else installer.with_name(installer.name + ".sig")
    if not signature_path.is_file():
        print(f"signature not found: {signature_path}. Build with TAURI_SIGNING_PRIVATE_KEY set.", file=sys.stderr)
        return 2
    signature = signature_path.read_text(encoding="utf-8").strip()
    if not signature:
        print("signature file is empty", file=sys.stderr)
        return 2
    asset_name = args.asset_name.strip() or f"xiaoya_{version}_x64-setup.exe"
    notes = args.notes
    if args.notes_file:
        notes = Path(args.notes_file).read_text(encoding="utf-8").strip()
    if not notes:
        notes = f"小芽 v{version} Windows x64 更新。"
    pub_date = args.pub_date.strip() or datetime.now(timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")
    download_url = f"https://github.com/{repo}/releases/download/{tag}/{asset_name}"
    manifest = {
        "version": version,
        "notes": notes,
        "pub_date": pub_date,
        "platforms": {
            "windows-x86_64": {
                "signature": signature,
                "url": download_url,
            }
        },
    }
    out = Path(args.out).resolve()
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    sha = hashlib.sha256(installer.read_bytes()).hexdigest()
    if args.sha256_out:
        sums = Path(args.sha256_out).resolve()
        sums.parent.mkdir(parents=True, exist_ok=True)
        sums.write_text(f"{sha}  {asset_name}\n{hashlib.sha256(out.read_bytes()).hexdigest()}  latest.json\n", encoding="utf-8")
    print(f"latest.json -> {out}")
    print(f"version={version} target=windows-x86_64 asset={asset_name} installer_bytes={installer.stat().st_size} installer_sha256={sha}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
