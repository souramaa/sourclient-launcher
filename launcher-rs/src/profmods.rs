//! The Profiles page's own mods list: adding, switching and removing mods, rescanning, and the
//! `profiles.mods` push.
//!
//! The folders are the ones modlocal.rs already reads: `<instance>/mods` (on) and `<instance>/mods-disabled`
//! (off), top level, `*.jar`, minus the managed jars named in `runtime-lock.json`. Every jar is opened for its
//! own metadata (fabric.mod.json, else META-INF/mods.toml, else mcmod.info, then the manifest's
//! Implementation-Title / -Version over whatever was found), duplicates and loader mismatches are worked out,
//! and the rows come disabled first, then warnings, then by name. After them the included mods the player may
//! switch: 1.21.11's perf mods
//! (`perf:<id>`) and 1.8.9's opt-in extras (`extra:<id>`), which are registry entries (`state.coreMods`), not
//! files in the folder.
//!
//! A scan creates `mods` and `mods-disabled` only; the shared-folder links are made by the launch path.

use crate::jjson::J;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::{AppHandle, Manager};

const PERF: &str = "perf:";
const EXTRA: &str = "extra:";
const BUILTIN: [&str; 10] = ["minecraft", "java", "forge", "fabricloader", "fabric-loader", "quilt_loader", "quilt-loader", "neoforge", "fml", "fabric"];

static GENERATION: AtomicU64 = AtomicU64::new(0);

pub async fn handle(app: &AppHandle, action: &str, r: &Value) -> Option<Result<String, String>> {
    if !crate::profiles::enabled() {
        return None;
    }
    let state = app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null);
    let ok = json!({ "ok": true }).to_string();
    Some(Ok(match action {
        "profiles.refreshMods" => {
            scan_later(app);
            ok
        }
        "profiles.addMods" => {
            let Some(profile) = active_profile(&state) else { return Some(Ok(json!({ "error": "No profile selected" }).to_string())) };
            let (a, data, name) = (app.clone(), text(&r["data"]), text(&r["name"]));
            let (instance, profile_name, loader) = (instance_of(&state, &profile), crate::profiles::profile_name(&profile), crate::profiles::profile_loader(&profile));
            std::thread::spawn(move || {
                let owner = crate::shots::owner(&a);
                let pick = || crate::appearance::pick_files(owner, &format!("Add mods to {profile_name}"), "Mods (jar)", "*.jar");
                let before = crate::java189::own_mods(&instance);
                if let Some(message) = add(&instance, &profile_name, &loader, &name, &data, &pick) {
                    a.state::<crate::PushQueue>().push(&a, json!({ "type": "toast", "message": message }));
                }
                // Adding a mod to a 1.8.9 profile moves it to Java 8 (old mods are built for it), even
                // one switched to Java 21 before. The page's dialog offers "Keep Java 21".
                let added = crate::java189::own_mods(&instance).iter().any(|m| !before.contains(m));
                let forced = added && crate::java189::applies(&profile) && crate::java189::chosen(&profile) == Some(true) && reset_java(&a, &profile);
                let mut current = profile.clone();
                if forced {
                    current["javaMajor"] = json!(0);
                }
                if added {
                    if let Some(notice) = crate::java189::moved_notice(&current, &instance, !before.is_empty() && !forced) {
                        a.state::<crate::PushQueue>().push(&a, notice);
                    }
                }
                scan_later(&a);
            });
            ok
        }
        "profiles.toggleMod" | "profiles.removeMod" => {
            let toggle = action == "profiles.toggleMod";
            let (reply, core_mods) = mutate(&state, r, toggle);
            let mut failed = None;
            if let Some(core_mods) = core_mods {
                failed = crate::actions::set_many(app, vec![(vec!["coreMods".to_string()], core_mods)]).await.err();
            }
            scan_later(app);
            match failed {
                Some(e) => return Some(Err(e)),
                None => reply.to_string(),
            }
        }
        _ => return None,
    }))
}

/// Scan off the action and push; a scan a newer one has overtaken pushes nothing.
pub fn scan_later(app: &AppHandle) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null);
        let (rows, error) = match active_profile(&state) {
            None => (Vec::new(), None),
            Some(profile) => match rows(&state, &profile, replay_offered()) {
                Ok(rows) => (rows, None),
                Err(e) => (Vec::new(), Some(format!("Could not read the mods folder: {e}"))),
            },
        };
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        let count = rows.len();
        let mut payload = json!({ "type": "profiles.mods", "mods": rows, "count": count });
        if let Some(error) = error {
            payload["error"] = json!(error);
        }
        app.state::<crate::PushQueue>().push(&app, payload);
    });
}

// ---- the list -------------------------------------------------------------------------------------

/// One jar in the mods list.
#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub file: String,
    pub path: String,
    pub enabled: bool,
    pub size: u64,
    pub name: String,
    pub mod_id: String,
    pub version: String,
    pub loader: String,
    pub requires: Vec<String>,
    pub warning: String,
    pub duplicate: bool,
}

/// Both folders, each jar inspected, warnings applied, sorted.
pub fn list(instance: &Path, profile_loader: &str) -> std::io::Result<Vec<Entry>> {
    let managed: HashSet<String> = crate::coremods::managed_runtime_files(instance).into_iter().collect();
    let mut entries = Vec::new();
    for (dir, enabled) in [("mods", true), ("mods-disabled", false)] {
        let dir = instance.join(dir);
        // A rename moved the instance away mid-scan: creating the folder would bring the old name back.
        if !std::fs::symlink_metadata(instance).map(|m| m.is_dir()).unwrap_or(false) {
            continue;
        }
        std::fs::create_dir_all(&dir)?;
        for e in std::fs::read_dir(&dir)?.flatten() {
            let path = e.path();
            let file = e.file_name().to_string_lossy().into_owned();
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            if !meta.is_file() || !file.to_lowercase().ends_with(".jar") || (enabled && managed.contains(&file)) {
                continue;
            }
            let mut entry = Entry { path: path.to_string_lossy().into_owned(), enabled, size: meta.len(), ..Entry::default() };
            entry.name = strip_jar(&file).to_string();
            entry.mod_id = entry.name.to_lowercase();
            entry.version = guess_version(&file);
            entry.file = file;
            inspect(&path, &mut entry);
            entries.push(entry);
        }
    }
    apply_warnings(&mut entries, profile_loader);
    // Disabled first, warnings first, then the name whatever the case.
    entries.sort_by(|a, b| a.enabled.cmp(&b.enabled).then(a.warning.is_empty().cmp(&b.warning.is_empty())).then_with(|| cmp_ci(&a.name, &b.name)));
    Ok(entries)
}

