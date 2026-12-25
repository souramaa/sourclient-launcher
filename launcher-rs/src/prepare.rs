//! The smaller steps the install pass runs before a launch (`game.prepare`):
//!
//! - `modpack`: the bundled modpack's jars, OptiFine drop-ins, control files and
//!   `sourclient/modpack-info.txt`. A manifest entry with a `url` is downloaded here (retries, `.part`, SHA-1,
//!   `gamefiles::download_plain`); a failed download declines the step (no shipped manifest has one).
//! - `optifine` (Forge only): the modern-Forge removal, or the OptiFine fetch (consent and manifest URL from
//!   the launch facts; pinned SHA-1, optifine.net only, `<data>/optifine-cache/<version>/`, copied into
//!   `mods/`). Never declines, never fails the launch.
//! - `tidy`: the superseded-mod quarantine (third-party 1.8.9 jars Sour already does move to
//!   `sourclient/superseded-mods`) then the Gold cloak sheets (the 50 sheets the game's Catalogue reads from
//!   `<data>/cosmetics/gold-cloaks`).
//! - `links`: the shared `.minecraft` folders (shared.rs); `readme`: `sourclient-instance.txt`.
//!
//! Each step returns its progress lines, which the caller writes into the launch log.

use crate::jjson::{self, J};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The three profile fields these steps read (defaults applied).
pub struct Profile {
    pub modpack_id: String,
    pub mod_loader: String,
    pub game_version: String,
}

/// `game.prepare`: `{step, instance, dataDir, bundledRoot, profile:{modpackId, modLoader, gameVersion}}`.
/// Ok = the step is done and these are its log lines; Err = not done, and nothing was written.
pub fn handle_ask(ask: &Value) -> Result<Vec<String>, String> {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let instance = PathBuf::from(text(&ask["instance"]));
    if instance.as_os_str().is_empty() {
        return Err("no instance".into());
    }
    let profile = Profile {
        modpack_id: text(&ask["profile"]["modpackId"]),
        mod_loader: text(&ask["profile"]["modLoader"]),
        game_version: text(&ask["profile"]["gameVersion"]),
    };
    let started = std::time::Instant::now();
    let mut log = Vec::new();
    let step = ask["step"].as_str().unwrap_or("");
    let result = match step {
        "modpack" => bundled_modpack(&profile, &instance, Path::new(&text(&ask["bundledRoot"])), &mut log),
        "tidy" => {
            tidy(&profile, &instance, Path::new(&text(&ask["dataDir"])), &mut log);
            Ok(())
        }
        "links" => {
            let shared_root = text(&ask["sharedRoot"]);
            if shared_root.is_empty() {
                Err("no sharedRoot".to_string())
            } else {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
                log = crate::shared::ensure_all(&instance, Path::new(&shared_root), now);
                Ok(())
            }
        }
        "optifine" => {
            optifine(&profile, &instance, &text(&ask["dataDir"]), &ask["optifine"], &mut log);
            Ok(())
        }
        "readme" => {
            // What the instance is, for a person opening the folder. Plain \n.
            let body = format!(
                "Sour Client instance\nProfile: {}\nResolved version: {}\nLoader: {}\nModpack: {}\n",
                text(&ask["profileName"]), text(&ask["versionId"]), profile.mod_loader, profile.modpack_id
            );
            fs::create_dir_all(&instance)
                .and_then(|()| fs::write(instance.join("sourclient-instance.txt"), body))
                .map_err(|e| format!("sourclient-instance.txt: {e}"))
                .map(|()| log.push(format!("Instance prepared at {}.", text(&ask["instance"]))))
        }
        other => Err(format!("unknown step {other:?}")),
    };
    crate::slog!(
        "[prepare] {step} {}: {} in {} ms",
        instance.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        match &result { Ok(()) => format!("done, {} line(s)", log.len()), Err(e) => format!("declined ({e})") },
        started.elapsed().as_millis()
    );
    result.map(|()| log)
}

/// The "after OptiFine" pair: the superseded-mod quarantine, then the Gold cloak sheets.
pub fn tidy(profile: &Profile, instance: &Path, data_dir: &Path, log: &mut Vec<String>) {
    quarantine_superseded(profile, instance, log);
    if let Err(e) = gold_cloaks(data_dir) {
        log.push(format!("Gold cloaks unavailable this launch: {e}"));
    }
}

// ---------------------------------------------------------------------------------------------
// Bundled modpack

const BUILT_IN_MANIFESTS: &[(&str, &str)] = &[
    ("sour-forge-1.8.9", include_str!("../../src/main/resources/modpacks/sour-forge-1.8.9.json")),
    ("sour-vanilla-modern", include_str!("../../src/main/resources/modpacks/sour-vanilla-modern.json")),
];

