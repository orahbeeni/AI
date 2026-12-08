//! Builds the window's web UI (../ui, Svelte) before Tauri embeds it, so `cargo build` alone makes
//! a complete binary. Needs Node.js and npm. Set WIFISHARE_SKIP_UI=1 to use ../ui/dist as it is.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

fn newest(path: &Path) -> Option<SystemTime> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_dir() {
        return meta.modified().ok();
    }
    std::fs::read_dir(path).ok()?.flatten().filter_map(|e| newest(&e.path())).max()
}

fn npm(ui: &Path, args: &[&str]) {
    let program = if cfg!(windows) { "npm.cmd" } else { "npm" };
    let status = Command::new(program).args(args).current_dir(ui).status().unwrap_or_else(|e| {
        panic!("could not run npm ({e}). Install Node.js 20 or newer to build wifishare's window.")
    });
    assert!(status.success(), "`npm {}` failed in {}", args.join(" "), ui.display());
}

fn build_ui() {
    let ui = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../ui");
    let sources = ["src", "public", "index.html", "package.json", "package-lock.json", "vite.config.ts"];
    for s in sources {
        println!("cargo:rerun-if-changed={}", ui.join(s).display());
    }
    println!("cargo:rerun-if-env-changed=WIFISHARE_SKIP_UI");
    let built = ui.join("dist/index.html");
    if std::env::var_os("WIFISHARE_SKIP_UI").is_some() && built.exists() {
        return;
    }
    if !ui.join("node_modules").exists() {
        npm(&ui, &["ci", "--no-audit", "--no-fund"]);
    }
    let changed = sources.iter().filter_map(|s| newest(&ui.join(s))).max();
    let stale = match (newest(&built), changed) {
        (Some(b), Some(c)) => c > b,
        _ => true,
    };
    if stale {
        npm(&ui, &["run", "build"]);
    }
}

fn main() {
    build_ui();
    tauri_build::build()
}
