//! The "Game files checked" step of a launch: the version chain, assets and libraries, with the verified-files
//! record (`cache/verified-files.tsv`).
//!
//! The version (Forge/Fabric installs, the version JSONs) is resolved before this runs; every JSON in the chain
//! is on disk by then. Ask: `{cmd: "game.files", gameRoot, versionId, fullCheck, verifiedStore}`.
//! Progress lines go back live, because a first install fetches thousands of files.
//!
//! **Asset objects download in parallel** (8 workers; `SOUR_RUST_FILES_WORKERS` overrides, and 1 is the
//! plain sequential order). `Assets installed: N/M` counts every index entry; the order of the
//! `Downloading x...` lines varies, and on a failure the error is the first failing entry in index order, while
//! entries after it that other workers had already fetched stay (verified) on disk. Duplicate hashes in the index
//! are fetched once, so no two workers ever share a `.part`.
//!
//! Outcomes: `Ok(None)` done; `Ok(Some(error))` done but failed (the launch stops with it, and a network failure
//! is not retried a second time); `Err(reason)` declined before anything was fetched.

use crate::coremods::Verified;
use crate::http::{sha1_file, Client};
use crate::launch::{jstr, library_allowed, load_merged, maven_path};
use serde_json::Value;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Mutex};

const DEFAULT_LIBRARY_BASE: &str = "https://libraries.minecraft.net/";
const FORGE_LIBRARY_BASE: &str = "https://maven.minecraftforge.net/";
const ASSET_OBJECT_BASE: &str = "https://resources.download.minecraft.net/";
/// `ForgeInstallerService.FORGE_1_8_9_COORDINATE` / `FORGE_1_8_9_UNIVERSAL_SHA1`.
const FORGE_1_8_9_COORDINATE: &str = "net.minecraftforge:forge:1.8.9-11.15.1.2318-1.8.9";
const FORGE_1_8_9_UNIVERSAL_SHA1: &str = "beda619c465af293e63952dd573c137c17c0a4cd";
/// Minecraft's rule and natives name for this platform.
#[cfg(windows)]
const OS_NAME: &str = "windows";
#[cfg(target_os = "macos")]
const OS_NAME: &str = "osx";
#[cfg(not(any(windows, target_os = "macos")))]
const OS_NAME: &str = "linux";
const ARCH: &str = "64";

pub fn handle_ask(ask: &Value, log: &mut dyn FnMut(String)) -> Result<Option<String>, String> {
    let game_root = PathBuf::from(jstr(&ask["gameRoot"]));
    let version_id = jstr(&ask["versionId"]);
    if !game_root.is_absolute() || version_id.trim().is_empty() {
        return Err("no gameRoot / versionId".into());
    }
    let merged = load_merged(&game_root.to_string_lossy(), &version_id)?;
    // Plan everything that needs a JSON first, so a decline happens before any fetch.
    let mut chain = Vec::new();
    for id in &merged.chain {
        let file = game_root.join("versions").join(id).join(format!("{id}.json"));
        let raw: Value = fs::read_to_string(&file)
            .map_err(|e| format!("{}: {e}", file.display()))
            .and_then(|t| serde_json::from_str(&t).map_err(|e| format!("{}: {e}", file.display())))?;
        chain.push((id.clone(), raw));
    }
    let client = Client::new()?;
    let mut verified = if ask["fullCheck"].as_bool() == Some(true) {
        None
    } else {
        Some(Verified::load(Path::new(&jstr(&ask["verifiedStore"]))))
    };
    let mut step = Step { client: &client, verified: Mutex::new(verified.as_mut()), log, workers: workers() };
    let result = (|| -> Result<(), String> {
        install_version_chain(&mut step, &game_root, &chain)?;
        install_assets(&mut step, &game_root, &merged.asset_index)?;
        install_libraries(&mut step, &game_root, &merged.libraries)
    })();
    if let Some(v) = verified.as_ref() {
        v.save(); // saved whatever happened
    }
    Ok(result.err())
}

struct Step<'a> {
    client: &'a Client,
    verified: Record<'a>,
    log: &'a mut dyn FnMut(String),
    workers: usize,
}

type Record<'a> = Mutex<Option<&'a mut Verified>>;

