//! Beta game versions' Sour jars. A version still in beta (26.3) is not in the installer: everything the
//! installer carries is listed publicly and downloadable by anyone. Its jar comes from the backend instead
//! (`GET /beta-core/<version>`), which answers only an account on that version's beta
//! list. Before a launch of such a version, [`ensure`] keeps `<dataDir>/beta-core/<file>` equal to what the
//! backend serves this account; `coremods` uses that copy when the installer has none.
//!
//! Taken off the list, the next launch deletes the local copy (the backend answers 403). Offline, or with no Sour
//! Client session, the copy already here is used and the launch log says so.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tauri::AppHandle;

/// (game version, jar file name) for each beta version whose Sour jar comes from the backend.
/// `1.8.9-vulkan` is not a game version: its "jar" holds only the Vulkan library (`natives/sourvk.dll`), which the
/// public 1.8.9 mod jar leaves out. See [`export_vulkan_beta`].
pub const BETA_CORE_JARS: &[(&str, &str)] = &[("26.3", "SourClient-26.3.jar"), (crate::profiles::VULKAN_189_BETA, "SourVulkan-1.8.9.jar"), (crate::profiles::MODERN_BETA, MODERN_JAR)];
/// The installer carries a jar of this name too: `coremods` prefers the copy here while there is one.
pub const MODERN_JAR: &str = "SourClient-1.21.11.jar";

const ALGORITHM: &str = "SHA-384";

/// Before a 1.8.9 launch: the Vulkan Renderer beta. The public 1.8.9 jar has no Vulkan library, so the
/// renderer cannot start from it whatever flags are set. For an account on the `1.8.9-vulkan` beta list (or
/// owner/developer/admin) the library comes from the backend (`/beta-core/1.8.9-vulkan`, the same route and checks as
/// 26.3's jar, via [`ensure`]) and is copied to `<instance>/sourclient/vulkan-beta.jar`; the mod shows the setting and
/// loads the library only when that file is there (`VulkanOptIn.betaAllowed` / `extractDll`). Taken off the list:
/// both copies are deleted. With no `/entitlements` answer yet this session (offline, backend down) nothing changes,
/// so a tester keeps it offline and a removal lands on the next answered launch. Lines for the launch log.
pub fn export_vulkan_beta(app: &AppHandle, state: &Value, data_dir: &Path, instance: &Path, game_version: &str) -> Vec<String> {
    if game_version != "1.8.9" {
        return vec![];
    }
    let key = crate::profiles::VULKAN_189_BETA;
    let uuid = crate::accounts::active_account(&state["accounts"], state["activeAccountId"].as_str().unwrap_or(""))
        .and_then(|a| a["uuid"].as_str().map(str::to_string))
        .unwrap_or_default();
    let in_game = instance.join("sourclient").join("vulkan-beta.jar");
    // an older build wrote a text flag here; the jar replaced it
    let _ = fs::remove_file(instance.join("sourclient").join("vulkan-beta.txt"));
    if !crate::meinfo::beta_known(&uuid) {
        return vec!["[beta] Vulkan: no account answer yet, left as it was".into()];
    }
    let file = BETA_CORE_JARS.iter().find(|(v, _)| *v == key).map(|(_, f)| *f).unwrap_or("SourVulkan-1.8.9.jar");
    if !crate::meinfo::beta_allows(&uuid, key) {
        let had = in_game.is_file();
        let _ = fs::remove_file(&in_game);
        let _ = fs::remove_file(dir(data_dir).join(file));
        return if had { vec!["[beta] Vulkan: not on the beta list - removed".into()] } else { vec![] };
    }
    let mut lines = ensure(app, data_dir, key);
    lines.push(match local_copy(data_dir, file) {
        None => format!("[beta] Vulkan: no library to hand the game{}", if in_game.is_file() { " - keeping the one already there" } else { "" }),
        Some(src) => match place(&src, &in_game) {
            Ok(true) => "[beta] Vulkan: library handed to the game".into(),
            Ok(false) => "[beta] Vulkan: library already in the game folder".into(),
            Err(e) => format!("[beta] Vulkan: could not copy the library: {e}"),
        },
    });
    lines
}

/// Before a 1.21.11 launch: its beta jar for an account on the `1.21.11-beta` list. Anybody else, and everybody once
/// the server has no such jar (the beta is over), goes back to the installer's. No account answer yet: left as it was.
pub fn ensure_modern_beta(app: &AppHandle, state: &Value, data_dir: &Path, game_version: &str) -> Vec<String> {
    if game_version != "1.21.11" {
        return vec![];
    }
    let uuid = crate::accounts::active_account(&state["accounts"], state["activeAccountId"].as_str().unwrap_or(""))
        .and_then(|a| a["uuid"].as_str().map(str::to_string))
        .unwrap_or_default();
    let copy = dir(data_dir).join(MODERN_JAR);
    if !crate::meinfo::beta_known(&uuid) {
        return if copy.is_file() { vec!["[beta] 1.21.11: no account answer yet, using the beta jar already here".into()] } else { vec![] };
    }
    if !crate::meinfo::beta_allows(&uuid, crate::profiles::MODERN_BETA) {
        return if fs::remove_file(&copy).is_ok() { vec!["[beta] 1.21.11: not on the beta list - removed the beta jar".into()] } else { vec![] };
    }
    ensure(app, data_dir, crate::profiles::MODERN_BETA)
}