struct Manifest {
    id: String,
    name: String,
    description: String,
    entries: Vec<Entry>,
}

struct Entry {
    id: String,
    file_name: String,
    url: String,
    sha1: String,
    note: String,
    enabled: bool,
    versions: Vec<String>,
    loaders: Vec<String>,
}

fn is_blocked(file_name: &str) -> bool {
    file_name.to_lowercase() == "item-transforms.jar"
}

/// The loader a bundled manifest names (no "any": that one only counts in `is_vanilla`).
fn pack_loader(loader: &str) -> &'static str {
    let lower = loader.to_lowercase();
    if lower.contains("neo") {
        "neoforge"
    } else if lower.contains("quilt") {
        "quilt"
    } else if lower.contains("fabric") {
        "fabric"
    } else if lower.contains("forge") {
        "forge"
    } else {
        "vanilla"
    }
}

/// No loader at all (an "any" loader is not vanilla).
fn is_vanilla(loader: &str) -> bool {
    let lower = loader.to_lowercase();
    !(lower.contains("neo") || lower.contains("quilt") || lower.contains("fabric") || lower.contains("forge") || lower.contains("any"))
}

pub fn bundled_modpack(profile: &Profile, instance: &Path, root: &Path, log: &mut Vec<String>) -> Result<(), String> {
    let id = profile.modpack_id.as_str();
    if jjson::java_blank(id) {
        return Ok(());
    }
    if is_vanilla(&profile.mod_loader) {
        log.push(format!("Vanilla profile: skipping bundled modpack {id}."));
        return Ok(());
    }
    let manifest = load_manifest(id, root)?;
    let loader = pack_loader(&profile.mod_loader);
    let io = |what: &str, e: std::io::Error| format!("{what}: {e}");
    let mods = instance.join("mods");
    fs::create_dir_all(&mods).map_err(|e| io("mods", e))?;
    for file in list(&mods).map_err(|e| io("mods", e))? {
        let name = file_name(&file);
        if file.is_file() && is_blocked(&name) {
            let _ = fs::remove_file(&file);
            log.push(format!("Removed blocked mod jar (crashes Forge / duplicate of SourClient): {name}"));
        }
    }
    let info = instance.join("sourclient");
    fs::create_dir_all(&info).map_err(|e| io("sourclient", e))?;
    fs::write(info.join("modpack-info.txt"), summary(profile, &manifest)).map_err(|e| io("modpack-info", e))?;

    // The bundled control files.
    let pack = root.join(id);
    let config = instance.join("config");
    fs::create_dir_all(&config).map_err(|e| io("config", e))?;
    for name in ["sourclient-ui.properties", "splash.properties"] {
        if pack.join(name).is_file() {
            fs::copy(pack.join(name), config.join(name)).map_err(|e| io(name, e))?;
            log.push(format!("Bundled config copied: {name}"));
        }
    }
    if pack.join("resources").is_dir() {
        copy_tree(&pack.join("resources"), &instance.join("resources")).map_err(|e| io("resources", e))?;
        log.push("Bundled resources copied: resources".into());
    }

    copy_jars(&pack.join("mods"), &mods, "Bundled mod copied: ", false, log).map_err(|e| io("bundled mods", e))?;
    if loader == "forge" || loader == "vanilla" {
        copy_jars(&pack.join("optifine"), &mods, "Bundled OptiFine copied: ", true, log).map_err(|e| io("optifine", e))?;
        let shared = root.join("shared").join("optifine").join(&profile.game_version);
        copy_jars(&shared, &mods, "Shared OptiFine copied: ", true, log).map_err(|e| io("shared optifine", e))?;
    }
    let mut client: Option<crate::http::Client> = None;
    for e in &manifest.entries {
        if !e.enabled {
            log.push(format!("Skipping disabled bundled entry: {}", e.id));
        } else if !matches_profile(e, profile) {
            log.push(format!(
                "Skipping incompatible bundled entry: {} for {} / {loader}",
                e.id, profile.game_version
            ));
        } else if !jjson::java_blank(&e.url) {
            if is_blocked(&e.file_name) {
                log.push(format!("Skipping blocked mod jar (crashes Forge / duplicate of SourClient): {}", e.file_name));
                continue;
            }
            // Download to mods/<fileName>, checked against sha1. A failure declines the step.
            let client = match &client {
                Some(c) => c,
                None => client.insert(crate::http::Client::new()?),
            };
            // The name is used as given (the manifest is ours: bundled-mods or built in).
            let target = mods.join(&e.file_name);
            crate::gamefiles::download_plain(client, &mut |line| log.push(line), &e.url, &target, &e.sha1)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------- optifine

/// The only OptiFine builds this launcher installs, by file name, with the SHA-1 we vouch for
/// (pinned; a manifest cannot change them).
const OPTIFINE_PINNED: [(&str, &str); 2] = [
    ("OptiFine_1.8.9_HD_U_M5.jar", "d362d58a28f5373b141b9e426e8e160638bfafcd"),
    ("OptiFine_1.12.2_HD_U_G5.jar", "ca3aea3a09ce215906c346fe190907fe0347b0c4"),
];

/// OptiFine on a Forge profile: on modern Forge an earlier `OptiFine_*.jar` is removed; otherwise the fetch,
/// with the consent flag and manifest URL from the ask (`optifine.accepted`, `optifine.manifestUrl`: the
/// `-Dsourclient.optifineManifest` override or `<backend>/optifine/<version>`).
/// Never fails the launch: every outcome is a log line.
fn optifine(profile: &Profile, instance: &Path, data_dir: &str, ask: &Value, log: &mut Vec<String>) {
    let version = &profile.game_version;
    if crate::coremods::is_modern_forge(version) {
        let Ok(entries) = list(&instance.join("mods")) else { return };
        for jar in entries {
            let name = file_name(&jar);
            // "OptiFine_*.jar", which on Windows ignores case.
            let lower = name.to_lowercase();
            let matched = if cfg!(windows) { lower.starts_with("optifine_") && lower.ends_with(".jar") } else { name.starts_with("OptiFine_") && name.ends_with(".jar") };
            if matched {
                match fs::remove_file(&jar) {
                    Ok(()) => log.push(format!("OptiFine is not used on {version}; removed {name}.")),
                    Err(e) => {
                        log.push(format!("Could not remove OptiFine from {version} instance: {}: {e}", jar.display()));
                        return;
                    }
                }
            }
        }
        return;
    }
    if ask["accepted"].as_bool() != Some(true) {
        return; // NEEDS_CONSENT: silent, the default state
    }
    let manifest_url = ask["manifestUrl"].as_str().unwrap_or("");
    if jjson::java_blank(manifest_url) {
        return; // NOT_CONFIGURED: silent too
    }
    // TURNED_OFF, before the network: the player switched it off in the mods page, so it must not come back.
    if let Some(name) = optifine_disabled(instance) {
        log.push(format!("OptiFine is turned off in this profile ({name}); leaving it off."));
        return;
    }
    let mut lines = vec![];
    let outcome = optifine_fetch(version, instance, data_dir, manifest_url, &mut lines);
    log.extend(lines);
    match outcome {
        Ok(message) => log.push(message),
        Err(message) => log.push(format!("{message} Launch continues without it.")),
    }
}

/// The fetch past consent: Ok("OptiFine <file> ready.") or Err(the FAILED message).
fn optifine_fetch(version: &str, instance: &Path, data_dir: &str, manifest_url: &str, log: &mut Vec<String>) -> Result<String, String> {
    let failed = |e: String| format!("OptiFine download failed: {e}");
    let cache = Path::new(data_dir).join("optifine-cache").join(optifine_safe(version));
    fs::create_dir_all(&cache).map_err(|e| failed(format!("{}: {e}", cache.display())))?;
    let client = crate::http::Client::new().map_err(failed)?;
    let text = client.get_text(manifest_url).map_err(failed)?;
    // jjson's error starts with an exception class name; it is stripped.
    let manifest = jjson::parse(&text).map_err(|e| failed(e.strip_prefix("java.lang.IllegalStateException: ").map(str::to_string).unwrap_or(e)))?;
    if !matches!(manifest, J::Map(_)) {
        return Err(failed("OptiFine manifest was not a JSON object".into()));
    }
    let field = |k: &str| jjson::java_trim(&jstring(manifest.get(k))).to_string();
    let (file, url, sha1) = (field("fileName"), field("url"), field("sha1"));
    if jjson::java_blank(&file) || jjson::java_blank(&url) {
        return Err("OptiFine manifest is missing a file name or URL.".into());
    }
    if jjson::java_blank(&sha1) {
        return Err("OptiFine manifest has no sha1; refusing to install an unverifiable jar.".into());
    }
    if let Some(refusal) = optifine_check(version, &file, &url, &sha1) {
        return Err(refusal);
    }
    // From here on the hash checked is OURS, never the manifest's.
    let sha1 = OPTIFINE_PINNED.iter().find(|(n, _)| *n == file).map(|(_, h)| h.to_string()).unwrap_or_default();
    let cached = cache.join(optifine_file_name(&file));
    let good = cached.is_file() && crate::http::sha1_file(&cached).map(|h| jjson::java_eq_ignore_case(&sha1, &h)).unwrap_or(false);
    if !good {
        log.push(format!("Fetching OptiFine for {version} (downloaded on this machine, not shipped)..."));
        let mut lines = vec![];
        let got = optifine_download(
            &url,
            |url| crate::gamefiles::download_plain(&client, &mut |line| lines.push(line), url, &cached, &sha1),
            || {
                let page = client.get_text(&format!("https://optifine.net/adloadx?f={file}")).ok()?;
                optifine_fresh_link(&page, &file).filter(|u| optifine_check(version, &file, u, &sha1).is_none())
            },
        );
        log.extend(lines);
        got.map_err(failed)?;
    }
    let mods = instance.join("mods");
    fs::create_dir_all(&mods).map_err(|e| failed(format!("{}: {e}", mods.display())))?;
    let name = file_name(&cached);
    fs::copy(&cached, mods.join(&name)).map_err(|e| failed(format!("{}: {e}", mods.join(&name).display())))?;
    Ok(format!("OptiFine {name} ready."))
}

/// Downloads the manifest's link, and once more with a new link from optifine.net when the first one had expired.
/// optifine.net answers an expired link with 200 and a line of text, so it shows up as a wrong checksum. The
/// manifest's link can be a few minutes old.
fn optifine_download(url: &str, mut download: impl FnMut(&str) -> Result<(), String>, fresh: impl FnOnce() -> Option<String>) -> Result<(), String> {
    let first = download(url);
    match &first {
        Err(e) if e.starts_with("SHA-1 mismatch") => match fresh() {
            Some(link) => download(&link),
            None => first,
        },
        _ => first,
    }
}

/// The download link on optifine.net's own page for `file`.
fn optifine_fresh_link(page: &str, file: &str) -> Option<String> {
    let rest = page.split_once(&format!("downloadx?f={file}&"))?.1;
    let rest = rest.strip_prefix("amp;").unwrap_or(rest).strip_prefix("x=")?;
    let token: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
    (!token.is_empty()).then(|| format!("https://optifine.net/downloadx?f={file}&x={token}"))
}

/// `OptiFineFetchService.disabledJar`: the OptiFine jar (any build) the mods page moved to `mods-disabled`.
fn optifine_disabled(instance: &Path) -> Option<String> {
    let mut names: Vec<String> = fs::read_dir(instance.join("mods-disabled")).ok()?.flatten().filter(|e| e.path().is_file()).map(|e| file_name(&e.path())).collect();
    // Sorted ignoring case on Windows, as its file names compare.
    if cfg!(windows) {
        names.sort_by_key(|n| n.to_lowercase());
    } else {
        names.sort();
    }
    names.into_iter().find(|n| {
        let lower = n.to_lowercase();
        (lower.starts_with("optifine_") || lower.starts_with("preview_optifine_")) && lower.ends_with(".jar")
    })
}

/// None, or why the manifest is refused.
fn optifine_check(version: &str, file: &str, url: &str, sha1: &str) -> Option<String> {
    let pinned = OPTIFINE_PINNED.iter().find(|(n, _)| *n == file).map(|(_, h)| *h);
    let Some(pinned) = pinned.filter(|_| file.starts_with(&format!("OptiFine_{version}_"))) else {
        return Some(format!(
            "Unknown OptiFine build {file} for {version}; this launcher only installs builds it knows. Update SourClient, or drop your own jar in the mods folder."
        ));
    };
    if !jjson::java_eq_ignore_case(pinned, sha1) {
        return Some(format!("OptiFine manifest checksum for {file} does not match the one this launcher trusts; refusing."));
    }
    // A space, a control character or one of these is not a URI at all.
    if url.chars().any(|c| c <= ' ' || "\"<>\\^`{|}".contains(c)) {
        return Some("OptiFine manifest URL is not valid; refusing.".into());
    }
    let (scheme, rest) = url.split_once("://").unwrap_or(("", ""));
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit_once('@').map(|(_, h)| h).unwrap_or(authority);
    let host = host_port.split(':').next().unwrap_or("").to_lowercase();
    if !scheme.eq_ignore_ascii_case("https") || !(host == "optifine.net" || host.ends_with(".optifine.net")) {
        return Some("OptiFine manifest points somewhere other than https://optifine.net; refusing.".into());
    }
    None
}

/// Anything but ASCII letters, digits, `.`, `_` and `-` becomes `_`.
fn optifine_safe(raw: &str) -> String {
    raw.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' }).collect()
}

/// The name only, no separators, a .jar or "OptiFine.jar".
fn optifine_file_name(raw: &str) -> String {
    let name = raw.replace('\\', "/");
    let name = optifine_safe(name.rsplit('/').next().unwrap_or(""));
    if jjson::java_blank(&name) || !name.to_lowercase().ends_with(".jar") { "OptiFine.jar".into() } else { name }
}

fn matches_profile(e: &Entry, profile: &Profile) -> bool {
    if !e.versions.is_empty() && !e.versions.iter().any(|v| *v == profile.game_version) {
        return false;
    }
    if e.loaders.is_empty() {
        return true;
    }
    let loader = pack_loader(&profile.mod_loader);
    e.loaders.iter().any(|l| pack_loader(l) == loader)
}

fn copy_jars(from: &Path, to: &Path, prefix: &str, optifine_only: bool, log: &mut Vec<String>) -> std::io::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(to)?;
    for source in list(from)? {
        if !source.is_file() {
            continue;
        }
        let name = file_name(&source);
        let lower = name.to_lowercase();
        if !lower.ends_with(".jar") {
            continue;
        }
        if is_blocked(&name) {
            log.push(format!("Skipping blocked mod jar (crashes Forge / duplicate of SourClient): {name}"));
            continue;
        }
        if optifine_only && !lower.contains("optifine") {
            continue;
        }
        fs::copy(&source, to.join(&name))?;
        log.push(format!("{prefix}{name}"));
    }
    Ok(())
}

/// Copies a folder if it exists: folders made, files replaced.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in list(from)? {
        let target = to.join(entry.file_name().unwrap_or_default());
        if entry.is_dir() {
            copy_tree(&entry, &target)?;
        } else {
            fs::copy(&entry, &target)?;
        }
    }
    Ok(())
}