fn workers() -> usize {
    std::env::var("SOUR_RUST_FILES_WORKERS").ok().and_then(|v| v.trim().parse().ok()).filter(|&n| n >= 1).unwrap_or(8).min(32)
}

fn install_version_chain(step: &mut Step, game_root: &Path, chain: &[(String, Value)]) -> Result<(), String> {
    for (id, raw) in chain {
        let client = &raw["downloads"]["client"];
        if !matches!(client, Value::Object(m) if !m.is_empty()) {
            continue;
        }
        let mut url = jstr(&client["url"]);
        let mut sha1 = jstr(&client["sha1"]);
        if is_legacy_forge_189(id) && (url.trim().is_empty() || url.ends_with("/forge-1.8.9-11.15.1.2318-1.8.9.jar")) {
            url = format!("{FORGE_LIBRARY_BASE}{}", maven_path(FORGE_1_8_9_COORDINATE, "universal").unwrap_or_default());
            sha1 = FORGE_1_8_9_UNIVERSAL_SHA1.to_string();
        }
        let jar = game_root.join("versions").join(id).join(format!("{id}.jar"));
        download_file(step, &url, &jar, &sha1)?;
    }
    Ok(())
}

fn is_legacy_forge_189(id: &str) -> bool {
    let lower = id.to_lowercase();
    lower.contains("1.8.9") && lower.contains("forge") && lower.contains("11.15.1.2318")
}

fn install_assets(step: &mut Step, game_root: &Path, asset_index: &Value) -> Result<(), String> {
    if !matches!(asset_index, Value::Object(m) if !m.is_empty()) {
        return Ok(());
    }
    let asset_id = jstr(&asset_index["id"]);
    let index_path = game_root.join("assets").join("indexes").join(format!("{asset_id}.json"));
    download_file(step, &jstr(&asset_index["url"]), &index_path, &jstr(&asset_index["sha1"]))?;
    let text = fs::read_to_string(&index_path).map_err(|e| format!("{}: {e}", index_path.display()))?;
    let root: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", index_path.display()))?;
    let empty = serde_json::Map::new();
    let objects = root["objects"].as_object().unwrap_or(&empty);
    let total = objects.len();
    // One job per distinct object, weighted by how many index entries name it (every entry is counted).
    // `entries` is every counted index entry in index order, as a job number.
    let mut jobs: Vec<Job> = vec![];
    let mut entries: Vec<usize> = vec![];
    let mut seen = std::collections::HashMap::<String, usize>::new();
    for (_, object) in objects {
        let hash = jstr(&object["hash"]);
        if hash.encode_utf16().count() < 2 {
            continue;
        }
        if let Some(&k) = seen.get(&hash) {
            jobs[k].weight += 1;
            entries.push(k);
            continue;
        }
        entries.push(jobs.len());
        let prefix: String = hash.chars().take(2).collect();
        let path = game_root.join("assets").join("objects").join(&prefix).join(&hash);
        seen.insert(hash.clone(), jobs.len());
        jobs.push(Job { url: format!("{ASSET_OBJECT_BASE}{prefix}/{hash}"), path, hash, weight: 1 });
    }
    let workers = step.workers.min(jobs.len()).max(1);
    let done = if workers == 1 {
        // A duplicate entry is a second (verified, so silent) pass at its own position.
        let mut i = 0usize;
        for &k in &entries {
            let job = &jobs[k];
            download_file(step, &job.url, &job.path, &job.hash)?;
            i += 1;
            if i % 500 == 0 {
                (step.log)(format!("Assets installed: {i}/{total}"));
            }
        }
        i
    } else {
        parallel_assets(step, &jobs, total, workers)?
    };
    (step.log)(format!("Assets ready: {done}."));
    Ok(())
}

struct Job {
    url: String,
    path: PathBuf,
    hash: String,
    weight: usize,
}

enum Msg {
    Log(String),
    Failed(usize, String),
}