/// The `profiles.mods` rows: the folder, then the included mods this profile may switch.
pub fn rows(state: &Value, profile: &Value, replay: bool) -> std::io::Result<Vec<Value>> {
    let instance = instance_of(state, profile);
    let loader = crate::profiles::profile_loader(profile);
    let mut out: Vec<Value> = list(&instance, &loader)?
        .iter()
        .map(|e| {
            json!({
                "path": e.path, "name": e.name, "file": e.file, "size": size_text(e.size), "enabled": e.enabled,
                "version": e.version, "duplicate": e.duplicate, "mark": initials(&e.name),
            })
        })
        .collect();
    let left_out = crate::coremods::left_out_for_metal(state, &crate::profiles::profile_version(profile), &loader);
    for d in included(state, profile, replay) {
        let id = text(&d["id"]);
        if left_out.contains(&id) {
            continue; // Ciderlight keeps it out of the game, so it is not listed as installed
        }
        let (name, version) = (text(&d["displayName"]), text(&d["resolvedVersion"]));
        let perf = crate::registry::is_perf_id(&id);
        let shown = if !perf || version.chars().next().is_some_and(|c| c.is_ascii_digit()) { format!("v{version}") } else { version.clone() };
        out.push(json!({
            "path": format!("{}{id}", if perf { PERF } else { EXTRA }),
            "name": name,
            "file": format!("{shown} \u{b7} {} \u{b7} from Modrinth", licence_label(&text(&d["notes"]), perf)),
            "size": "",
            "enabled": d["enabled"].as_bool().unwrap_or(true),
            "version": version,
            "duplicate": false,
            "mark": initials(&name),
            "included": true,
            "tip": text(&d["description"]),
        }));
    }
    Ok(out)
}

/// The included mods a profile may switch: the perf mods on a Fabric 1.21.11 profile (never a library), the
/// extras on a Forge 1.8.9 one (only where ReplayMod is offered).
fn included<'a>(state: &'a Value, profile: &Value, replay: bool) -> Vec<&'a Value> {
    let game = crate::profiles::profile_version(profile);
    let loader = crate::profiles::normalize_loader(&crate::profiles::profile_loader(profile));
    let (perf, extra) = (game == "1.21.11" && loader == "fabric", game == "1.8.9" && loader == "forge" && replay);
    let perf_263 = game == "26.3" && loader == "fabric";
    state["coreMods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| {
            let id = d["id"].as_str().unwrap_or("");
            let library = d["priority"].as_i64() == Some(60) || d["displayName"].as_str().unwrap_or("").ends_with("(library)");
            (perf && id.starts_with("perf12111-") && !library) || (perf_263 && id.starts_with("perf263-") && !library) || (extra && id.starts_with("extra189-"))
        })
        .collect()
}

/// Replay Mod is offered to everyone.
fn replay_offered() -> bool {
    true
}

/// The licence out of a registry entry's notes ("Third-party, <licence>, downloaded ..."), shortened for the row.
pub fn licence_label(notes: &str, perf: bool) -> String {
    let mut raw = notes.strip_prefix("Third-party, ").and_then(|rest| rest.split(", ").next()).unwrap_or("").to_string();
    if perf {
        if let Some(rest) = raw.strip_prefix("LicenseRef-") {
            raw = rest.replace('-', " ").replace("Polyform", "PolyForm");
        }
    }
    raw.replace("-only", "").replace("-or-later", "+")
}

/// A file size as the row shows it.
pub fn size_text(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1.0 {
        format!("{mb:.1} MB")
    } else {
        format!("{} KB", crate::jjson::java_round(bytes as f64 / 1024.0).max(1))
    }
}

/// Two letters for the row's mark. Both words must start with a LETTER - mod file names are mostly
/// name-then-version, so a naive two-word initial gives "O1".
pub fn initials(name: &str) -> String {
    if crate::jjson::java_blank(name) {
        return "?".into();
    }
    let cleaned = crate::jjson::java_trim(name);
    let is_sep = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '_' | '-');
    let mut words: Vec<&str> = cleaned.split(is_sep).collect();
    // Runs of separators are one, and a leading empty word survives.
    let leading_empty = words.first().is_some_and(|w| w.is_empty());
    words.retain(|w| !w.is_empty());
    if !leading_empty && words.len() >= 2 {
        if let (Some(a), Some(b)) = (words[0].chars().next(), words[1].chars().next()) {
            if a.is_alphabetic() && b.is_alphabetic() {
                return format!("{a}{b}").to_uppercase();
            }
        }
    }
    String::from_utf16_lossy(&cleaned.encode_utf16().take(2).collect::<Vec<u16>>()).to_uppercase()
}

// ---- what a jar says it is ------------------------------------------------------------------------

/// Read a jar's own metadata into `entry`. A jar that cannot be opened or whose metadata does not parse keeps
/// what was already found.
fn inspect(path: &Path, entry: &mut Entry) {
    let Ok(file) = std::fs::File::open(path) else { return };
    let Ok(mut zip) = zip::ZipArchive::new(file) else { return };
    let mut read = |name: &str| -> Option<String> {
        let mut bytes = Vec::new();
        zip.by_name(name).ok()?.read_to_end(&mut bytes).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    };
    let parsed = if let Some(json) = read("fabric.mod.json") {
        fabric(&json, entry)
    } else if let Some(toml) = read("META-INF/mods.toml") {
        forge_toml(&toml, entry);
        true
    } else if let Some(json) = read("mcmod.info") {
        mcmod(&json, entry)
    } else {
        true
    };
    if parsed {
        if let Some(manifest) = read("META-INF/MANIFEST.MF") {
            let main = manifest_main(&manifest);
            entry.name = non_blank(main.get("implementation-title"), &entry.name);
            entry.version = non_blank(main.get("implementation-version"), &entry.version);
        }
    }
}