fn load_manifest(id: &str, root: &Path) -> Result<Manifest, String> {
    let over = root.join(id).join("manifest.json");
    let text = if over.is_file() {
        fs::read_to_string(&over).map_err(|e| format!("manifest {}: {e}", over.display()))?
    } else if let Some((_, text)) = BUILT_IN_MANIFESTS.iter().find(|(k, _)| *k == id) {
        text.to_string()
    } else {
        return Ok(Manifest { id: id.into(), name: id.into(), description: "No built-in manifest found.".into(), entries: vec![] });
    };
    let root = jjson::parse(&text)?;
    let mut entries = Vec::new();
    if let Some(J::List(items)) = root.get("mods") {
        for item in items {
            let s = |k: &str| jstring(item.get(k));
            entries.push(Entry {
                id: s("id"),
                file_name: s("fileName"),
                url: s("url"),
                sha1: s("sha1"),
                note: s("note"),
                enabled: jbool(item.get("enabled"), true),
                versions: string_list(item.get("supportedVersions")),
                loaders: string_list(item.get("supportedLoaders")),
            });
        }
    }
    let or_id = |v: String| if jjson::java_blank(&v) { id.to_string() } else { v };
    Ok(Manifest {
        id: or_id(jstring(root.get("id"))),
        name: or_id(jstring(root.get("name"))),
        description: jstring(root.get("description")),
        entries,
    })
}