/// The asset loop on `workers` threads. Lines reach `step.log` on this thread, in completion order.
fn parallel_assets(step: &mut Step, jobs: &[Job], total: usize, workers: usize) -> Result<usize, String> {
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let mut failures: Vec<(usize, String)> = vec![];
    let (tx, rx) = mpsc::channel::<Msg>();
    let client = step.client;
    let record = &step.verified;
    let log = &mut *step.log;
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let tx = tx.clone();
            let (next, done, stop) = (&next, &done, &stop);
            scope.spawn(move || loop {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let k = next.fetch_add(1, Ordering::Relaxed);
                let Some(job) = jobs.get(k) else { break };
                let mut send = |line: String| {
                    let _ = tx.send(Msg::Log(line));
                };
                match fetch(client, record, &mut send, &job.url, &job.path, &job.hash) {
                    Ok(()) => {
                        let after = done.fetch_add(job.weight, Ordering::Relaxed) + job.weight;
                        for m in (after - job.weight) / 500 + 1..=after / 500 {
                            send(format!("Assets installed: {}/{total}", m * 500));
                        }
                    }
                    Err(e) => {
                        stop.store(true, Ordering::Relaxed);
                        let _ = tx.send(Msg::Failed(k, e));
                        break;
                    }
                }
            });
        }
        drop(tx);
        for msg in rx {
            match msg {
                Msg::Log(line) => log(line),
                Msg::Failed(k, e) => failures.push((k, e)),
            }
        }
    });
    match failures.into_iter().min_by_key(|(k, _)| *k) {
        Some((_, e)) => Err(e),
        None => Ok(done.into_inner()),
    }
}

fn install_libraries(step: &mut Step, game_root: &Path, libraries: &[Value]) -> Result<(), String> {
    for lib in libraries {
        if !library_allowed(lib) {
            continue;
        }
        for native in [false, true] {
            if let Some(a) = resolve_library_artifact(lib, native)? {
                let target = resolve_rel(&game_root.join("libraries"), &a.path);
                download_file(step, &a.url, &target, &a.sha1)?;
            }
        }
    }
    Ok(())
}

#[derive(Debug, PartialEq)]
struct Artifact {
    path: String,
    url: String,
    sha1: String,
}

fn non_empty_map(v: &Value) -> bool {
    matches!(v, Value::Object(m) if !m.is_empty())
}

/// `resolveLibraryArtifact`. Err = `MavenCoordinates.artifactPath`'s IllegalArgumentException.
fn resolve_library_artifact(lib: &Value, native: bool) -> Result<Option<Artifact>, String> {
    let downloads = &lib["downloads"];
    let triple = |m: &Value| Artifact { path: jstr(&m["path"]), url: jstr(&m["url"]), sha1: jstr(&m["sha1"]) };
    let name = jstr(&lib["name"]);
    let maven = |classifier: &str| maven_path(&name, classifier).ok_or_else(|| format!("Invalid Maven coordinate: {name}"));
    if native {
        let key = native_classifier(lib);
        let classifier = &downloads["classifiers"][key.as_str()];
        if non_empty_map(classifier) {
            return Ok(Some(triple(classifier)));
        }
        if !key.trim().is_empty() && !name.trim().is_empty() {
            let path = maven(&key.replace("${arch}", ARCH))?;
            return Ok(Some(Artifact { url: format!("{}{path}", library_base(lib)), path, sha1: String::new() }));
        }
        return Ok(None);
    }
    if non_empty_map(&downloads["artifact"]) {
        return Ok(Some(triple(&downloads["artifact"])));
    }
    if non_empty_map(&lib["natives"]) || non_empty_map(&downloads["classifiers"]) {
        return Ok(None);
    }
    if name.trim().is_empty() {
        return Ok(None);
    }
    let path = maven(if name.starts_with("net.minecraftforge:forge:") { "universal" } else { "" })?;
    // A Fabric-style entry carries its hash at the top level ("sha1" beside "name"/"url"); it used to be dropped,
    // so those jars were never checked Blank where the entry has none, as before.
    Ok(Some(Artifact { url: format!("{}{path}", library_base(lib)), path, sha1: jstr(&lib["sha1"]) }))
}

fn native_classifier(lib: &Value) -> String {
    let value = jstr(&lib["natives"][OS_NAME]);
    if value.trim().is_empty() {
        return String::new();
    }
    value.replace("${arch}", ARCH)
}

