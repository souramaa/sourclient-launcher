//! `MinecraftRuntimeService.shellPreLaunch` in Rust: what run.rs used to get from `helper.launch.prelaunch`.
//!
//! - The backend sync starts in the background (ingame.rs `launch_sync`).
//! - The theme export is already done by the Rust install, so it is not repeated here.
//! - A modern-forge profile's first launch carries the player's vanilla options over (`seedModernOptions`).
//! - The OptiFine / vanilla performance defaults are applied once per instance (`OptiFineDefaultsService.apply`).
//! - The launch snapshot is the hub state with every account's tokens blanked; the token is the active
//!   account's, revealed.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// The `helper.launch.prelaunch` answer, built here. `instance` is the install's instance folder.
pub fn answer(app: &AppHandle, instance: &Path) -> Value {
    let hub = app.state::<crate::state::StateHub>();
    let mut state = hub.get(&[]).unwrap_or(Value::Null);
    let Some(profile) = crate::lfacts::active_profile(&state) else {
        return json!({ "ok": false, "error": "The launch lost its profile; press Play again." });
    };
    let accounts = state["accounts"].clone();
    let active_id = text(&state["activeAccountId"]);
    let Some(account) = crate::accounts::active_account(&accounts, &active_id).cloned() else {
        return json!({ "ok": false, "error": "The launch lost its profile; press Play again." });
    };

    let sync = !crate::cloak::base_url(app).is_empty();
    if sync {
        crate::ingame::launch_sync(app, instance.to_path_buf(), &account);
    }
    let mut lines = Vec::new();
    let modern = crate::coremods::is_modern_forge(&text(&profile["gameVersion"]));
    if modern {
        if let Some(seeded) = seed_modern_options(instance, &shared_minecraft_dir()) {
            lines.push(seeded);
        }
    }
    if optifine_defaults(instance, !modern) {
        lines.push("Applied SourClient performance defaults (Render Regions on, Smooth FPS off; applied once).".to_string());
    }

    if let Some(list) = state["accounts"].as_array_mut() {
        for a in list {
            if a.is_object() {
                a["accessToken"] = json!("");
                a["refreshToken"] = json!("");
            }
        }
    }
    let token = crate::dpapi::reveal(&text(&account["accessToken"]));
    json!({
        "ok": true,
        "sync": sync,
        "lines": lines,
        "token": token,
        "state": state,
        "profileName": text(&profile["name"]),
    })
}

/// `ProfileImportService.sharedMinecraftDir` on Windows: `%APPDATA%\.minecraft`.
fn shared_minecraft_dir() -> PathBuf {
    crate::install::vanilla_minecraft_dir()
}

const FIRST_MODERN_DATA_VERSION: i64 = 1519;

/// The `version:` data version in an options.txt's first five lines, or 0.
fn data_version(file: &Path) -> std::io::Result<i64> {
    let bytes = std::fs::read(file)?;
    let body = String::from_utf8_lossy(&bytes);
    Ok(body
        .lines()
        .take(5)
        .find(|l| l.starts_with("version:"))
        .map(|l| l[8..].trim().parse::<i64>().unwrap_or(0))
        .unwrap_or(0))
}

fn write_marker(marker: &Path, body: &str) -> std::io::Result<()> {
    if let Some(dir) = marker.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(marker, format!("{body}\r\n"))
}

/// `seedModernOptions`: None = nothing to say.
fn seed_modern_options(instance: &Path, shared: &Path) -> Option<String> {
    let run = || -> std::io::Result<Option<String>> {
        let marker = instance.join("sourclient").join("options-seeded.txt");
        if marker.exists() {
            return Ok(None);
        }
        let target = instance.join("options.txt");
        if target.exists() && data_version(&target)? > 0 {
            write_marker(&marker, "kept the instance's own modern options.txt")?;
            return Ok(None);
        }
        let source = shared.join("options.txt");
        let source_version = if source.exists() { data_version(&source)? } else { -1 };
        if source_version < FIRST_MODERN_DATA_VERSION {
            return Ok(None); // nothing modern to bring over yet; no marker, a later launch may find one
        }
        if target.exists() {
            std::fs::copy(&target, instance.join("options.txt.pre-seed"))?;
        }
        std::fs::copy(&source, &target)?;
        let servers = instance.join("servers.dat");
        let source_servers = shared.join("servers.dat");
        let copied_servers = !servers.exists() && source_servers.exists();
        if copied_servers {
            std::fs::copy(&source_servers, &servers)?;
        }
        write_marker(&marker, &format!("seeded from {} (version:{source_version})", source.display()))?;
        Ok(Some(format!(
            "Carried your Minecraft settings and enabled resource packs over from .minecraft (version:{source_version}{}).",
            if copied_servers { ", plus your server list" } else { "" }
        )))
    };
    match run() {
        Ok(said) => said,
        Err(e) => Some(format!("Could not carry settings over from .minecraft: {e}")),
    }
}

const NEW_INSTANCE_MARKER: &str = "newInstance.seeded=true";
const RENDER_REGIONS_MARKER: &str = "renderRegions.applied=true";
const SMOOTH_FPS_MARKER: &str = "smoothFpsOff.applied=true";
const VBO_MARKER: &str = "vbo.applied=true";