/// A value as text, null as "". Containers are not modelled (no manifest has one).
fn jstring(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::Str(s)) => s.clone(),
        Some(J::Bool(b)) => b.to_string(),
        Some(J::Long(l)) => l.to_string(),
        Some(J::Double(d)) => java_double(*d),
        Some(J::List(_)) | Some(J::Map(_)) => "[unmodelled]".into(),
    }
}

/// A number as text, `1.0` style, for the plain cases (integral and short decimals); good enough for a
/// manifest field.
fn java_double(d: f64) -> String {
    if d.is_nan() {
        "NaN".into()
    } else if d.is_infinite() {
        if d > 0.0 { "Infinity".into() } else { "-Infinity".into() }
    } else if d == d.trunc() && d.abs() < 1e7 {
        format!("{d:.1}")
    } else {
        d.to_string()
    }
}

/// A boolean, else `fallback`.
fn jbool(v: Option<&J>, fallback: bool) -> bool {
    match v {
        Some(J::Bool(b)) => *b,
        other => {
            let s = jstring(other);
            if jjson::java_blank(&s) { fallback } else { jjson::java_eq_ignore_case(&s, "true") }
        }
    }
}

fn string_list(v: Option<&J>) -> Vec<String> {
    match v {
        Some(J::List(items)) => items
            .iter()
            .map(|i| jjson::java_trim(&jstring(Some(i))).to_string())
            .filter(|t| !jjson::java_blank(t))
            .collect(),
        _ => vec![],
    }
}

