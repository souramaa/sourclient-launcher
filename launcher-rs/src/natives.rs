// Files a launch writes before the game starts.
#![allow(dead_code)]

//! The two things a launch WRITES before the game starts:
//! - `extract_natives`: the natives dir, cleared first
//! - `lwjgl_patch`: the side-button copy of LWJGL 2

use serde_json::Value;
use std::io::{Read, Write};
use std::path::Path;

/// Clear `natives_dir`, then unpack every allowed native classifier jar of the merged version into it.
/// Skips directories, `META-INF/` and the library's `extract.exclude` prefixes. A missing jar is skipped.
pub fn extract_natives(game_root: &str, libraries: &[Value], natives_dir: &Path) -> Result<usize, String> {
    clear_dir(natives_dir)?;
    let mut written = 0;
    for lib in libraries {
        if !crate::launch::library_allowed(lib) {
            continue;
        }
        let Some(path) = native_artifact_path(lib) else { continue };
        // Off Windows a "\" is part of a file name, not a separator: the jar would read as missing and be
        // skipped silently - an empty natives dir, and the game dies on `no lwjgl64`.
        let jar = Path::new(game_root).join("libraries").join(crate::launch::jpath(&path));
        if !jar.is_file() {
            continue;
        }
        let excludes: Vec<String> = lib["extract"]["exclude"]
            .as_array()
            .map(|a| a.iter().map(crate::launch::jstr).collect())
            .unwrap_or_default();
        let file = std::fs::File::open(&jar).map_err(|e| format!("{}: {e}", jar.display()))?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", jar.display()))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().to_string();
            if name.starts_with("META-INF/") || excludes.iter().any(|x| name.starts_with(x.as_str())) {
                continue;
            }
            // Refuse anything that would land outside the natives dir.
            if name.split(['/', '\\']).any(|part| part == "..") || Path::new(&name).is_absolute() {
                return Err(format!("unsafe native entry {name} in {}", jar.display()));
            }
            #[cfg(windows)]
            let target = natives_dir.join(name.replace('/', "\\"));
            #[cfg(not(windows))]
            let target = natives_dir.join(&name);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::File::create(&target).map_err(|e| format!("{}: {e}", target.display()))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            written += 1;
        }
    }
    Ok(written)
}

/// `resolveLibraryArtifact(lib, true).path()`: the os's classifier from `downloads.classifiers`, else a
/// Maven path with that classifier, else none.
fn native_artifact_path(lib: &Value) -> Option<String> {
    let os = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" };
    let key = crate::launch::jstr(&lib["natives"][os]).replace("${arch}", "64");
    if let Some(Value::Object(classifier)) = lib["downloads"]["classifiers"].get(&key) {
        if !classifier.is_empty() {
            return Some(crate::launch::jstr(classifier.get("path").unwrap_or(&Value::Null)));
        }
    }
    let name = crate::launch::jstr(&lib["name"]);
    if !key.trim().is_empty() && !name.trim().is_empty() {
        return crate::launch::maven_path(&name, &key);
    }
    None
}

/// Delete everything inside `dir` (creating it if absent), keeping the dir itself.
fn clear_dir(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return std::fs::create_dir_all(dir).map_err(|e| e.to_string());
    }
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let result = if path.is_dir() && !path.is_symlink() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        result.map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

const CLASS_ENTRY: &str = "org/lwjgl/opengl/WindowsDisplay.class";
const BROKEN: [u8; 11] = [0x16, 0x04, 0x14, 0x00, 0xDE, 0x7F, 0x14, 0x00, 0xEF, 0x94, 0x9A];
const FIXED: [u8; 11] = [0x16, 0x04, 0x10, 0x10, 0x7B, 0x0A, 0x00, 0x00, 0x00, 0x94, 0x9A];

/// Write the side-button copy of `original` at `target`. None when the class is missing or the
/// broken sequence is absent or not unique (another LWJGL build, or already fixed) - the caller then
/// keeps the stock jar.
pub fn lwjgl_patch(original: &Path, target: &Path) -> Result<Option<()>, String> {
    let file = std::fs::File::open(original).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut class = Vec::new();
    match zip.by_name(CLASS_ENTRY) {
        Ok(mut entry) => {
            entry.read_to_end(&mut class).map_err(|e| e.to_string())?;
        }
        Err(_) => return Ok(None),
    }
    let Some(at) = index_of_only(&class, &BROKEN) else { return Ok(None) };
    class[at..at + FIXED.len()].copy_from_slice(&FIXED);

    let dir = target.parent().ok_or("no parent")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(
        "{}.{}.tmp",
        target.file_name().and_then(|n| n.to_str()).unwrap_or("lwjgl"),
        std::process::id()
    ));
    let result = (|| -> Result<(), String> {
        let mut out = zip::ZipWriter::new(std::fs::File::create(&tmp).map_err(|e| e.to_string())?);
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let mut options = zip::write::SimpleFileOptions::default();
            if let Some(time) = entry.last_modified() {
                options = options.last_modified_time(time);
            }
            let name = entry.name().to_string();
            if entry.is_dir() {
                out.add_directory(name.trim_end_matches('/'), options).map_err(|e| e.to_string())?;
                continue;
            }
            out.start_file(name.as_str(), options).map_err(|e| e.to_string())?;
            if name == CLASS_ENTRY {
                out.write_all(&class).map_err(|e| e.to_string())?;
            } else {
                std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            }
        }
        out.finish().map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, target).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_file(&tmp);
    result.map(Some)
}

/// Offset of the only occurrence of `needle`, None when absent or repeated.
fn index_of_only(hay: &[u8], needle: &[u8]) -> Option<usize> {
    let mut found = None;
    for i in 0..=hay.len().saturating_sub(needle.len()) {
        if hay.len() >= needle.len() && &hay[i..i + needle.len()] == needle {
            if found.is_some() {
                return None;
            }
            found = Some(i);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_of_only_wants_exactly_one() {
        assert_eq!(index_of_only(b"abcxabc", b"x"), Some(3));
        assert_eq!(index_of_only(b"abcabc", b"abc"), None);
        assert_eq!(index_of_only(b"ab", b"abc"), None);
    }

    /// Writes real files on request: `SOUR_PARITY_FILES` = {"data":..., "version":..., "nativesTo":...,
    /// "lwjgl": [jar, target]}; prints PARITY-FILES with what it wrote.
    #[test]
    fn parity_files() {
        let Ok(spec) = std::env::var("SOUR_PARITY_FILES") else { return };
        let spec: Value = serde_json::from_str(&spec).unwrap();
        let mut report = serde_json::Map::new();
        if let (Some(data), Some(version), Some(to)) =
            (spec["data"].as_str(), spec["version"].as_str(), spec["nativesTo"].as_str())
        {
            let game_root = crate::launch::jpath(&format!("{data}\\minecraft"));
            let merged = crate::launch::load_merged(&game_root, version).unwrap();
            let n = extract_natives(&game_root, &merged.libraries, Path::new(to)).unwrap();
            report.insert("natives".into(), n.into());
        }
        if let Some(pair) = spec["lwjgl"].as_array() {
            let made = lwjgl_patch(Path::new(pair[0].as_str().unwrap()), Path::new(pair[1].as_str().unwrap())).unwrap();
            report.insert("lwjgl".into(), made.is_some().into());
        }
        println!("PARITY-FILES {}", Value::Object(report));
    }
}
