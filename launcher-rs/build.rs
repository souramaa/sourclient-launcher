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
    release_notes(&manifest.join("..").join("release-notes"), &dist.join("v2").join("release-notes.js"));
    build_mark(&resources.join("brand"));
    tauri_build::build();
}

/// The launcher's Changelog page and What's new popup read every `release-notes/<version>.json`,
/// newest first, from `v2/release-notes.js`: `window.SOUR_RELEASE_NOTES = [{version, notes: <the file>}, ...]`.
/// Each file is a JSON object, which is already valid JavaScript, so it goes in as it is.
fn release_notes(dir: &Path, out: &Path) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let key = |v: &str| v.split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    let mut all: Vec<(Vec<u32>, String, String)> = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(ver) = name.strip_suffix(".json") else { continue };
            if !ver.chars().all(|c| c.is_ascii_digit() || c == '.') {
                continue;
            }
            let text = fs::read_to_string(e.path()).unwrap_or_default();
            let text = text.trim_start_matches('\u{feff}').trim();
            if !text.starts_with('{') || !text.ends_with('}') {
                println!("cargo:warning=release-notes/{name} is not a JSON object; left out of the launcher's changelog");
                continue;
            }
            all.push((key(ver), ver.to_string(), text.to_string()));
        }
    }
    all.sort_by(|a, b| b.0.cmp(&a.0));
    let body: Vec<String> = all.iter().map(|(_, v, t)| format!("{{\"version\":\"{v}\",\"notes\":{t}}}")).collect();
    let js = format!("window.SOUR_RELEASE_NOTES = [\n{}\n];\n", body.join(",\n"));
    fs::write(out, js).expect("write release-notes.js");
}

/// checkin.rs's compiled-in facts. SOUR_LAUNCHER_MARK (32 hex, set only by an official release build) becomes 16
/// raw bytes; a build without it (source, dev, a fork) has none and says so. The brand hash is over the brand art
/// this binary was built with, so a rebuild with someone else's logo reports a different one.
fn build_mark(brand: &Path) {
    use sha2::{Digest, Sha256};
    println!("cargo:rerun-if-env-changed=SOUR_LAUNCHER_MARK");
    let raw = std::env::var("SOUR_LAUNCHER_MARK").unwrap_or_default();
    let raw = raw.trim();
    let mark = if raw.is_empty() {
        "None".to_string()
    } else {
        if raw.len() != 32 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
            panic!("SOUR_LAUNCHER_MARK must be 32 hex characters");
        }
        let bytes: Vec<String> = (0..16).map(|i| format!("0x{}", &raw[i * 2..i * 2 + 2])).collect();
        format!("Some([{}])", bytes.join(", "))
    };
    let mut files = Vec::new();
    collect(brand, brand, &mut files);
    files.sort();
    let mut hash = Sha256::new();
    for rel in &files {
        hash.update(rel.as_bytes());
        hash.update([0u8]);
        let mut bytes = fs::read(brand.join(rel)).expect("read brand file");
        // A text file (svg, json) checks out CRLF on Windows and LF elsewhere: hash it the same on every OS.
        let binary = [".png", ".ico", ".jpg", ".jpeg", ".webp", ".gif", ".icns"].iter().any(|e| rel.to_lowercase().ends_with(e));
        if !binary {
            bytes.retain(|&b| b != b'\r');
        }
        hash.update(&bytes);
        hash.update([0u8]);
    }
    let brand_sha: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("lmark.rs");
    fs::write(out, format!("static MARK: Option<[u8; 16]> = {mark};\nconst BRAND_SHA: &str = \"{brand_sha}\";\n")).expect("write lmark.rs");
}

/// Every file under `dir`, as a `/`-separated path relative to `root` (the same on every OS).
fn collect(root: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect(root, &path, out);
        } else {
            let rel = path.strip_prefix(root).unwrap();
            out.push(rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"));
        }
    }
}