fn library_base(lib: &Value) -> String {
    let url = jstr(&lib["url"]);
    if url.trim().is_empty() {
        return if jstr(&lib["name"]).starts_with("net.minecraftforge:") { FORGE_LIBRARY_BASE } else { DEFAULT_LIBRARY_BASE }.to_string();
    }
    if url.ends_with('/') {
        url
    } else {
        url + "/"
    }
}

/// `Path.resolve(rel)` on Windows: '/' is a separator too.
fn resolve_rel(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for part in rel.split(['/', '\\']).filter(|p| !p.is_empty()) {
        out.push(part);
    }
    out
}

fn has_text(s: &str) -> bool {
    !s.trim().is_empty()
}

fn download_file(step: &mut Step, url: &str, target: &Path, sha1: &str) -> Result<(), String> {
    fetch(step.client, &step.verified, &mut *step.log, url, target, sha1)
}

/// One download with no verified-files record (the modpack step's manifest URL entries, `prepare.rs`):
/// retries, `.part`, SHA-1 check, replacing rename.
pub fn download_plain(client: &Client, log: &mut dyn FnMut(String), url: &str, target: &Path, sha1: &str) -> Result<(), String> {
    fetch(client, &Mutex::new(None), log, url, target, sha1)
}

fn remember(record: &Record, target: &Path, sha1: &str) {
    if let Some(v) = record.lock().unwrap_or_else(|p| p.into_inner()).as_deref_mut() {
        v.remember(target, sha1);
    }
}

/// `DownloadUtils.downloadFile(url, target, sha1, progress, verified)`. The record is locked only to read or
/// write a row, never across a hash or a fetch.
fn fetch(client: &Client, record: &Record, log: &mut dyn FnMut(String), url: &str, target: &Path, sha1: &str) -> Result<(), String> {
    let target = normalize(target);
    if has_text(sha1) {
        if let Some(v) = record.lock().unwrap_or_else(|p| p.into_inner()).as_deref() {
            if v.known(&target, sha1) {
                return Ok(());
            }
        }
    }
    let exists = target.exists();
    if exists && has_text(sha1) && crate::jjson::java_eq_ignore_case(sha1, &sha1_file(&target)?) {
        remember(record, &target, sha1);
        return Ok(());
    }
    if exists && !has_text(sha1) {
        return Ok(());
    }
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    if crate::seed::try_copy(&target, sha1, log) {
        if has_text(sha1) {
            remember(record, &target, sha1);
        }
        return Ok(());
    }
    log(format!("Downloading {name}..."));
    let temp = target.with_file_name(format!("{name}.part"));
    client.download_to(url, &temp)?;
    if has_text(sha1) {
        let actual = sha1_file(&temp)?;
        if !crate::jjson::java_eq_ignore_case(sha1, &actual) {
            let _ = fs::remove_file(&temp);
            return Err(format!("SHA-1 mismatch for {name}. expected={sha1} actual={actual}"));
        }
    }
    fs::rename(&temp, &target).map_err(|e| format!("{}: {e}", target.display()))?;
    if has_text(sha1) {
        remember(record, &target, sha1);
    }
    Ok(())
}