fn summary(profile: &Profile, m: &Manifest) -> String {
    let mut b = String::new();
    b += "Sour Client modpack\n";
    b += &format!("ID: {}\nName: {}\nDescription: {}\n", m.id, m.name, m.description);
    b += &format!("Target version: {}\n", profile.game_version);
    b += &format!("Target loader: {}\n\n", pack_loader(&profile.mod_loader));
    b += "This launcher supports three legal bundle paths:\n";
    b += &format!("1. Put redistributable jars in ./bundled-mods/{}/mods\n", m.id);
    b += &format!(
        "2. Put verified download URLs + sha1 values in ./bundled-mods/{}/manifest.json or the built-in resource manifest\n",
        m.id
    );
    b += &format!(
        "3. Put locally obtained OptiFine jars in ./bundled-mods/{}/optifine or ./bundled-mods/shared/optifine/{}\n\n",
        m.id, profile.game_version
    );
    b += &format!("Entries in this manifest: {}\n", m.entries.len());
    for e in &m.entries {
        b += &format!("- {}{}", e.id, if e.enabled { " | enabled" } else { " | disabled" });
        if !e.versions.is_empty() {
            b += &format!(" | versions={}", e.versions.join(", "));
        }
        if !e.loaders.is_empty() {
            b += &format!(" | loaders={}", e.loaders.join(", "));
        }
        if !jjson::java_blank(&e.note) {
            b += &format!(" | {}", e.note);
        }
        b += "\n";
    }
    b
}