fn fabric(json: &str, entry: &mut Entry) -> bool {
    let Ok(root) = crate::jjson::parse(json) else { return false };
    entry.loader = "Fabric".into();
    entry.name = non_blank(jget(&root, "name").as_ref(), &entry.name);
    entry.mod_id = non_blank(jget(&root, "id").as_ref(), &entry.mod_id);
    entry.version = non_blank(jget(&root, "version").as_ref(), &entry.version);
    let mut deps: Vec<String> = root.get("depends").and_then(J::entries).into_iter().flatten().map(|(k, _)| k.clone()).filter(|k| real_dependency(k)).collect();
    deps.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    entry.requires = deps;
    true
}

fn forge_toml(text: &str, entry: &mut Entry) {
    entry.loader = "Forge".into();
    entry.mod_id = non_blank(toml_value(text, "modId", '"').as_ref(), &entry.mod_id);
    entry.name = non_blank(toml_value(text, "displayName", '"').as_ref(), &entry.name);
    entry.version = non_blank(toml_value(text, "version", '"').as_ref(), &entry.version);
    // \[\[dependencies\.[^]]+]]([\s\S]*?)(?=\n\[\[|\Z)
    let mut deps: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("[[dependencies.") {
        let after = &rest[at + "[[dependencies.".len()..];
        let Some(close) = after.find("]]").filter(|&c| c > 0 && !after[..c].contains(']')) else {
            rest = after;
            continue;
        };
        let body = &after[close + 2..];
        let end = body.find("\n[[").unwrap_or(body.len());
        let block = &body[..end];
        let id = toml_value(block, "modId", '"').unwrap_or_default();
        let mandatory = toml_bool(block, "mandatory");
        if !id.is_empty() && mandatory != Some(false) && real_dependency(&id) && !deps.contains(&id) {
            deps.push(id);
        }
        rest = &body[end..];
    }
    entry.requires = deps;
}

/// `(?m)^key\s*=\s*"([^"]+)"`, first match, trimmed.
fn toml_value(text: &str, key: &str, quote: char) -> Option<String> {
    line_starts(text).find_map(|line| {
        let rest = line.strip_prefix(key)?.trim_start().strip_prefix('=')?.trim_start().strip_prefix(quote)?;
        let end = rest.find(quote).filter(|&e| e > 0)?;
        Some(crate::jjson::java_trim(&rest[..end]).to_string())
    })
}

/// `(?m)^key\s*=\s*(true|false)`.
fn toml_bool(text: &str, key: &str) -> Option<bool> {
    line_starts(text).find_map(|line| {
        let rest = line.strip_prefix(key)?.trim_start().strip_prefix('=')?.trim_start();
        if rest.starts_with("true") {
            Some(true)
        } else if rest.starts_with("false") {
            Some(false)
        } else {
            None
        }
    })
}

/// The text from each line start to the END of the text (a value may run over lines, as the regex allows).
fn line_starts(text: &str) -> impl Iterator<Item = &str> {
    std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).map(move |i| &text[i..])
}

fn mcmod(json: &str, entry: &mut Entry) -> bool {
    let Ok(parsed) = crate::jjson::parse(json) else { return false };
    let root = match &parsed {
        J::List(list) if !list.is_empty() => &list[0],
        other => other,
    };
    entry.loader = "Forge".into();
    entry.mod_id = non_blank(jget(root, "modid").as_ref(), &entry.mod_id);
    entry.name = non_blank(jget(root, "name").as_ref(), &entry.name);
    entry.version = non_blank(jget(root, "version").as_ref(), &entry.version);
    // "required-after:Forge@[11.15,);required-after:x" as ONE string; a JSON array prints as "[...]" and
    // never starts with "required", so it names no dependency.
    let mut deps: Vec<String> = Vec::new();
    for part in root.get("dependencies").and_then(J::str).unwrap_or("").split(';') {
        let part = crate::jjson::java_trim(part);
        if !(part.starts_with("required") || part.starts_with("before:required")) {
            continue;
        }
        let Some(colon) = part.find(':').filter(|c| c + 1 < part.len()) else { continue };
        let tail = &part[colon + 1..];
        let dep = crate::jjson::java_trim(tail.split('@').next().unwrap_or("")).to_string();
        if real_dependency(&dep) && !deps.contains(&dep) {
            deps.push(dep);
        }
    }
    entry.requires = deps;
    true
}

/// None for absent/null, text for a string, a number or boolean printed as text.
fn jget(root: &J, key: &str) -> Option<String> {
    Some(match root.get(key)? {
        J::Str(s) => s.clone(),
        J::Bool(b) => b.to_string(),
        J::Long(l) => l.to_string(),
        J::Double(d) => crate::jjson::java_double(*d),
        other => crate::jjson::stringify(other),
    })
}

/// The manifest's main section, keys lower-cased (attribute names are case-insensitive); a line starting
/// with a space continues the one before.
fn manifest_main(text: &str) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut last: Option<String> = None;
    for line in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        if line.is_empty() {
            break;
        }
        if let Some(more) = line.strip_prefix(' ') {
            if let Some(key) = &last {
                out.entry(key.clone()).and_modify(|v| v.push_str(more));
            }
        } else if let Some((key, value)) = line.split_once(": ") {
            let key = key.to_lowercase();
            out.insert(key.clone(), value.to_string());
            last = Some(key);
        }
    }
    out
}

fn non_blank(preferred: Option<&String>, fallback: &str) -> String {
    match preferred {
        Some(p) if !crate::jjson::java_blank(p) => p.clone(),
        _ => fallback.to_string(),
    }
}

fn real_dependency(dep: &str) -> bool {
    !crate::jjson::java_blank(dep) && !BUILTIN.contains(&dep.to_lowercase().as_str())
}

fn strip_jar(file: &str) -> &str {
    if file.len() >= 4 && file.is_char_boundary(file.len() - 4) && file[file.len() - 4..].eq_ignore_ascii_case(".jar") { &file[..file.len() - 4] } else { file }
}

