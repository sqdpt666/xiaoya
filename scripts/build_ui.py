#!/usr/bin/env python3
"""Rebuild the desktop workbench bundle from its no-framework source modules.

The Tauri window loads only app.bundle.js and app.bundle.css. Keep edits in the
individual source files, then run this script; do not hand-edit the bundles.
"""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
UI = ROOT / "crates" / "frameflow-desktop" / "ui"

JS_MODULES = [
    "settings.js",
    "overlay.js",
    "mandates.js",
    "editor.js",
    "account_login.js",
    "data.js",
    "team.js",
    "agents.js",
    "studio_recovery.js",
    "interest_cards.js",
    "content_projects.js",
    "capabilities.js",
    "channels_ui.js",
    "update.js",
]

CSS_MODULES = [
    "app.css",
    "mandates.css",
    "settings.css",
    "overlay.css",
    "editor.css",
    "data.css",
    "login.css",
    "team.css",
    "agents.css",
    "studio_recovery.css",
    "polish.css",
    "interest_cards.css",
    "content_pipeline.css",
    "ux.css",
    "capabilities.css",
    "update.css",
]

MARKER = "/* WORKBENCH_MODULES */"


def read(name: str) -> str:
    return (UI / name).read_bytes().decode("utf-8")


def main() -> int:
    app = read("app.js")
    if app.count(MARKER) != 1:
        print(f"expected exactly one {MARKER} marker in app.js", file=sys.stderr)
        return 1
    modules = [read(name) for name in JS_MODULES]
    bundle = app.replace(MARKER, "\n".join(modules) + "\n")
    (UI / "app.bundle.js").write_bytes(bundle.encode("utf-8"))

    css = "\n".join(read(name) for name in CSS_MODULES) + "\n"
    (UI / "app.bundle.css").write_bytes(css.encode("utf-8"))

    print(f"app.bundle.js  {len(bundle.encode('utf-8'))} bytes ({len(JS_MODULES)} modules)")
    print(f"app.bundle.css {len(css.encode('utf-8'))} bytes ({len(CSS_MODULES)} stylesheets)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