// ---------------------------------------------------------------------------------------------
// Superseded third-party mods

/// (filename contains, Sour module id, reason) - first match wins, in this order.
const RULES: &[(&str, &str, &str)] = &[
    ("custom-crosshair", "crosshair", "Use Mods → Crosshair."),
    ("crosshairmod", "crosshair", "Use Mods → Crosshair."),
    ("bettercrosshair", "crosshair", "Use Mods → Crosshair."),
    ("epiczoomer", "camera", "Use Mods → Camera → Zoom."),
    ("zoomer", "camera", "Use Mods → Camera → Zoom."),
    ("polynametag", "", "Duplicate nametag styling; configure under Sour Client Mods."),
    ("lunar-block-overlay", "block_overlay", "Use Mods → Block Overlay."),
    ("blockoverlay", "block_overlay", "Use Mods → Block Overlay."),
    ("block-overlay", "block_overlay", "Use Mods → Block Overlay."),
    ("perspectivemod", "camera", "Use Mods → Camera → Freelook."),
    ("perspective-mod", "camera", "Use Mods → Camera → Freelook."),
    ("toggle sneak", "toggle_sneak", "Use Mods → Toggle Sneak."),
    ("togglesneak", "toggle_sneak", "Use Mods → Toggle Sneak."),
    ("toggle sprint", "toggle_sprint", "Use Mods → Toggle Sprint."),
    ("togglesprint", "toggle_sprint", "Use Mods → Toggle Sprint."),
    ("armorstatus", "", "Duplicate HUD; configure overlays under Sour Client Mods / Edit HUD."),
    ("potionhud", "", "Duplicate HUD; configure under Sour Client Mods / Edit HUD."),
    ("directionhud", "waypoints", "Use Mods → Waypoints."),
    ("coordinates", "waypoints", "Use Mods → Waypoints."),
    ("damageindicator", "hit_color", "Use Mods → Hit Color."),
    ("motionblur", "motion_blur", "Use Mods → Motion Blur."),
    ("motion-blur", "motion_blur", "Use Mods → Motion Blur."),
    ("timechanger", "time_changer", "Use Mods → Time Changer."),
    ("time-changer", "time_changer", "Use Mods → Time Changer."),
    ("fullbright", "fullbright", "Use Mods → Fullbright."),
];

const SUPERSEDED_README: &str = "Sour Client moved these Forge jars here because the same features are built into the
Sour Client mod and controlled from the in-game Mods / Edit HUD screens.

To configure: launch Minecraft → Mods (or Right Shift → Edit HUD for HUD widgets).

If you intentionally need a third-party jar back, move it from this folder into mods/
and disable the matching Sour Client module to avoid duplicate behavior.
";

pub fn quarantine_superseded(profile: &Profile, instance: &Path, log: &mut Vec<String>) {
    if profile.game_version != "1.8.9" || !profile.mod_loader.to_lowercase().contains("forge") {
        return;
    }
    let mods = instance.join("mods");
    if !mods.is_dir() {
        return;
    }
    let dest = instance.join("sourclient").join("superseded-mods");
    let readme = dest.join("README.txt");
    if let Err(e) = fs::create_dir_all(&dest).and_then(|_| if readme.exists() { Ok(()) } else { fs::write(&readme, SUPERSEDED_README) }) {
        log.push(format!("Could not create superseded-mods folder: {e}"));
        return;
    }
    let jars: Vec<PathBuf> = match list(&mods) {
        Ok(all) => all.into_iter().filter(|p| p.is_file() && file_name(p).to_lowercase().ends_with(".jar")).collect(),
        Err(e) => {
            log.push(format!("Could not scan mods folder: {e}"));
            return;
        }
    };
    for jar in jars {
        let name = file_name(&jar);
        let lower = name.to_lowercase();
        if lower.contains("sourclient") {
            continue;
        }
        let Some((_, module, reason)) = RULES.iter().find(|(needle, _, _)| lower.contains(needle)) else {
            continue;
        };
        let target = unique_target(&dest, &name);
        match fs::rename(&jar, &target) {
            Ok(()) => {
                let by = if module.is_empty() { "Sour Client".to_string() } else { format!("Sour Client module '{module}'") };
                log.push(format!(
                    "Superseded external mod ({by}): moved {name} -> sourclient/superseded-mods/{} — {reason}",
                    file_name(&target)
                ));
            }
            Err(e) => log.push(format!("Could not move superseded jar {name}: {e}")),
        }
    }
}

