//! Build the single-file UI bundle from the existing no-framework sources.
//!
//! The old Axum workbench concatenated the module scripts and CSS files at
//! request time. A Tauri `frontendDist` is a static directory, so do the same
//! concatenation once, before `tauri_build` reads the directory.

use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ui = manifest.join("ui");

    let modules = [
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
    ];
    let app = fs::read_to_string(ui.join("app.js")).expect("read ui/app.js");
    let mut body = app.clone();
    let mut module_text = String::new();
    for name in modules {
        module_text.push_str(
            &fs::read_to_string(ui.join(name)).unwrap_or_else(|e| panic!("read ui/{name}: {e}")),
        );
        module_text.push('\n');
    }
    if !body.contains("/* WORKBENCH_MODULES */") {
        panic!("ui/app.js is missing the /* WORKBENCH_MODULES */ placeholder");
    }
    body = body.replace("/* WORKBENCH_MODULES */", &module_text);
    fs::write(ui.join("app.bundle.js"), body).expect("write ui/app.bundle.js");

    let css_files = [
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
    ];
    let mut css = String::new();
    for name in css_files {
        css.push_str(
            &fs::read_to_string(ui.join(name)).unwrap_or_else(|e| panic!("read ui/{name}: {e}")),
        );
        css.push('\n');
    }
    fs::write(ui.join("app.bundle.css"), css).expect("write ui/app.bundle.css");

    println!("cargo:rerun-if-changed=ui/app.js");
    for name in modules {
        println!("cargo:rerun-if-changed=ui/{name}");
    }
    for name in css_files {
        println!("cargo:rerun-if-changed=ui/{}", name);
    }
    println!("cargo:rerun-if-changed=ui/index.html");
    println!("cargo:rerun-if-changed=tauri.conf.json");

    tauri_build::build();
}