fn pairs(kv: &[(&str, &str)]) -> Vec<(String, String)> {
    kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn exists_no_follow(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// `OptiFineDefaultsService.apply(instance, seedVanilla)`: true when a file changed.
fn optifine_defaults(instance: &Path, seed_vanilla: bool) -> bool {
    let Some(name) = instance.file_name().map(|n| n.to_string_lossy().to_lowercase()) else { return false };
    if name == "sourbench" || name == "vanillabench" {
        return false;
    }
    let marker = instance.join("sourclient").join("optifine-defaults.properties");
    let options_of = instance.join("optionsof.txt");
    let vanilla = instance.join("options.txt");
    let run = || -> Result<bool, String> {
        let applied = if marker.is_file() { std::fs::read_to_string(&marker).map_err(|e| e.to_string())? } else { String::new() };
        let mut new_markers: Vec<&str> = Vec::new();
        let mut changed = false;
        let fresh = !applied.contains(NEW_INSTANCE_MARKER) && !exists_no_follow(&options_of) && !exists_no_follow(&vanilla);
        if fresh {
            changed |= crate::imports::set_keys(&options_of, &pairs(&[("ofRenderRegions", "true"), ("ofSmoothFps", "false"), ("ofFastMath", "true")]))?;
            if seed_vanilla {
                changed |= crate::imports::set_keys(
                    &vanilla,
                    &pairs(&[("maxFps", "260"), ("enableVsync", "false"), ("renderClouds", "false"), ("entityShadows", "false"), ("useVbo", "true")]),
                )?;
            }
            new_markers.extend([NEW_INSTANCE_MARKER, RENDER_REGIONS_MARKER, SMOOTH_FPS_MARKER]);
            if seed_vanilla {
                new_markers.push(VBO_MARKER);
            }
        } else {
            if !applied.contains(RENDER_REGIONS_MARKER) {
                changed |= crate::imports::set_keys(&options_of, &pairs(&[("ofRenderRegions", "true")]))?;
                new_markers.push(RENDER_REGIONS_MARKER);
            }
            if !applied.contains(SMOOTH_FPS_MARKER) {
                if options_of.is_file() {
                    let body = std::fs::read_to_string(&options_of).map_err(|e| e.to_string())?;
                    if body.split('\n').any(|l| l.starts_with("ofSmoothFps:")) {
                        changed |= crate::imports::set_keys(&options_of, &pairs(&[("ofSmoothFps", "false")]))?;
                    }
                }
                new_markers.push(SMOOTH_FPS_MARKER);
            }
            if seed_vanilla && !applied.contains(VBO_MARKER) && vanilla.is_file() {
                changed |= crate::imports::set_keys(&vanilla, &pairs(&[("useVbo", "true")]))?;
                new_markers.push(VBO_MARKER);
            }
        }
        if !new_markers.is_empty() {
            let mut body = if applied.is_empty() { "# SourClient defaults already applied to this instance.\n".to_string() } else { applied };
            if !body.is_empty() && !body.ends_with('\n') {
                body.push('\n');
            }
            for m in new_markers {
                body.push_str(m);
                body.push('\n');
            }
            if let Some(dir) = marker.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&marker, body).map_err(|e| e.to_string())?;
        }
        Ok(changed)
    };
    run().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sour-prelaunch-{name}-{}", std::process::id())).join("g");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_fresh_instance_gets_every_default_once() {
        let dir = temp("fresh");
        assert!(optifine_defaults(&dir, true));
        assert_eq!(std::fs::read_to_string(dir.join("optionsof.txt")).unwrap(), "ofRenderRegions:true\nofSmoothFps:false\nofFastMath:true\n");
        assert_eq!(
            std::fs::read_to_string(dir.join("options.txt")).unwrap(),
            "maxFps:260\nenableVsync:false\nrenderClouds:false\nentityShadows:false\nuseVbo:true\n"
        );
        let marker = std::fs::read_to_string(dir.join("sourclient/optifine-defaults.properties")).unwrap();
        assert_eq!(marker, "# SourClient defaults already applied to this instance.\nnewInstance.seeded=true\nrenderRegions.applied=true\nsmoothFpsOff.applied=true\nvbo.applied=true\n");
        assert!(!optifine_defaults(&dir, true), "applied once");
    }

    #[test]
    fn an_old_instance_only_gets_the_missing_markers() {
        let dir = temp("old");
        std::fs::write(dir.join("optionsof.txt"), "ofSmoothFps:true\r\nofFastRender:false\r\n").unwrap();
        assert!(optifine_defaults(&dir, false));
        assert_eq!(std::fs::read_to_string(dir.join("optionsof.txt")).unwrap(), "ofSmoothFps:false\r\nofFastRender:false\r\nofRenderRegions:true\r\n");
        assert!(!dir.join("options.txt").exists());
    }

    #[test]
    fn modern_options_come_over_once_and_only_when_modern() {
        let dir = temp("seed");
        let shared = dir.parent().unwrap().join("mc");
        std::fs::create_dir_all(&shared).unwrap();
        std::fs::write(shared.join("options.txt"), "fov:0\n").unwrap();
        assert_eq!(seed_modern_options(&dir, &shared), None, "1.8-era source is left alone");
        std::fs::write(shared.join("options.txt"), "version:3955\nfov:0\n").unwrap();
        std::fs::write(shared.join("servers.dat"), "x").unwrap();
        std::fs::write(dir.join("options.txt"), "fov:1\n").unwrap();
        let said = seed_modern_options(&dir, &shared).unwrap();
        assert_eq!(said, "Carried your Minecraft settings and enabled resource packs over from .minecraft (version:3955, plus your server list).");
        assert_eq!(std::fs::read_to_string(dir.join("options.txt.pre-seed")).unwrap(), "fov:1\n");
        assert_eq!(seed_modern_options(&dir, &shared), None, "marker written");
    }
}