/// `(?i)(?:-|_)(\d+(?:\.\d+){1,4}(?:[-+._a-zA-Z0-9]*)?)\.jar$`: the FIRST place a version can start.
pub fn guess_version(file: &str) -> String {
    let stem = strip_jar(file);
    if stem.len() == file.len() {
        return String::new();
    }
    let bytes = stem.as_bytes();
    for start in 1..bytes.len() {
        if !(bytes[start - 1] == b'-' || bytes[start - 1] == b'_') {
            continue;
        }
        let mut i = start;
        let digits = |mut i: usize| {
            let from = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            (i > from).then_some(i)
        };
        let Some(after) = digits(i) else { continue };
        i = after;
        let mut groups = 0;
        while groups < 4 && i < bytes.len() && bytes[i] == b'.' {
            match digits(i + 1) {
                Some(after) => {
                    i = after;
                    groups += 1;
                }
                None => break,
            }
        }
        if groups == 0 {
            continue;
        }
        if bytes[i..].iter().all(|b| b.is_ascii_alphanumeric() || b"-+._".contains(b)) {
            return stem[start..].to_string();
        }
    }
    String::new()
}

/// The warnings: duplicates among the enabled, a loader that is not the profile's, dependencies not enabled.
fn apply_warnings(entries: &mut [Entry], profile_loader: &str) {
    let identity = |e: &Entry| if crate::jjson::java_blank(&e.mod_id) { strip_jar(&e.file).to_lowercase() } else { e.mod_id.to_lowercase() };
    let ids: Vec<String> = entries.iter().map(identity).collect();
    let enabled: HashSet<&String> = entries.iter().zip(&ids).filter(|(e, id)| e.enabled && !crate::jjson::java_blank(id)).map(|(_, id)| id).collect();
    let all: HashSet<&String> = ids.iter().filter(|id| !crate::jjson::java_blank(id)).collect();
    let mut counts: HashMap<&String, usize> = HashMap::new();
    for (e, id) in entries.iter().zip(&ids) {
        if e.enabled {
            *counts.entry(id).or_default() += 1;
        }
    }
    let verdicts: Vec<(bool, String)> = entries
        .iter()
        .zip(&ids)
        .map(|(e, id)| {
            let mut warnings = Vec::new();
            let duplicate = !crate::jjson::java_blank(id) && counts.get(id).copied().unwrap_or(0) > 1;
            if duplicate {
                warnings.push("Duplicate enabled mod".to_string());
            }
            if loader_mismatch(profile_loader, &e.loader) {
                warnings.push(format!("Loader mismatch: {} mod in {profile_loader} profile", e.loader));
            }
            let missing: Vec<String> = e
                .requires
                .iter()
                .filter(|dep| real_dependency(&dep.to_lowercase()) && !enabled.contains(&dep.to_lowercase()))
                .map(|dep| format!("{dep}{}", if all.contains(&dep.to_lowercase()) { " (present but disabled)" } else { "" }))
                .collect();
            if !missing.is_empty() && e.enabled {
                warnings.push(format!("Missing dependencies: {}", missing.join(", ")));
            }
            (duplicate, warnings.join(" | "))
        })
        .collect();
    for (e, (duplicate, warning)) in entries.iter_mut().zip(verdicts) {
        e.duplicate = duplicate;
        e.warning = warning;
    }
}

fn loader_mismatch(profile_loader: &str, mod_loader: &str) -> bool {
    if crate::jjson::java_blank(mod_loader) {
        return false;
    }
    let (profile, m) = (profile_loader.to_lowercase(), mod_loader.to_lowercase());
    if profile.contains("custom") || profile.contains("vanilla") {
        m.contains("fabric") || m.contains("forge") || m.contains("neo")
    } else if profile.contains("fabric") {
        m.contains("forge") || m.contains("neo")
    } else if profile.contains("forge") {
        m.contains("fabric") || m.contains("quilt")
    } else {
        false
    }
}

/// Case-insensitive order, char by char.
fn cmp_ci(a: &str, b: &str) -> std::cmp::Ordering {
    let fold = |c: char| c.to_uppercase().next().unwrap_or(c).to_lowercase().next().unwrap_or(c);
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    for (&x, &y) in a.iter().zip(&b) {
        if x != y && fold(x) != fold(y) {
            return fold(x).cmp(&fold(y));
        }
    }
    a.len().cmp(&b.len())
}

// ---- changing the folder --------------------------------------------------------------------------

/// What one jar is, read before it goes in: an error when it is not a mod jar at all (not a zip, or a zip with no
/// classes and no mod metadata), else a warning when its own metadata names another loader.
fn check_jar(path: &Path, profile_loader: &str) -> Result<Option<String>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let zip = zip::ZipArchive::new(file).map_err(|_| "it is not a mod jar (the file could not be opened as one)".to_string())?;
    let looks_like_mod = zip.file_names().any(|n| n.ends_with(".class") || n == "fabric.mod.json" || n == "mcmod.info" || n == "META-INF/mods.toml" || n == "quilt.mod.json");
    if !looks_like_mod {
        return Err("it is not a mod jar (there is no mod code inside)".to_string());
    }
    let mut entry = Entry::default();
    inspect(path, &mut entry);
    Ok(loader_mismatch(profile_loader, &entry.loader).then(|| format!("it is made for {}, and this profile uses {profile_loader}, so it will not load", entry.loader)))
}

/// A file name the mods folder can take: the last path part, `.jar`, no characters Windows refuses.
fn jar_name(raw: &str) -> Result<String, String> {
    let raw = if crate::jjson::java_blank(raw) { "mod.jar" } else { raw };
    let safe = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim().to_string();
    if !safe.to_lowercase().ends_with(".jar") {
        return Err(format!("Only .jar files go in the mods folder - {safe} isn't one"));
    }
    if safe.chars().any(|c| "<>:\"|?*".contains(c) || c < ' ') || safe.starts_with('.') {
        return Err(format!("Could not add that mod: illegal character in the file name {safe}"));
    }
    Ok(safe)
}

