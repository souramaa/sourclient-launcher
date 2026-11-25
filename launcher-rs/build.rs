//! Stages the web UI into `webui-dist/`: `webui/*` at the root, plus `fonts/`, `brand/` and
//! `backgrounds/` beside it, because the page references those by relative URL (`../fonts/...`).
//! Tauri embeds whatever is in `webui-dist/` at compile time, so this runs before `tauri_build::build()`.

use std::fs;
use std::path::{Path, PathBuf};

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create staging dir");
    for entry in fs::read_dir(from).unwrap_or_else(|e| panic!("read {}: {e}", from.display())) {
        let entry = entry.expect("dir entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy asset");
        }
    }
}

fn main() {
    // The launcher's version line is tauri.conf.json's version, which is also the exe's Windows FileVersion,
    // so the two can never disagree (Windows Installer will NOT replace a file with a higher version, so an exe
    // stamped below the installed one would be silently kept OLD on upgrade).
    let conf_path = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("tauri.conf.json");
    let conf = fs::read_to_string(&conf_path).unwrap_or_default();
    let version = conf.split("\"version\"").nth(1).and_then(|v| v.split('"').nth(1)).unwrap_or("0.0.0").to_string();
    println!("cargo:rustc-env=SOUR_LAUNCHER_VERSION={version}");
    println!("cargo:rerun-if-changed={}", conf_path.display());
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let resources = manifest.join("..").join("src").join("main").join("resources");
    let dist = manifest.join("webui-dist");
    if dist.exists() {
        fs::remove_dir_all(&dist).expect("clear webui-dist");
    }
    copy_tree(&resources.join("webui"), &dist);
    for extra in ["fonts", "brand", "backgrounds"] {
        copy_tree(&resources.join(extra), &dist.join(extra));
    }
    println!("cargo:rerun-if-changed=../src/main/resources/webui");
    println!("cargo:rerun-if-changed=../src/main/resources/fonts");
    println!("cargo:rerun-if-changed=../src/main/resources/brand");
    println!("cargo:rerun-if-changed=../src/main/resources/backgrounds");
    tauri_build::build();
}
