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
pub const BETA_CORE_JARS: &[(&str, &str)] = &[("26.3", "SourClient-26.3.jar")];

const ALGORITHM: &str = "SHA-384";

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