/// One jar into `mods`: through `<name>.part`, checked, then renamed over any older file of that name (a copy of
/// that mod switched off in `mods-disabled` is removed, or the game would get it twice once switched back on).
fn put_jar(mods: &Path, name: &str, write: &dyn Fn(&Path) -> std::io::Result<()>, profile_loader: &str) -> Result<Option<String>, String> {
    std::fs::create_dir_all(mods).map_err(|e| e.to_string())?;
    let part = mods.join(format!("{name}.part"));
    write(&part).map_err(|e| e.to_string())?;
    let warning = match check_jar(&part, profile_loader) {
        Ok(w) => w,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    replace_move(&part, &mods.join(name)).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            format!("{name} is in use - close the game and try again")
        } else {
            e.to_string()
        }
    })?;
    if let Some(disabled) = mods.parent().map(|i| i.join("mods-disabled").join(name)) {
        let _ = std::fs::remove_file(disabled);
    }
    Ok(warning)
}

/// `addMods`: one dropped file (`name` + base64 `data`) or whatever the picker returns, copied into `mods`.
/// The toast to show, if any. Every jar is opened first: a file that is not a mod jar is refused, and one made for
/// another loader goes in with a warning (the player may be about to change the profile's loader).
pub fn add(instance: &Path, profile_name: &str, profile_loader: &str, name: &str, data: &str, pick: &dyn Fn() -> Result<Vec<String>, String>) -> Option<String> {
    let mods = instance.join("mods");
    let fail = |name: &str, detail: String| Some(format!("Could not add {name}: {detail}"));
    if !crate::jjson::java_blank(data) {
        let safe = match jar_name(name) {
            Ok(safe) => safe,
            Err(message) => return Some(message),
        };
        use base64::Engine;
        let bytes = match base64::engine::general_purpose::STANDARD.decode(data) {
            Ok(bytes) => bytes,
            Err(e) => return fail(&safe, e.to_string()),
        };
        return Some(match put_jar(&mods, &safe, &|to| std::fs::write(to, &bytes), profile_loader) {
            Ok(None) => format!("Added {safe} to {profile_name}"),
            Ok(Some(warning)) => format!("Added {safe} to {profile_name}, but {warning}"),
            Err(e) => format!("Could not add {safe}: {e}"),
        });
    }
    let picked = match pick() {
        Ok(picked) => picked,
        Err(e) => return Some(format!("Could not add that mod: {e}")),
    };
    if picked.is_empty() {
        return None;
    }
    let (mut added, mut problems) = (Vec::new(), Vec::new());
    for file in &picked {
        let from = Path::new(file);
        let raw = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let safe = match jar_name(&raw) {
            Ok(safe) if from.is_file() => safe,
            Ok(safe) => {
                problems.push(format!("{safe} could not be found"));
                continue;
            }
            Err(message) => {
                problems.push(message);
                continue;
            }
        };
        match put_jar(&mods, &safe, &|to| std::fs::copy(from, to).map(|_| ()), profile_loader) {
            Ok(warning) => {
                if let Some(w) = warning {
                    problems.push(format!("{safe}: {w}"));
                }
                added.push(safe);
            }
            Err(e) => problems.push(format!("{safe}: {e}")),
        }
    }
    let head = match added.len() {
        0 => "No mods were added".to_string(),
        1 => format!("Added {} to {profile_name}", added[0]),
        n => format!("Added {n} mods to {profile_name}"),
    };
    Some(if problems.is_empty() { head } else { format!("{head}. {}", problems.join(". ")) })
}

/// Switch or remove a mod: the answer, and the new `coreMods` when an included mod was switched.
pub fn mutate(state: &Value, r: &Value, toggle: bool) -> (Value, Option<Value>) {
    let profile_id = text(&r["profileId"]);
    let profile = if crate::jjson::java_blank(&profile_id) {
        active_profile(state)
    } else {
        state["profiles"].as_array().and_then(|l| l.iter().find(|p| p["id"].as_str() == Some(profile_id.as_str())).cloned())
    };
    let path = text(&r["path"]);
    let Some(profile) = profile.filter(|_| !crate::jjson::java_blank(&path)) else { return (json!({ "error": "No mod selected" }), None) };
    for prefix in [PERF, EXTRA] {
        let Some(id) = path.strip_prefix(prefix) else { continue };
        // The row is looked up among every player row, whatever the profile.
        let any = json!({ "gameVersion": if prefix != PERF { "1.8.9" } else if id.starts_with("perf263-") { "26.3" } else { "1.21.11" }, "modLoader": if prefix == PERF { "Fabric" } else { "Forge" } });
        let offered = included(state, &any, replay_offered()).iter().any(|d| d["id"].as_str() == Some(id));
        if !toggle || !offered {
            let error = if toggle { "That included mod is no longer offered" } else { "Included mods can only be turned off" };
            return (json!({ "error": error }), None);
        }
        let mut core = state["coreMods"].clone();
        for d in core.as_array_mut().into_iter().flatten() {
            if d["id"].as_str() == Some(id) {
                d["enabled"] = json!(!d["enabled"].as_bool().unwrap_or(true));
            }
        }
        return (json!({ "ok": true }), Some(core));
    }
    let instance = instance_of(state, &profile);
    // A full path or a bare file name (the Installed row carries `file`, not a path).
    let bare = !path.contains('/') && !path.contains('\\');
    let found = [("mods", true), ("mods-disabled", false)].into_iter().find_map(|(dir, enabled)| {
        let managed: HashSet<String> = if enabled { crate::coremods::managed_runtime_files(&instance).into_iter().collect() } else { HashSet::new() };
        std::fs::read_dir(instance.join(dir)).ok()?.flatten().map(|e| e.path()).find_map(|p| {
            let file = p.file_name()?.to_string_lossy().into_owned();
            let hit = p.is_file() && file.to_lowercase().ends_with(".jar") && !managed.contains(&file) && if bare { file == path } else { p.to_string_lossy() == path };
            hit.then_some((p, enabled))
        })
    });
    let Some((file, enabled)) = found else { return (json!({ "error": "That mod is no longer in the folder" }), None) };
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let done = if toggle {
        let target = instance.join(if enabled { "mods-disabled" } else { "mods" });
        std::fs::create_dir_all(&target).and_then(|_| replace_move(&file, &target.join(&name))).map_err(|e| e.to_string())
    } else {
        match std::fs::remove_file(&file) {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Err(format!("\"{name}\" is in use \u{2014} close the game (and any window with the file open) and try again.")),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ if file.exists() => Err(format!("\"{name}\" could not be deleted; it is still in the folder.")),
            _ => Ok(()),
        }
    };
    match done {
        Ok(()) => (json!({ "ok": true }), None),
        Err(detail) => (json!({ "error": format!("{}{detail}", if toggle { "Could not change that mod: " } else { "Could not remove that mod: " }) }), None),
    }
}