/// Copies `src` over `dst` through a temp file and a rename when they differ. Ok(true) = copied.
fn place(src: &Path, dst: &Path) -> Result<bool, String> {
    let bytes = fs::read(src).map_err(|e| format!("{}: {e}", src.display()))?;
    if fs::read(dst).map(|old| old == bytes).unwrap_or(false) {
        return Ok(false);
    }
    fs::create_dir_all(dst.parent().ok_or("no parent")?).map_err(|e| e.to_string())?;
    let part = dst.with_extension("jar.part");
    fs::write(&part, &bytes).map_err(|e| format!("{}: {e}", part.display()))?;
    fs::rename(&part, dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    Ok(true)
}

fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("beta-core")
}

/// The fetched copy of `file_name` (a jar named in [`BETA_CORE_JARS`]), if there is one.
pub fn local_copy(data_dir: &Path, file_name: &str) -> Option<PathBuf> {
    if !BETA_CORE_JARS.iter().any(|(_, f)| *f == file_name) {
        return None;
    }
    let p = dir(data_dir).join(file_name);
    p.is_file().then_some(p)
}

/// Before launching `game_version`: fetch or refresh its beta jar for the active account. Lines for the launch log;
/// never an error - with no jar, coremods reports the missing core mod as it would anyway.
pub fn ensure(app: &AppHandle, data_dir: &Path, game_version: &str) -> Vec<String> {
    let Some((version, file)) = BETA_CORE_JARS.iter().find(|(v, _)| *v == game_version) else { return vec![] };
    let target = dir(data_dir).join(file);
    let Some((base, token)) = crate::bsession::bearer(app, false) else {
        return vec![if target.is_file() {
            format!("[beta] {version}: no Sour Client session, using the beta jar already here")
        } else {
            format!("[beta] {version}: no Sour Client session, so the {version} beta jar cannot be fetched")
        }];
    };
    let client = match crate::http::Client::new() {
        Ok(c) => c,
        Err(e) => return vec![format!("[beta] {version}: {e}")],
    };
    let header = format!("Authorization: Bearer {token}");
    let mut get = |path: &str| -> Result<(u32, Vec<u8>), String> {
        let (status, _, body) = client.exchange_full("GET", &format!("{base}{path}"), Some(&header), None, Default::default())?;
        Ok((status, body))
    };
    vec![match sync(&mut get, version, &target) {
        Ok(line) | Err(line) => format!("[beta] {version}: {line}"),
    }]
}

/// The backend conversation, apart from the session so it can be tested. Ok/Err = a line for the log.
fn sync(get: &mut dyn FnMut(&str) -> Result<(u32, Vec<u8>), String>, version: &str, target: &Path) -> Result<String, String> {
    let (status, body) = get(&format!("/beta-core/{version}")).map_err(|e| keep(target, &e))?;
    match status {
        200 => {}
        403 => {
            let removed = target.is_file() && fs::remove_file(target).is_ok();
            return Ok(if removed { "this account is not on the beta list - removed the local beta jar".into() } else { "this account is not on the beta list".into() });
        }
        404 if version == crate::profiles::MODERN_BETA => {
            let _ = fs::remove_file(target);
            return Ok("the server has no beta jar, using the installed version".into());
        }
        404 => return Err(keep(target, "the server has no beta jar for this version")),
        s => return Err(keep(target, &format!("the server answered {s}"))),
    }
    let meta: Value = serde_json::from_slice(&body).map_err(|e| keep(target, &format!("unreadable answer ({e})")))?;
    let want = meta["sha384"].as_str().unwrap_or("").to_ascii_lowercase();
    let size = meta["size"].as_u64().unwrap_or(0);
    if want.len() != 96 || size == 0 {
        return Err(keep(target, "the answer has no hash"));
    }
    if target.is_file() && crate::http::digest_file(target, ALGORITHM).map(|h| h == want).unwrap_or(false) {
        return Ok("beta jar is up to date".into());
    }
    let (status, bytes) = get(&format!("/beta-core/{version}/jar")).map_err(|e| keep(target, &e))?;
    if status != 200 {
        return Err(keep(target, &format!("the download answered {status}")));
    }
    let mut digest = crate::http::Digest::new(ALGORITHM)?;
    digest.update(&bytes)?;
    if bytes.len() as u64 != size || digest.hex()? != want {
        return Err(keep(target, "the download did not match its hash - not used"));
    }
    fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
    let part = target.with_extension("jar.part");
    fs::write(&part, &bytes).map_err(|e| format!("{}: {e}", part.display()))?;
    fs::rename(&part, target).map_err(|e| format!("{}: {e}", target.display()))?;
    Ok(format!("fetched the beta jar ({} bytes)", bytes.len()))
}