fn unique_target(dest: &Path, name: &str) -> PathBuf {
    let candidate = dest.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (base, ext) = match name.rfind('.') {
        Some(dot) if dot > 0 => (&name[..dot], &name[dot..]),
        _ => (name, ""),
    };
    (1..).map(|i| dest.join(format!("{base}-{i}{ext}"))).find(|p| !p.exists()).unwrap()
}

// ---------------------------------------------------------------------------------------------
// Gold cloak sheets

macro_rules! sheets {
    ($($design:literal / $colour:literal),* $(,)?) => {
        &[$(
            sheets!(@one $design, $colour, "solid"),
            sheets!(@one $design, $colour, "wrap"),
        )*]
    };
    (@one $design:literal, $colour:literal, $edge:literal) => {
        (
            concat!($design, "-", $colour, "-", $edge, ".png"),
            include_bytes!(concat!("../../src/main/resources/gold-cloaks/", $design, "-", $colour, "-", $edge, ".png")) as &[u8],
        )
    };
}

/// DESIGNS x COLOURS, then the role designs with their one colour, both edges each.
const GOLD_SHEETS: &[(&str, &[u8])] = sheets![
    "minimal" / "gold", "minimal" / "rose", "minimal" / "platinum", "minimal" / "zest", "minimal" / "beta", "minimal" / "developer",
    "classic" / "gold", "classic" / "rose", "classic" / "platinum", "classic" / "zest", "classic" / "beta", "classic" / "developer",
    "medallion" / "gold", "medallion" / "rose", "medallion" / "platinum", "medallion" / "zest", "medallion" / "beta", "medallion" / "developer",
    "prism" / "gold", "prism" / "rose", "prism" / "platinum", "prism" / "zest", "prism" / "beta", "prism" / "developer",
    "tester" / "beta",
];

static GOLD_LOCK: Mutex<()> = Mutex::new(());

/// Write any sheet that is missing or the wrong SIZE (the only check - same size, different bytes stays).
pub fn gold_cloaks(data_dir: &Path) -> Result<(), String> {
    let _guard = GOLD_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let dir = data_dir.join("cosmetics").join("gold-cloaks");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, bytes) in GOLD_SHEETS {
        let target = dir.join(name);
        if target.is_file() && fs::metadata(&target).map(|m| m.len() == bytes.len() as u64).unwrap_or(false) {
            continue;
        }
        let tmp = dir.join(format!("{name}.tmp"));
        fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, &target)).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------

