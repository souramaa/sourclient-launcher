//! The profile menu's Duplicate and Export to share.
//!
//! - `profiles.duplicate {id}`: a new profile with the same settings, named "<name> copy" (then "copy 2"...), and a
//!   copy of its folder - mods, config, worlds, packs. Logs and crash reports stay behind. A linked folder (an
//!   instance can junction `resourcepacks` into `.minecraft`) is linked again, never copied through: copying a link
//!   would duplicate the whole target. The profile appears at once; the folder copies in the background and a
//!   toast says when it is done.
//! - `profiles.export {id}`: `<Downloads>\<name>.zip` with what someone needs to play the same setup - the
//!   profile's settings (`sourclient-profile.json`), `mods\` (minus Sour's own core mod, which every install
//!   brings), `config\`, the options files and the server list. Worlds, screenshots, logs, accounts and the
//!   `sourclient\` folder never go in.

use crate::state::StateHub;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// Top-level entries a duplicate leaves behind.
const SKIP_IN_COPY: [&str; 3] = ["logs", "crash-reports", "debug"];
/// Files at the top of the instance that go into an export.
const EXPORT_FILES: [&str; 5] = ["options.txt", "optionsof.txt", "optionsshaders.txt", "servers.dat", "sourclient-icon.png"];
/// Folders that go into an export.
const EXPORT_DIRS: [&str; 2] = ["mods", "config"];

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !matches!(action, "profiles.duplicate" | "profiles.export") {
        return None;
    }
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    let id = request["id"].as_str().unwrap_or("").to_string();
    let profiles = state["profiles"].as_array().cloned().unwrap_or_default();
    let Some(profile) = profiles.iter().find(|p| p["id"].as_str() == Some(id.as_str())).cloned() else {
        return Some(Ok(json!({ "error": "That profile no longer exists." }).to_string()));
    };
    let data_dir = state["settings"]["dataDirectory"].as_str().unwrap_or("").to_string();
    let source = crate::profiles::instance_path(&data_dir, &profile);
    let name = crate::profiles::profile_name(&profile);
    Some(if action == "profiles.duplicate" {
        duplicate(app, &state, profiles, profile, &data_dir, source, name).await
    } else {
        export(app, &profile, source, name)
    })
}

async fn duplicate(app: &AppHandle, state: &Value, mut profiles: Vec<Value>, profile: Value, data_dir: &str, source: PathBuf, name: String) -> Result<String, String> {
    if data_dir.is_empty() {
        return Ok(json!({ "error": "No data folder is set, so there is nothing to copy." }).to_string());
    }
    let new_name = copy_name(&name, &profiles, data_dir);
    let mut copy = profile.clone();
    copy["id"] = Value::from(crate::profiles::new_uuid());
    copy["name"] = Value::from(new_name.clone());
    copy["lastPlayedAt"] = Value::from(0);
    profiles.push(copy.clone());
    crate::actions::set_many(app, vec![(vec!["profiles".to_string()], Value::from(profiles))]).await?;
    let target = crate::profiles::instance_path(data_dir, &copy);
    let app2 = app.clone();
    let reply_name = new_name.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut problems = vec![];
        if source.is_dir() {
            copy_tree(&source, &target, true, &mut problems);
        } else {
            let _ = fs::create_dir_all(&target);
        }
        let message = if problems.is_empty() {
            format!("Made a copy of {name}: {new_name}")
        } else {
            crate::slog!("[profiles] duplicate {name} -> {new_name}: {} file(s) not copied, first: {}", problems.len(), problems[0]);
            format!("Made {new_name}, but {} file(s) could not be copied (is the game running from {name}?)", problems.len())
        };
        crate::profmods::scan_later(&app2);
        toast(&app2, &message);
    });
    let after = app.state::<StateHub>().get(&[]).unwrap_or_else(|| state.clone());
    let mut reply = crate::profiles::data(&after);
    reply.insert("ok".into(), Value::from(true));
    reply.insert("copyName".into(), Value::from(reply_name));
    Ok(Value::Object(reply).to_string())
}

/// "<name> copy", then "<name> copy 2"... - free both as a profile name and as a folder.
fn copy_name(name: &str, profiles: &[Value], data_dir: &str) -> String {
    let taken = |n: &str| {
        profiles.iter().any(|p| crate::profiles::profile_name(p).eq_ignore_ascii_case(n))
            || Path::new(data_dir).join("instances").join(crate::launch::safe(n)).exists()
    };
    let base = format!("{name} copy");
    if !taken(&base) {
        return base;
    }
    (2..).map(|i| format!("{base} {i}")).find(|n| !taken(n)).unwrap_or(base)
}