/// A failure line that also says whether an older copy is still here to launch with.
fn keep(target: &Path, why: &str) -> String {
    if target.is_file() { format!("{why}; using the beta jar already here") } else { format!("{why}; no beta jar here") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sour-betajar-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn hex384(bytes: &[u8]) -> String {
        let mut d = crate::http::Digest::new(ALGORITHM).unwrap();
        d.update(bytes).unwrap();
        d.hex().unwrap()
    }

    fn server(jar: Vec<u8>, meta_status: u32) -> impl FnMut(&str) -> Result<(u32, Vec<u8>), String> {
        let meta = serde_json::json!({ "version": "26.3", "file": "SourClient-26.3.jar", "sha384": hex384(&jar), "size": jar.len() });
        move |path: &str| {
            Ok(match path {
                "/beta-core/26.3" => (meta_status, serde_json::to_vec(&meta).unwrap()),
                "/beta-core/26.3/jar" => (200, jar.clone()),
                _ => (404, vec![]),
            })
        }
    }

    #[test]
    fn a_tester_gets_the_jar_then_keeps_it_until_it_changes() {
        let d = scratch("ok");
        let target = d.join("beta-core").join("SourClient-26.3.jar");
        let mut get = server(b"jar-one".to_vec(), 200);
        assert_eq!(sync(&mut get, "26.3", &target).unwrap(), "fetched the beta jar (7 bytes)");
        assert_eq!(fs::read(&target).unwrap(), b"jar-one");
        assert_eq!(sync(&mut get, "26.3", &target).unwrap(), "beta jar is up to date");
        let mut newer = server(b"jar-two!".to_vec(), 200);
        assert!(sync(&mut newer, "26.3", &target).unwrap().starts_with("fetched"));
        assert_eq!(fs::read(&target).unwrap(), b"jar-two!");
        assert_eq!(local_copy(&d, "SourClient-26.3.jar"), Some(target));
        assert_eq!(local_copy(&d, "SourClient-1.8.9.jar"), None, "only beta jars are looked up here");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn off_the_list_the_local_copy_is_removed() {
        let d = scratch("off");
        let target = d.join("beta-core").join("SourClient-26.3.jar");
        sync(&mut server(b"jar".to_vec(), 200), "26.3", &target).unwrap();
        assert!(sync(&mut server(b"jar".to_vec(), 403), "26.3", &target).unwrap().contains("removed"));
        assert!(!target.exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_finished_1_21_11_beta_goes_back_to_the_installed_jar() {
        let d = scratch("over");
        let target = d.join("beta-core").join(MODERN_JAR);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"beta").unwrap();
        assert_eq!(local_copy(&d, MODERN_JAR), Some(target.clone()));
        let mut offline = |_: &str| -> Result<(u32, Vec<u8>), String> { Err("no network".into()) };
        assert!(sync(&mut offline, crate::profiles::MODERN_BETA, &target).is_err() && target.is_file());
        let mut none = |_: &str| -> Result<(u32, Vec<u8>), String> { Ok((404, vec![])) };
        assert!(sync(&mut none, crate::profiles::MODERN_BETA, &target).is_ok());
        assert_eq!(local_copy(&d, MODERN_JAR), None);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_bad_download_or_no_answer_never_replaces_the_copy() {
        let d = scratch("bad");
        let target = d.join("beta-core").join("SourClient-26.3.jar");
        sync(&mut server(b"good".to_vec(), 200), "26.3", &target).unwrap();
        let meta = serde_json::json!({ "sha384": hex384(b"other"), "size": 5 });
        let mut lying = move |p: &str| -> Result<(u32, Vec<u8>), String> {
            Ok(if p.ends_with("/jar") { (200, b"evil!".to_vec()) } else { (200, serde_json::to_vec(&meta).unwrap()) })
        };
        assert!(sync(&mut lying, "26.3", &target).unwrap_err().contains("did not match"));
        let mut offline = |_: &str| -> Result<(u32, Vec<u8>), String> { Err("no network".into()) };
        assert!(sync(&mut offline, "26.3", &target).unwrap_err().contains("using the beta jar already here"));
        assert_eq!(fs::read(&target).unwrap(), b"good");
        let _ = fs::remove_dir_all(&d);
    }
}