/// `Path.normalize`: drop `.`, fold `..` lexically (the record is keyed by the normalized path).
fn normalize(p: &Path) -> PathBuf {
    let mut out: Vec<Component> = vec![];
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match out.last() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir) | Some(Component::Prefix(_)) => {}
                _ => out.push(c),
            },
            other => out.push(other),
        }
    }
    out.iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn library_artifacts_follow_java() {
        // Mojang-style artifact.
        let lib = json!({"name":"a:b:1","downloads":{"artifact":{"path":"a/b/1/b-1.jar","url":"https://x/a/b/1/b-1.jar","sha1":"aa"}}});
        assert_eq!(resolve_library_artifact(&lib, false).unwrap().unwrap().sha1, "aa");
        assert_eq!(resolve_library_artifact(&lib, true).unwrap(), None);
        // Natives only: no base jar (the jinput-platform 404), synthetic native from the natives map.
        let lib = json!({"name":"net.java.jinput:jinput-platform:2.0.5","natives":{"windows":"natives-windows-${arch}","linux":"natives-linux","osx":"natives-osx"}});
        assert_eq!(resolve_library_artifact(&lib, false).unwrap(), None);
        let n = resolve_library_artifact(&lib, true).unwrap().unwrap();
        let classifier = if cfg!(windows) {
            "natives-windows-64"
        } else if cfg!(target_os = "macos") {
            "natives-osx"
        } else {
            "natives-linux"
        };
        assert_eq!(n.path, format!("net/java/jinput/jinput-platform/2.0.5/jinput-platform-2.0.5-{classifier}.jar"));
        assert_eq!(n.url, format!("{DEFAULT_LIBRARY_BASE}{}", n.path));
        // Forge: universal classifier, Forge maven, own url gets a trailing slash.
        let lib = json!({"name":"net.minecraftforge:forge:1.8.9-11.15.1.2318-1.8.9"});
        let a = resolve_library_artifact(&lib, false).unwrap().unwrap();
        assert!(a.url.starts_with(FORGE_LIBRARY_BASE) && a.path.ends_with("-universal.jar"));
        let lib = json!({"name":"org.ow2.asm:asm:9.6","url":"https://maven.fabricmc.net"});
        assert!(resolve_library_artifact(&lib, false).unwrap().unwrap().url.starts_with("https://maven.fabricmc.net/org/"));
        // A bad coordinate is an error.
        let lib = json!({"name":"broken"});
        assert_eq!(resolve_library_artifact(&lib, false).unwrap_err(), "Invalid Maven coordinate: broken");
        // Classifier entry present.
        let lib = json!({"name":"o:l:3","natives":{"windows":"natives-windows","linux":"natives-linux","osx":"natives-osx"},
            "downloads":{"classifiers":{"natives-windows":{"path":"p.jar","url":"u","sha1":"s"},"natives-linux":{"path":"p.jar","url":"u","sha1":"s"},"natives-osx":{"path":"p.jar","url":"u","sha1":"s"}}}});
        assert_eq!(resolve_library_artifact(&lib, true).unwrap().unwrap().path, "p.jar");
        assert_eq!(resolve_library_artifact(&lib, false).unwrap(), None);
    }

    #[test]
    fn legacy_forge_jar_id() {
        assert!(is_legacy_forge_189("1.8.9-forge1.8.9-11.15.1.2318-1.8.9"));
        assert!(!is_legacy_forge_189("1.12.2-forge1.12.2-14.23.5.2847"));
        assert_eq!(
            maven_path(FORGE_1_8_9_COORDINATE, "universal").unwrap(),
            "net/minecraftforge/forge/1.8.9-11.15.1.2318-1.8.9/forge-1.8.9-11.15.1.2318-1.8.9-universal.jar"
        );
    }

    /// SOUR_PARITY_FILES = cases.json `[{dataDir, version, fullCheck, out}]`; skipped when unset.
    #[test]
    fn parity_gamefiles() {
        let Ok(cases) = std::env::var("SOUR_PARITY_FILES") else { return };
        let cases: Vec<Value> = serde_json::from_str(&fs::read_to_string(cases).unwrap()).unwrap();
        for case in &cases {
            let data = PathBuf::from(case["dataDir"].as_str().unwrap());
            let ask = json!({
                "cmd": "game.files",
                "gameRoot": data.join("minecraft").to_string_lossy(),
                "versionId": case["version"],
                "fullCheck": case["fullCheck"].as_bool().unwrap_or(false),
                "verifiedStore": data.join("cache").join("verified-files.tsv").to_string_lossy(),
            });
            let mut log = vec![];
            let answer = match handle_ask(&ask, &mut |l| log.push(l)) {
                Ok(error) => json!({ "log": log, "error": error.unwrap_or_default() }),
                Err(e) => json!({ "declined": e }),
            };
            let out = Path::new(case["out"].as_str().unwrap());
            fs::create_dir_all(out).unwrap();
            fs::write(out.join("answer.json"), serde_json::to_string_pretty(&answer).unwrap()).unwrap();
        }
        println!("PARITY ok");
    }

    #[test]
    fn resolve_rel_splits_like_windows_path() {
        let base = std::env::temp_dir().join("g").join("libraries");
        let p = resolve_rel(&base, "a/b//c.jar");
        assert_eq!(p, base.join("a").join("b").join("c.jar"));
    }
}