/// Every entry, directory order.
fn list(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    fs::read_dir(dir)?.map(|e| e.map(|e| e.path())).collect()
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gold_sheet_is_embedded_once() {
        assert_eq!(GOLD_SHEETS.len(), 50);
        let mut names: Vec<_> = GOLD_SHEETS.iter().map(|(n, _)| *n).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 50);
        assert!(GOLD_SHEETS.iter().all(|(_, b)| b.starts_with(b"\x89PNG")));
    }

    #[test]
    fn loaders_and_targets_match_java() {
        assert_eq!(pack_loader("NeoForge"), "neoforge");
        assert_eq!(pack_loader("Any"), "vanilla");
        assert!(!is_vanilla("Any"));
        assert!(is_vanilla("Vanilla"));
        let t = std::env::temp_dir().join(format!("sour-prepare-{}", std::process::id()));
        let _ = fs::create_dir_all(&t);
        fs::write(t.join("a.jar"), b"x").unwrap();
        fs::write(t.join("a-1.jar"), b"x").unwrap();
        assert_eq!(file_name(&unique_target(&t, "a.jar")), "a-2.jar");
        assert_eq!(file_name(&unique_target(&t, ".jar")), ".jar");
        let _ = fs::remove_dir_all(&t);
    }

    /// OptiFine switched off in the mods page stays off: nothing is fetched (the manifest port is dead, so a fetch
    /// would log a failure) and nothing lands in `mods`. Switched back on, the step fetches again.
    #[test]
    fn optifine_turned_off_is_not_copied_back() {
        let t = std::env::temp_dir().join(format!("sour-prepare-ofoff-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        let instance = t.join("instance");
        fs::create_dir_all(instance.join("mods")).unwrap();
        fs::create_dir_all(instance.join("mods-disabled")).unwrap();
        let profile = Profile { modpack_id: String::new(), mod_loader: "Forge".into(), game_version: "1.8.9".into() };
        let ask = serde_json::json!({ "accepted": true, "manifestUrl": "http://127.0.0.1:9/none" });
        let run = || {
            let mut log = vec![];
            optifine(&profile, &instance, &t.join("data").to_string_lossy(), &ask, &mut log);
            log
        };
        for name in ["OptiFine_1.8.9_HD_U_M5.jar", "optifine_1.8.9_hd_u_l5.JAR", "preview_OptiFine_1.8.9_HD_U_M6_pre2.jar"] {
            let off = instance.join("mods-disabled").join(name);
            fs::write(&off, b"x").unwrap();
            assert_eq!(run(), [format!("OptiFine is turned off in this profile ({name}); leaving it off.")]);
            assert_eq!(fs::read_dir(instance.join("mods")).unwrap().count(), 0);
            fs::remove_file(off).unwrap();
        }
        // Some other mod switched off says nothing about OptiFine: the fetch is tried.
        fs::write(instance.join("mods-disabled/NotOptiFine.jar"), b"x").unwrap();
        assert!(run().last().unwrap().starts_with("OptiFine download failed"));
        let _ = fs::remove_dir_all(&t);
    }
    /// An expired link (200 with text, so a wrong checksum) is asked for again once; anything else is not.
    #[test]
    fn optifine_expired_link_is_renewed_once() {
        let mismatch = || Err("SHA-1 mismatch for OptiFine.jar. expected=a actual=b".to_string());
        let run = |answers: Vec<Result<(), String>>, fresh: Option<&str>| {
            let (mut asked, mut answers) = (vec![], answers.into_iter());
            let got = optifine_download("old", |u| { asked.push(u.to_string()); answers.next().unwrap() }, || fresh.map(str::to_string));
            (got.is_ok(), asked.join(" "))
        };
        assert_eq!(run(vec![Ok(())], Some("new")), (true, "old".into()));
        assert_eq!(run(vec![mismatch(), Ok(())], Some("new")), (true, "old new".into()));
        assert_eq!(run(vec![mismatch(), mismatch()], Some("new")), (false, "old new".into()));
        assert_eq!(run(vec![mismatch()], None), (false, "old".into()));
        assert_eq!(run(vec![Err("no network".into())], Some("new")), (false, "old".into()));

        let file = "OptiFine_1.8.9_HD_U_M5.jar";
        let link = format!("https://optifine.net/downloadx?f={file}&x=3be0");
        assert_eq!(optifine_fresh_link(&format!("<a href='downloadx?f={file}&x=3be0' onclick='x()'>"), file), Some(link.clone()));
        assert_eq!(optifine_fresh_link(&format!("<a href=\"downloadx?f={file}&amp;x=3be0\">"), file), Some(link));
        assert_eq!(optifine_fresh_link("Request not found.", file), None);
        assert_eq!(optifine_fresh_link("<a href='downloadx?f=OptiFine_1.12.2_HD_U_G5.jar&x=3be0'>", file), None);
    }

    /// The real sites, with a manifest link that is already dead: `cargo test optifine_live -- --ignored --nocapture`.
    #[test]
    #[ignore = "asks optifine.net"]
    fn optifine_live_expired_link() {
        let t = std::env::temp_dir().join(format!("sour-prepare-oflive-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let manifest = format!("http://{}/", server.local_addr().unwrap());
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut s, _) = server.accept().unwrap();
            let _ = s.read(&mut [0; 2048]);
            let (file, sha1) = OPTIFINE_PINNED[0];
            let body = format!(r#"{{"fileName":"{file}","url":"https://optifine.net/downloadx?f={file}&x=00000000000000000000000000000000","sha1":"{sha1}"}}"#);
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        });
        let mut log = vec![];
        let got = optifine_fetch("1.8.9", &t.join("instance"), &t.join("data").to_string_lossy(), &manifest, &mut log);
        println!("{log:?} {got:?}");
        assert_eq!(got.unwrap(), "OptiFine OptiFine_1.8.9_HD_U_M5.jar ready.");
        assert!(t.join("instance/mods/OptiFine_1.8.9_HD_U_M5.jar").is_file());
        let _ = fs::remove_dir_all(&t);
    }


    /// Runs the cases in SOUR_PARITY_PREPARE=<cases.json>.
    #[test]
    fn parity_prepare() {
        let Ok(cases) = std::env::var("SOUR_PARITY_PREPARE") else { return };
        let cases: Vec<Value> = serde_json::from_str(&fs::read_to_string(cases).unwrap()).unwrap();
        for case in &cases {
            let out = Path::new(case["out"].as_str().unwrap());
            let result = handle_ask(case);
            let text = match result {
                Ok(lines) => lines.iter().map(|l| format!("{l}\n")).collect::<String>(),
                Err(e) => format!("DECLINED {e}\n"),
            };
            fs::write(out.join("prepare-log.txt"), text).unwrap();
        }
        println!("PARITY ok");
    }
}