/// Move a file, replacing what is at `to`.
fn replace_move(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() {
        std::fs::remove_file(to)?;
    }
    std::fs::rename(from, to).or_else(|_| std::fs::copy(from, to).and_then(|_| std::fs::remove_file(from)))
}

/// Back to the 1.8.9 default (`javaMajor` 0 = Java 8 while the profile has its own mods). True when it was saved.
fn reset_java(app: &AppHandle, profile: &Value) -> bool {
    let hub = app.state::<crate::state::StateHub>();
    let state = hub.get(&[]).unwrap_or(Value::Null);
    let mut profiles = state["profiles"].clone();
    let Some(id) = profile["id"].as_str() else { return false };
    let Some(p) = profiles.as_array_mut().and_then(|l| l.iter_mut().find(|p| p["id"].as_str() == Some(id))) else { return false };
    p["javaMajor"] = json!(0);
    hub.set(&["profiles"], profiles).is_ok()
}

// ---- plumbing -------------------------------------------------------------------------------------

fn active_profile(state: &Value) -> Option<Value> {
    let profiles = state["profiles"].as_array()?;
    let active = state["activeProfileId"].as_str().unwrap_or("");
    profiles.iter().find(|p| p["id"].as_str() == Some(active)).or(profiles.first()).cloned()
}

pub(crate) fn instance_of(state: &Value, profile: &Value) -> PathBuf {
    let data = crate::launch::jpath(state["settings"]["dataDirectory"].as_str().unwrap_or(""));
    Path::new(&data).join("instances").join(crate::launch::safe(&crate::profiles::profile_name(profile)))
}

fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn jar(dir: &Path, name: &str, files: &[(&str, &str)]) {
        std::fs::create_dir_all(dir).unwrap();
        let mut zip = zip::ZipWriter::new(std::fs::File::create(dir.join(name)).unwrap());
        for (entry, body) in files {
            zip.start_file(*entry, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sour-profmods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn state_for(data: &Path, loader: &str, version: &str) -> Value {
        json!({
            "settings": { "dataDirectory": data.to_string_lossy() },
            "activeProfileId": "p1",
            "profiles": [{ "id": "p1", "name": "Main", "gameVersion": version, "modLoader": loader }],
            "coreMods": [
                { "id": "sourclient-core-game-side", "displayName": "Sour Client", "priority": 100, "enabled": true },
                { "id": "perf12111-fabric-api", "displayName": "Fabric API (library)", "priority": 60, "enabled": true, "resolvedVersion": "0.1" },
                { "id": "perf12111-sodium", "displayName": "Sodium", "priority": 50, "enabled": true, "resolvedVersion": "mc1.21.11-0.8.0", "description": "Faster rendering.",
                  "notes": "Third-party, LicenseRef-Polyform-Shield-1.0.0, downloaded from Modrinth and SHA-512 pinned - see ModernPerfMods." },
                { "id": "perf12111-lithium", "displayName": "Lithium", "priority": 50, "enabled": false, "resolvedVersion": "0.21.0", "description": "Game logic.",
                  "notes": "Third-party, LGPL-3.0-only, downloaded from Modrinth and SHA-512 pinned - see ModernPerfMods." },
                { "id": "extra189-replaymod", "displayName": "ReplayMod", "priority": 50, "enabled": false, "resolvedVersion": "2.6.23", "description": "Record.",
                  "notes": "Third-party, GPL-3.0-or-later, downloaded from Modrinth and SHA-512 pinned, default off." },
            ],
        })
    }

    #[test]
    fn small_things_read_like_java() {
        assert_eq!(guess_version("OptiFine_1.8.9_HD_U_M5.jar"), "1.8.9_HD_U_M5");
        assert_eq!(guess_version("sodium-fabric-0.6.13+mc1.21.4.jar"), "0.6.13+mc1.21.4");
        assert_eq!(guess_version("mod-2.jar"), "", "one number is not a version");
        assert_eq!(guess_version("plain.jar"), "");
        assert_eq!(guess_version("name-1.2.zip"), "");
        assert_eq!(guess_version("a-1.2 beta.jar"), "", "a space ends it");
        assert_eq!(size_text(0), "");
        assert_eq!(size_text(100), "1 KB");
        assert_eq!(size_text(1536), "2 KB");
        assert_eq!(size_text(5 * 1024 * 1024 + 150_000), "5.1 MB");
        assert_eq!(initials("Sodium Extra"), "SE");
        assert_eq!(initials("OptiFine_1.8.9"), "OP");
        assert_eq!(initials("x"), "X");
        assert_eq!(initials("  "), "?");
        assert_eq!(initials("_lead word"), "_L");
        assert_eq!(licence_label("Third-party, LicenseRef-Polyform-Shield-1.0.0, downloaded", true), "PolyForm Shield 1.0.0");
        assert_eq!(licence_label("Third-party, LGPL-3.0-or-later, downloaded", true), "LGPL-3.0+");
        assert_eq!(licence_label("Third-party, GPL-3.0-only, downloaded", false), "GPL-3.0");
        assert_eq!(licence_label("something else", true), "");
        assert_eq!(cmp_ci("alpha", "Beta"), std::cmp::Ordering::Less);
        assert_eq!(cmp_ci("Zed", "apple"), std::cmp::Ordering::Greater);
    }

    #[test]
    fn jars_say_what_they_are_and_the_list_is_in_javas_order() {
        let data = temp("list");
        let state = state_for(&data, "Forge", "1.8.9");
        let inst = data.join("instances").join("Main");
        jar(&inst.join("mods"), "zeta-1.0.jar", &[("mcmod.info", r#"[{"modid":"zeta","name":"Zeta Mod","version":"1.0","dependencies":"required-after:Forge@[11,);required-after:libx"}]"#)]);
        jar(&inst.join("mods"), "zeta-copy.jar", &[("mcmod.info", r#"{"modid":"zeta","name":"Zeta Again","version":"1.1"}"#)]);
        jar(&inst.join("mods"), "fab-2.0.1.jar", &[("fabric.mod.json", r#"{"id":"fab","name":"Fab","version":"2.0.1","depends":{"fabricloader":">=0.15","minecraft":"*","zlib":"*","alib":"*"}}"#)]);
        jar(&inst.join("mods"), "toml-3.1.jar", &[("META-INF/mods.toml", "modLoader=\"javafml\"\n[[mods]]\nmodId = \"tomlmod\"\ndisplayName=\"Toml Mod\"\nversion=\"3.1\"\n[[dependencies.tomlmod]]\nmodId=\"forge\"\nmandatory=true\n[[dependencies.tomlmod]]\nmodId=\"optional\"\nmandatory=false\n[[dependencies.tomlmod]]\nmodId=\"needed\"\nmandatory=true\n")]);
        jar(&inst.join("mods"), "bare_4.5.jar", &[("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\r\nImplementation-Title: Bare Thing\r\nImplementation-Version: 4.5-fin\r\n al\r\n\r\nName: x\r\nImplementation-Title: wrong\r\n")]);
        jar(&inst.join("mods-disabled"), "off.jar", &[]);
        std::fs::write(inst.join("mods").join("broken.jar"), b"not a zip").unwrap();
        std::fs::write(inst.join("mods").join("readme.txt"), b"x").unwrap();
        std::fs::write(inst.join("mods").join("sourclient-core-game-side-SourClient-1.8.9.jar"), b"core").unwrap();
        std::fs::create_dir_all(inst.join("sourclient").join("core-mods")).unwrap();
        std::fs::write(inst.join("sourclient").join("core-mods").join("runtime-lock.json"), r#"{"runtimeFiles":["sourclient-core-game-side-SourClient-1.8.9.jar"]}"#).unwrap();

        let list = list(&inst, "Forge").unwrap();
        let by = |file: &str| list.iter().find(|e| e.file == file).unwrap();
        assert_eq!(list.len(), 7, "the managed jar and the text file are not listed");
        assert_eq!((by("zeta-1.0.jar").name.as_str(), by("zeta-1.0.jar").requires.clone(), by("zeta-1.0.jar").duplicate), ("Zeta Mod", vec!["libx".to_string()], true));
        assert!(by("zeta-copy.jar").duplicate);
        assert_eq!(by("zeta-1.0.jar").warning, "Duplicate enabled mod | Missing dependencies: libx");
        assert_eq!((by("fab-2.0.1.jar").name.as_str(), by("fab-2.0.1.jar").requires.clone()), ("Fab", vec!["alib".to_string(), "zlib".to_string()]));
        assert_eq!(by("fab-2.0.1.jar").warning, "Loader mismatch: Fabric mod in Forge profile | Missing dependencies: alib, zlib");
        assert_eq!((by("toml-3.1.jar").name.as_str(), by("toml-3.1.jar").mod_id.as_str(), by("toml-3.1.jar").requires.clone()), ("Toml Mod", "tomlmod", vec!["needed".to_string()]));
        assert_eq!((by("bare_4.5.jar").name.as_str(), by("bare_4.5.jar").version.as_str()), ("Bare Thing", "4.5-final"));
        assert_eq!((by("broken.jar").name.as_str(), by("broken.jar").version.as_str()), ("broken", ""));
        // Disabled first, then the ones with a warning, then by name whatever the case.
        let order: Vec<&str> = list.iter().map(|e| e.file.as_str()).collect();
        assert_eq!(order, ["off.jar", "fab-2.0.1.jar", "toml-3.1.jar", "zeta-copy.jar", "zeta-1.0.jar", "bare_4.5.jar", "broken.jar"]);

        let rows = rows(&state, &state["profiles"][0], false).unwrap();
        assert_eq!(rows.len(), 7, "no included rows without the dev switch");
        let keys: Vec<&String> = rows[0].as_object().unwrap().keys().collect();
        assert_eq!(keys, ["path", "name", "file", "size", "enabled", "version", "duplicate", "mark"]);
        assert_eq!(rows[0]["path"], inst.join("mods-disabled").join("off.jar").to_string_lossy().as_ref());
        let extra = super::rows(&state, &state["profiles"][0], true).unwrap();
        assert_eq!(extra.last().unwrap()["path"], "extra:extra189-replaymod");
        assert_eq!(extra.last().unwrap()["file"], "v2.6.23 \u{b7} GPL-3.0+ \u{b7} from Modrinth");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_fabric_1_21_11_profile_lists_the_perf_mods_and_can_switch_them() {
        let data = temp("perf");
        let state = state_for(&data, "Fabric", "1.21.11");
        std::fs::create_dir_all(data.join("instances").join("Main")).unwrap();
        let rows = rows(&state, &state["profiles"][0], true).unwrap();
        assert_eq!(rows.len(), 2, "never a library, never the core, never another version's extra");
        assert_eq!(
            rows[0].to_string(),
            "{\"path\":\"perf:perf12111-sodium\",\"name\":\"Sodium\",\"file\":\"mc1.21.11-0.8.0 \u{b7} PolyForm Shield 1.0.0 \u{b7} from Modrinth\",\"size\":\"\",\"enabled\":true,\"version\":\"mc1.21.11-0.8.0\",\"duplicate\":false,\"mark\":\"SO\",\"included\":true,\"tip\":\"Faster rendering.\"}"
        );
        assert_eq!(rows[1]["file"], "v0.21.0 \u{b7} LGPL-3.0 \u{b7} from Modrinth");
        let (reply, core) = mutate(&state, &json!({ "path": "perf:perf12111-lithium" }), true);
        assert_eq!(reply, json!({ "ok": true }));
        assert_eq!(core.unwrap()[3]["enabled"], true);
        assert_eq!(mutate(&state, &json!({ "path": "perf:perf12111-sodium" }), false).0, json!({ "error": "Included mods can only be turned off" }));
        assert_eq!(mutate(&state, &json!({ "path": "perf:perf12111-fabric-api" }), true).0, json!({ "error": "That included mod is no longer offered" }));
        assert_eq!(mutate(&state, &json!({ "path": "" }), true).0, json!({ "error": "No mod selected" }));
        assert_eq!(mutate(&state, &json!({ "path": "x.jar", "profileId": "nope" }), true).0, json!({ "error": "No mod selected" }));
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_26_3_profile_lists_what_goes_in_and_can_switch_it() {
        let data = temp("perf263");
        let mut state = state_for(&data, "Fabric", "26.3");
        std::fs::create_dir_all(data.join("instances").join("Main")).unwrap();
        let row = |id: &str, name: &str, deps: &[&str]| {
            json!({ "id": id, "displayName": name, "enabled": true, "priority": 50, "supportedMcVersions": ["26.3"], "loaderType": "fabric",
                "dependencies": deps, "resolvedVersion": "1.0", "notes": "Third-party, MIT, downloaded" })
        };
        state["coreMods"] = json!([row("perf263-sodium", "Sodium", &[]), row("perf263-iris", "Iris", &["perf263-sodium"]), row("perf263-lithium", "Lithium", &[])]);
        let paths = |state: &Value| -> Vec<String> {
            rows(state, &state["profiles"][0], true).unwrap().iter().map(|r| r["path"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(paths(&state), ["perf:perf263-sodium", "perf:perf263-iris", "perf:perf263-lithium"]);
        let (reply, core) = mutate(&state, &json!({ "path": "perf:perf263-lithium" }), true);
        assert_eq!(reply, json!({ "ok": true }));
        assert_eq!(core.unwrap()[2]["enabled"], false);
        // An Apple-chip Mac: Ciderlight goes in, Sodium and its family do not, so they are not listed.
        state["coreMods"].as_array_mut().unwrap().push(row("mac263-ciderlight", "Ciderlight", &[]));
        assert_eq!(paths(&state), ["perf:perf263-lithium"]);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn files_are_added_switched_and_removed() {
        let data = temp("files");
        let state = state_for(&data, "Forge", "1.8.9");
        let inst = data.join("instances").join("Main");
        use base64::Engine;
        let src = data.join("src");
        jar(&src, "cool.jar", &[("mcmod.info", r#"[{"modid":"cool","name":"Cool"}]"#), ("a/B.class", "x")]);
        let cool = std::fs::read(src.join("cool.jar")).unwrap();
        let b64 = base64::engine::general_purpose::STANDARD.encode(&cool);
        let none = || Ok(Vec::new());
        assert_eq!(add(&inst, "Main", "Forge", "C:\\fake\\Cool Mod.jar", &b64, &none).unwrap(), "Added Cool Mod.jar to Main");
        assert_eq!(std::fs::read(inst.join("mods").join("Cool Mod.jar")).unwrap(), cool);
        assert!(!inst.join("mods").join("Cool Mod.jar.part").exists());
        assert_eq!(add(&inst, "Main", "Forge", "notes.txt", &b64, &none).unwrap(), "Only .jar files go in the mods folder - notes.txt isn't one");
        assert!(add(&inst, "Main", "Forge", "x.jar", "!!!", &none).unwrap().starts_with("Could not add x.jar: "));
        let junk = base64::engine::general_purpose::STANDARD.encode(b"not a zip");
        assert!(add(&inst, "Main", "Forge", "junk.jar", &junk, &none).unwrap().contains("not a mod jar"));
        assert!(!inst.join("mods").join("junk.jar").exists() && !inst.join("mods").join("junk.jar.part").exists(), "a refused file leaves nothing");
        jar(&src, "fab.jar", &[("fabric.mod.json", r#"{"id":"fab","name":"Fab"}"#)]);
        let fab = base64::engine::general_purpose::STANDARD.encode(std::fs::read(src.join("fab.jar")).unwrap());
        assert!(add(&inst, "Main", "Forge", "fab.jar", &fab, &none).unwrap().contains("made for Fabric"), "another loader goes in with a warning");
        std::fs::remove_file(inst.join("mods").join("fab.jar")).unwrap();
        assert_eq!(add(&inst, "Main", "Forge", "", "", &none), None, "a cancelled picker says nothing");
        let picked = src.join("picked.jar");
        std::fs::copy(src.join("cool.jar"), &picked).unwrap();
        std::fs::write(src.join("bad.jar"), b"p").unwrap();
        let one = || Ok(vec![picked.to_string_lossy().into_owned()]);
        assert_eq!(add(&inst, "Main", "Forge", "", "", &one).unwrap(), "Added picked.jar to Main");
        assert!(inst.join("mods").join("picked.jar").is_file());
        let two = || Ok(vec![picked.to_string_lossy().into_owned(), src.join("bad.jar").to_string_lossy().into_owned()]);
        let said = add(&inst, "Main", "Forge", "", "", &two).unwrap();
        assert!(said.starts_with("Added picked.jar to Main. bad.jar: ") && said.contains("not a mod jar"), "{said}");
        // a switched-off copy of the same file goes, or switching it back on would load the mod twice
        std::fs::create_dir_all(inst.join("mods-disabled")).unwrap();
        std::fs::copy(&picked, inst.join("mods-disabled").join("picked.jar")).unwrap();
        add(&inst, "Main", "Forge", "", "", &one).unwrap();
        assert!(!inst.join("mods-disabled").join("picked.jar").exists());

        assert_eq!(mutate(&state, &json!({ "path": "Cool Mod.jar" }), true).0, json!({ "ok": true }));
        assert!(inst.join("mods-disabled").join("Cool Mod.jar").is_file() && !inst.join("mods").join("Cool Mod.jar").exists());
        let full = inst.join("mods-disabled").join("Cool Mod.jar").to_string_lossy().into_owned();
        assert_eq!(mutate(&state, &json!({ "path": full, "profileId": "p1" }), true).0, json!({ "ok": true }));
        assert!(inst.join("mods").join("Cool Mod.jar").is_file());
        assert_eq!(mutate(&state, &json!({ "path": "Cool Mod.jar" }), false).0, json!({ "ok": true }));
        assert!(!inst.join("mods").join("Cool Mod.jar").exists());
        assert_eq!(mutate(&state, &json!({ "path": "Cool Mod.jar" }), false).0, json!({ "error": "That mod is no longer in the folder" }));
        let _ = std::fs::remove_dir_all(&data);
    }
}