/// Copy `from` into `to`. Links are made again pointing at the same place; `top` skips SKIP_IN_COPY.
fn copy_tree(from: &Path, to: &Path, top: bool, problems: &mut Vec<String>) {
    if let Err(e) = fs::create_dir_all(to) {
        problems.push(format!("{}: {e}", to.display()));
        return;
    }
    let Ok(entries) = fs::read_dir(from) else {
        problems.push(format!("{}: could not be read", from.display()));
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if top && SKIP_IN_COPY.iter().any(|s| name.to_string_lossy().eq_ignore_ascii_case(s)) {
            continue;
        }
        let src = entry.path();
        let dst = to.join(&name);
        let Ok(meta) = fs::symlink_metadata(&src) else { continue };
        if is_link(&meta) {
            if let Err(e) = relink(&src, &dst, meta.is_dir() || src.is_dir()) {
                problems.push(format!("{}: {e}", src.display()));
            }
        } else if meta.is_dir() {
            copy_tree(&src, &dst, false, problems);
        } else if let Err(e) = fs::copy(&src, &dst) {
            problems.push(format!("{}: {e}", src.display()));
        }
    }
}

#[cfg(windows)]
fn is_link(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_type().is_symlink() || meta.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT
}

#[cfg(not(windows))]
fn is_link(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

/// The same link again. A folder link becomes a junction (no admin rights needed); a file link is copied, since
/// a file symlink needs Developer Mode and a copy behaves the same for the game.
fn relink(src: &Path, dst: &Path, dir: bool) -> Result<(), String> {
    let target = fs::read_link(src).map_err(|e| e.to_string())?;
    if !dir {
        return fs::copy(src, dst).map(|_| ()).map_err(|e| e.to_string());
    }
    let target = target.to_string_lossy().trim_start_matches(r"\??\").to_string();
    let mut cmd = std::process::Command::new("cmd");
    cmd.args(["/c", "mklink", "/J"]).arg(dst).arg(&target);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn export(app: &AppHandle, profile: &Value, source: PathBuf, name: String) -> Result<String, String> {
    let downloads = crate::modlocal::downloads_dir();
    let zip_path = free_file(&downloads, &crate::launch::safe(&name), "zip");
    let settings = json!({
        "format": 1,
        "name": name,
        "gameVersion": crate::profiles::profile_version(profile),
        "modLoader": crate::profiles::profile_loader(profile),
        "maxRamMb": profile["maxRamMb"],
        "extraJavaArgs": profile["extraJavaArgs"],
        "windowResolution": profile["windowResolution"],
        "javaMajor": profile["javaMajor"],
        "exportedBy": format!("Sour Client {}", crate::meinfo::VERSION),
    });
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let message = match write_export(&zip_path, &source, &settings) {
            Ok(count) => {
                reveal(&zip_path);
                format!("Saved {} to Downloads ({count} files)", zip_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
            }
            Err(e) => {
                let _ = fs::remove_file(&zip_path);
                crate::slog!("[profiles] export {name}: {e}");
                format!("Could not export {name}: {e}")
            }
        };
        toast(&app, &message);
    });
    Ok(json!({ "ok": true }).to_string())
}

/// `<dir>\<stem>.zip`, else `<stem> (2).zip`...
fn free_file(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..).map(|i| dir.join(format!("{stem} ({i}).{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// The zip. Returns how many files went in (the settings file included).
fn write_export(zip_path: &Path, instance: &Path, settings: &Value) -> Result<usize, String> {
    if let Some(parent) = zip_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut files: Vec<(String, PathBuf)> = vec![];
    for f in EXPORT_FILES {
        let p = instance.join(f);
        if p.is_file() {
            files.push((f.to_string(), p));
        }
    }
    for d in EXPORT_DIRS {
        collect(&instance.join(d), d, &mut files);
    }
    files.retain(|(name, _)| !is_core_mod(name));
    let tmp = zip_path.with_extension("zip.part");
    let mut zip = zip::ZipWriter::new(fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("sourclient-profile.json", options).map_err(|e| e.to_string())?;
    zip.write_all(serde_json::to_string_pretty(settings).unwrap_or_default().as_bytes()).map_err(|e| e.to_string())?;
    for (name, path) in &files {
        let Ok(bytes) = fs::read(path) else { continue }; // a file the game holds open is left out, not fatal
        zip.start_file(name.as_str(), options).map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    fs::rename(&tmp, zip_path).map_err(|e| e.to_string())?;
    Ok(files.len() + 1)
}

/// Every file under `dir` (following no links), named `prefix/relative/path` with forward slashes.
fn collect(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(meta) = fs::symlink_metadata(entry.path()) else { continue };
        if is_link(&meta) {
            continue;
        }
        let name = format!("{prefix}/{}", entry.file_name().to_string_lossy());
        if meta.is_dir() {
            collect(&entry.path(), &name, out);
        } else {
            out.push((name, entry.path()));
        }
    }
}

/// Sour's own core mod: every install deploys it, and an old copy in a share would fight the receiver's.
fn is_core_mod(zip_name: &str) -> bool {
    let lower = zip_name.to_ascii_lowercase();
    lower.starts_with("mods/") && (lower.contains("sourclient-core-game-side") || lower.ends_with("/sourclient-1.8.9.jar"))
}

fn reveal(file: &Path) {
    let _ = crate::shots::reveal(file);
}

fn toast(app: &AppHandle, message: &str) {
    app.state::<crate::PushQueue>().push(app, json!({ "type": "toast", "message": message }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sc-profcopy-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn copy_names_skip_taken_profiles_and_folders() {
        let data = scratch("names");
        let profiles = vec![json!({ "name": "g" }), json!({ "name": "g copy" })];
        fs::create_dir_all(data.join("instances").join(crate::launch::safe("g copy 2"))).unwrap();
        assert_eq!(copy_name("g", &profiles, &data.to_string_lossy()), "g copy 3");
        assert_eq!(copy_name("Modern", &profiles, &data.to_string_lossy()), "Modern copy");
    }

    #[test]
    fn a_duplicate_copies_files_and_leaves_logs_behind() {
        let root = scratch("tree");
        let src = root.join("src");
        fs::create_dir_all(src.join("mods")).unwrap();
        fs::create_dir_all(src.join("logs")).unwrap();
        fs::write(src.join("mods").join("a.jar"), b"jar").unwrap();
        fs::write(src.join("logs").join("latest.log"), b"log").unwrap();
        fs::write(src.join("options.txt"), b"fov:70").unwrap();
        let mut problems = vec![];
        copy_tree(&src, &root.join("dst"), true, &mut problems);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(fs::read(root.join("dst").join("mods").join("a.jar")).unwrap(), b"jar");
        assert!(root.join("dst").join("options.txt").is_file());
        assert!(!root.join("dst").join("logs").exists());
    }

    #[test]
    fn an_export_has_settings_mods_and_config_but_no_core_mod_or_worlds() {
        let root = scratch("export");
        let inst = root.join("inst");
        fs::create_dir_all(inst.join("mods").join("1.8.9")).unwrap();
        fs::create_dir_all(inst.join("config")).unwrap();
        fs::create_dir_all(inst.join("saves").join("World")).unwrap();
        fs::write(inst.join("mods").join("keystrokes.jar"), b"k").unwrap();
        fs::write(inst.join("mods").join("1.8.9").join("sourclient-core-game-side-SourClient-1.8.9.jar"), b"core").unwrap();
        fs::write(inst.join("config").join("a.cfg"), b"x=1").unwrap();
        fs::write(inst.join("saves").join("World").join("level.dat"), b"w").unwrap();
        fs::write(inst.join("options.txt"), b"fov:70").unwrap();
        let zip_path = root.join("out.zip");
        let n = write_export(&zip_path, &inst, &json!({ "format": 1, "name": "g" })).unwrap();
        let mut archive = zip::ZipArchive::new(fs::File::open(&zip_path).unwrap()).unwrap();
        let mut names: Vec<String> = (0..archive.len()).map(|i| archive.by_index(i).unwrap().name().to_string()).collect();
        names.sort();
        assert_eq!(names, vec!["config/a.cfg", "mods/keystrokes.jar", "options.txt", "sourclient-profile.json"]);
        assert_eq!(n, 4);
    }

    #[test]
    fn a_taken_zip_name_gets_a_number() {
        let d = scratch("free");
        fs::write(d.join("g.zip"), b"").unwrap();
        assert_eq!(free_file(&d, "g", "zip").file_name().unwrap(), "g (2).zip");
    }
}
