//! The core mods every launch deploys into `mods/<ver>` (or flat `mods/` on Fabric and Forge 1.13+),
//! `runtime-lock.json`, `layer-report.txt`, the central `core-mods` folder and the `verified-mods.tsv` hash cache.
//!
//! The registry is seeded and validated by registry.rs (lfacts.rs builds the ask). The answer carries the
//! descriptor fields a deploy records (written back into state), the progress and mod-loader.log lines, and the
//! error a required core mod raises.
//!
//! **Downloads** go through `http.rs`: `artifact_url` (source then fallback, one GET each, no retry) and
//! `manifest_url` (the manifest's artifact/checksum/size keys, then the same direct download).
//! **Declined** only for a hash algorithm neither sha2 nor BCrypt serves here (SHA-256/512 via sha2; SHA-1, MD5,
//! SHA-384 via `http::Digest`) - decided before any write.

use crate::jjson::{self, J};
use serde_json::{json, Value};
use sha2::{Digest, Sha256, Sha512};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub struct Outcome {
    pub log: Vec<String>,
    pub mod_loader_log: Vec<String>,
    pub updates: Vec<Value>,
    pub error: Option<String>,
}

impl Outcome {
    pub fn to_json(&self) -> Value {
        json!({ "log": self.log, "modLoaderLog": self.mod_loader_log, "updates": self.updates,
                "error": self.error.clone().unwrap_or_default() })
    }
}

#[derive(Clone)]
struct Desc {
    id: String,
    display_name: String,
    enabled: bool,
    required: bool,
    source_type: String,
    source_url: String,
    fallback_url: String,
    bundled_path: String,
    versions: Vec<String>,
    loader_type: String,
    resolved_version: String,
    checksum: String,
    checksum_algorithm: String,
    file_size_bytes: i64,
    dependencies: Vec<String>,
    conflicts: Vec<String>,
    priority: i64,
}

impl Desc {
    fn from(v: &Value) -> Desc {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let list = |k: &str| -> Vec<String> {
            v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
        };
        Desc {
            id: s("id"),
            display_name: s("displayName"),
            enabled: v["enabled"].as_bool().unwrap_or(true),
            required: v["required"].as_bool().unwrap_or(true),
            source_type: s("sourceType"),
            source_url: s("sourceUrl"),
            fallback_url: s("fallbackUrl"),
            bundled_path: s("bundledPath"),
            versions: list("supportedMcVersions"),
            loader_type: s("loaderType"),
            resolved_version: s("resolvedVersion"),
            checksum: s("checksum"),
            checksum_algorithm: s("checksumAlgorithm"),
            file_size_bytes: v["fileSizeBytes"].as_i64().unwrap_or(0),
            dependencies: list("dependencies"),
            conflicts: list("conflicts"),
            priority: v["priority"].as_i64().unwrap_or(0),
        }
    }
    fn prefix(&self) -> String {
        format!("{} ({})", self.display_name, self.id)
    }
}

struct Profile {
    name: String,
    game_version: String,
    mod_loader: String,
    java_major: i64,
}

struct Artifact {
    cache: PathBuf,
    version: String,
    checksum: String,
    algorithm: String,
}

const EXTRA_PREFIX: &str = "extra189-";
/// The Replay Mod row (`registry::REPLAYMOD`).
const REPLAYMOD_ID: &str = "extra189-replaymod";
/// Left in `sourclient/core-mods/` while the launcher keeps Replay Mod out because the in-game module is off, so the
/// game still shows the Replay Mod row (SourReplayBridge.leftOutByLauncher) and it can be turned back on.
pub const REPLAY_OFF_MARKER: &str = "replay-module-off.txt";

/*
 * Turning Replay Mod off must fully disable it. The in-game switch alone only stops RECORDING
 * (SourReplayBridge.sync); a loaded Replay Mod still overrides three of Sour's render @Redirects, claims Q (its
 * quick mode, over hotbar 9) and offers to recover old recordings at start-up. So off means the jar is left out
 * of the next launch.
 */
/// Replay Mod is OFF by default: the jar loads only when the active profile's in-game switch in the instance's
/// `config/sourclient-client.properties` is stored as on. No file, no active profile or no key = off.
pub fn replay_module_off(instance: &Path) -> bool {
    fs::read_to_string(instance.join("config").join("sourclient-client.properties"))
        .map(|text| module_value_in(&text, "replay") != Some(true))
        .unwrap_or(true)
}

#[cfg(test)]
fn module_off_in(props: &str, module: &str) -> bool {
    module_value_in(props, module) == Some(false)
}

/// The active profile's stored on/off for `module`, if there is one.
fn module_value_in(props: &str, module: &str) -> Option<bool> {
    let mut active: Option<&str> = None;
    let mut values: HashMap<&str, &str> = HashMap::new();
    for line in props.lines() {
        let line = line.trim_start();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let Some(cut) = line.find(['=', ':']) else { continue };
        let (key, value) = (line[..cut].trim(), line[cut + 1..].trim());
        if key == "activeProfileId" {
            active = Some(value);
        }
        values.insert(key, value);
    }
    let active = active.filter(|a| !a.is_empty())?;
    values.get(format!("profile.{active}.module.{module}").as_str()).map(|v| v.eq_ignore_ascii_case("true"))
}
const DEV_CORE_JARS: &[&str] = &[
    "game-side/forge-1.8.9/build/SourClient-1.8.9.jar",
    "game-side/forge-1.8.9/targets/1.12.2/build/libs/SourClient-1.12.2.jar",
    "game-side/forge-1.8.9/targets/1.20.1/build/libs/SourClient-1.20.1.jar",
    "game-side/forge-1.8.9/targets/1.21.11-fabric/build/libs/SourClient-1.21.11.jar",
    "game-side/forge-1.8.9/targets/26.3-fabric/build/libs/SourClient-26.3.jar",
];

struct Run<'a> {
    ask: &'a Value,
    data_dir: PathBuf,
    user_dir: String,
    code_base: String,
    verified: Option<Verified>,
    log: Vec<String>,
    ml: Vec<String>,
    /// Made on the first download (`http::Client`), so a launch that needs none opens no WinHTTP session.
    client: Option<crate::http::Client>,
}

/// The core-mods step. Ok = done (maybe carrying an `error` that fails the launch); Err = declined.
pub fn handle_ask(ask: &Value) -> Result<Outcome, String> {
    let instance = PathBuf::from(ask["instance"].as_str().unwrap_or(""));
    if instance.as_os_str().is_empty() {
        return Err("no instance".into());
    }
    let started = std::time::Instant::now();
    let result = prepare(ask, &instance);
    crate::slog!(
        "[coremods] {}: {} in {} ms",
        instance.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        match &result {
            Ok(o) if o.error.is_some() => "done, with a required-mod error".to_string(),
            Ok(o) => format!("done, {} deployed", o.updates.len()),
            Err(e) => format!("declined ({e})"),
        },
        started.elapsed().as_millis()
    );
    result
}

pub fn prepare(ask: &Value, instance: &Path) -> Result<Outcome, String> {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let p = &ask["profile"];
    let profile = Profile {
        name: text(&p["name"]),
        game_version: text(&p["gameVersion"]),
        mod_loader: text(&p["modLoader"]),
        java_major: p["javaMajor"].as_i64().unwrap_or(0),
    };
    let registry: Vec<Desc> = ask["registry"].as_array().map(|a| a.iter().map(Desc::from).collect()).unwrap_or_default();
    let data_dir = PathBuf::from(text(&ask["dataDir"]));
    let verify_all = ask["verifyAll"].as_bool().unwrap_or(false);
    let mut run = Run {
        ask,
        verified: if verify_all { None } else { Some(Verified::load(&data_dir.join("cache").join("verified-mods.tsv"))) },
        data_dir,
        user_dir: text(&ask["userDir"]),
        code_base: text(&ask["codeBase"]),
        log: vec![],
        ml: vec![],
        client: None,
    };
    let result = run.inner(instance, &profile, registry);
    // The cache is saved whatever happened, except on a decline.
    if let (Ok(_), Some(v)) = (&result, &run.verified) {
        v.save();
    }
    let (updates, error) = result?;
    Ok(Outcome { log: run.log, mod_loader_log: run.ml, updates, error })
}

type Inner = Result<(Vec<Value>, Option<String>), String>;

impl Run<'_> {
    fn both(&mut self, message: String) {
        self.log.push(message.clone());
        self.ml.push(message);
    }

    fn inner(&mut self, instance: &Path, profile: &Profile, registry: Vec<Desc>) -> Inner {
        let io = |what: &str, e: std::io::Error| format!("{what}: {e}");
        let runtime_mods = instance.join("mods");
        let sub = core_subfolder(profile);
        let core_runtime = if sub.is_empty() { runtime_mods.clone() } else { runtime_mods.join(&sub) };
        let core_root = instance.join("sourclient").join("core-mods");
        let managed = core_root.join("managed");
        let lock = core_root.join("runtime-lock.json");
        let report = core_root.join("layer-report.txt");
        let mut ordered = registry.clone();
        ordered.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| case_insensitive_cmp(&a.display_name, &b.display_name)));
        let mut enabled_ids: Vec<String> = vec![];
        for d in &ordered {
            if d.enabled && !enabled_ids.contains(&d.id) {
                enabled_ids.push(d.id.clone());
            }
        }
        let perf_off = self.ask["perfModsOff"].as_bool().unwrap_or(false);
        let extra_java_skip = self.ask["extraJavaSkip"].as_bool().unwrap_or(false);
        let replay_off = replay_module_off(instance);
        let replay_marker = instance.join("sourclient").join("core-mods").join(REPLAY_OFF_MARKER);
        // Left out after it stopped this instance's game starting (glfallback.rs): the driver has no OpenGL 4.6.
        // On a Mac always: Apple's OpenGL stops at 4.1, so ThreatenGL's forced 4.6 context can never be made there.
        let threatengl_mac = cfg!(target_os = "macos");
        let threatengl_off = threatengl_mac || crate::glfallback::is_off(instance);
        if threatengl_mac {
            self.both(format!("[coremods] {} left out: macOS OpenGL stops at 4.1", crate::glfallback::THREATENGL_ID));
        } else if threatengl_off {
            self.both(format!("[coremods] {} left out: {}", crate::glfallback::THREATENGL_ID, crate::glfallback::marker(instance).display()));
        }
        // Ciderlight (Metal) declares `breaks: sodium`, so Fabric refuses to start with both. Where Ciderlight goes in,
        // Sodium and everything built on it stay out; switching Ciderlight off brings them back (OpenGL + Sodium).
        let mut metal_out = metal_left_out(&ordered, &enabled_ids, profile);
        for id in &metal_out {
            self.both(format!("[coremods] {id} left out: Ciderlight (Metal) cannot run beside Sodium or WalksyLib"));
        }
        // Our own terrain drawing only runs without Sodium. A jar that has it on says so.
        let own_terrain = ordered.iter().any(|d| d.enabled && d.source_type == "bundled_local" && matches_profile(d, profile) && draws_own_terrain(&self.bundled_source(d).0));
        if own_terrain && metal_out.is_empty() {
            if needs_sodium(&runtime_mods, &registry) {
                self.both("[coremods] Sodium stays: a mod in the mods folder needs it, so our own terrain is off".into());
            } else {
                metal_out = with_dependents(&ordered, profile, &["-sodium"]);
                for id in &metal_out {
                    self.both(format!("[coremods] {id} left out: this version draws terrain itself"));
                }
            }
        }
        let enabled_ids: Vec<String> = enabled_ids.into_iter().filter(|id| !metal_out.contains(id)).collect();
        let reaches = |d: &Desc| -> bool {
            d.enabled
                && !metal_out.contains(&d.id)
                && !(perf_off && crate::registry::is_perf_id(&d.id))
                && !(threatengl_off && d.id == crate::glfallback::THREATENGL_ID)
                && matches_profile(d, profile)
                && !(d.id.starts_with(EXTRA_PREFIX) && extra_java_skip)
                && !(replay_off && d.id == REPLAYMOD_ID)
                && d.dependencies.iter().all(|id| enabled_ids.contains(id))
                && !d.conflicts.iter().any(|id| enabled_ids.contains(id))
        };

        // Everything that would need the network, or a digest this file does not have, is decided here.
        let mut cached: HashMap<String, Artifact> = HashMap::new();
        let vanilla = is_vanilla(&profile.mod_loader);
        let invalid: Vec<String> = str_list(&self.ask["validationErrors"]);
        // Before any write, so a decline leaves the disk untouched.
        for d in ordered.iter().filter(|d| !vanilla && invalid.is_empty() && reaches(d)) {
            match d.source_type.as_str() {
                "bundled_local" => {
                    if !supported(&d.checksum_algorithm) {
                        return Err(format!("{}: checksum algorithm {:?}", d.id, d.checksum_algorithm));
                    }
                }
                "artifact_url" => {
                    if !jjson::java_blank(&d.checksum) && !supported(&d.checksum_algorithm) {
                        return Err(format!("{}: checksum algorithm {:?}", d.id, d.checksum_algorithm));
                    }
                    // A valid cached jar is taken here; anything else is downloaded at the step.
                    let name = file_name_from_url(&d.source_url).unwrap_or_else(|| format!("{}.jar", d.id));
                    let version = if jjson::java_blank(&d.resolved_version) { "unversioned".to_string() } else { d.resolved_version.clone() };
                    let cache = self.data_dir.join("core-mod-cache").join(&d.id).join(safe(&version)).join(name);
                    if cache.exists() && self.verify(&cache, &d.checksum, &d.checksum_algorithm, d.file_size_bytes) {
                        let algorithm = normalized_algorithm(&d.checksum_algorithm);
                        cached.insert(d.id.clone(), Artifact { cache, version, checksum: d.checksum.clone(), algorithm });
                    }
                }
                _ => {}
            }
        }

        fs::create_dir_all(&runtime_mods).map_err(|e| io("mods", e))?;
        fs::create_dir_all(&managed).map_err(|e| io("managed", e))?;
        let runtime_name = file_name(&core_runtime);

        if vanilla {
            self.remove_stale(instance, &runtime_mods, &core_runtime);
            write_lock(&lock, &[], &[], &[], &[]).map_err(|e| io("runtime-lock", e))?;
            write_report(&report, &[], &[], &[], &[], profile).map_err(|e| io("layer-report", e))?;
            let message = format!("Vanilla profile: no core mods deployed (mods/{runtime_name} left empty).");
            self.both(message);
            return Ok((vec![], None));
        }
        fs::create_dir_all(&core_runtime).map_err(|e| io("mods/<ver>", e))?;

        if !invalid.is_empty() {
            return Ok((vec![], Some(format!("Core SourClient Mods registry is invalid:\n- {}", invalid.join("\n- ")))));
        }

        self.remove_stale(instance, &runtime_mods, &core_runtime);

        let mut runtime_files: Vec<String> = vec![];
        let mut installed: Vec<String> = vec![];
        let mut warnings: Vec<String> = vec![];
        let mut hard: Vec<String> = vec![];
        let mut deployed: Vec<String> = vec![];
        let mut registry_sources: Vec<String> = vec![];
        let mut updates: Vec<Value> = vec![];
        let mut required_enabled = 0;
        let mut required_matched = 0;
        let mut user_fabric: Option<Vec<String>> = None;
        let mut on_demand: Option<Vec<String>> = None;
        let mut supports: Vec<String> = vec![];
        let ask = self.ask;
        let extra_mod_ids = &ask["extraModIds"];
        let mut replay_left_out = false;
        // Rows with no jar this launch: the download failed, or a row they need is in here. Fabric refuses to start
        // when a mod's library is missing, so whatever needs one stays out until it downloads.
        let mut failed: Vec<String> = vec![];

        for i in deps_first(&ordered) {
            let d = ordered[i].clone();
            if !d.enabled || metal_out.contains(&d.id) || (perf_off && crate::registry::is_perf_id(&d.id)) || (threatengl_off && d.id == crate::glfallback::THREATENGL_ID) {
                continue;
            }
            if ON_DEMAND_LIBS.iter().any(|(row, _)| *row == d.id) {
                let needed = on_demand.get_or_insert_with(|| on_demand_needed(&runtime_mods, &registry));
                if !needed.contains(&d.id) {
                    self.ml.push(format!("{} left out: no mod in mods/ needs it.", d.prefix()));
                    continue;
                }
            }
            if d.required {
                required_enabled += 1;
                let versions = if d.versions.is_empty() { "any version".to_string() } else { d.versions.join("/") };
                supports.push(format!("{} -> {versions} / {}", d.display_name, normalize_loader(&d.loader_type)));
            }
            let prefix = d.prefix();
            if !matches_profile(&d, profile) {
                let message = format!(
                    "{prefix} is not for {} / {}; skipped.",
                    profile.game_version,
                    normalize_loader(&profile.mod_loader)
                );
                warnings.push(message.clone());
                self.ml.push(message);
                continue;
            }
            if d.required {
                required_matched += 1;
            }
            if d.id.starts_with(EXTRA_PREFIX) && extra_java_skip {
                let message = format!("{prefix} skipped: not supported on Java {} yet (needs Java 8).", profile.java_major);
                warnings.push(message.clone());
                self.both(message);
                continue;
            }
            if replay_off && d.id == REPLAYMOD_ID {
                let message = format!("{prefix} left out: Replay Mod is switched off in the in-game mods ({}).", replay_marker.display());
                self.both(message);
                replay_left_out = true;
                continue;
            }
            let missing: Vec<&str> = d.dependencies.iter().filter(|id| !enabled_ids.contains(id)).map(String::as_str).collect();
            if !missing.is_empty() {
                let message = format!("{prefix} depends on missing enabled core mods: {}.", missing.join(", "));
                if d.required { hard.push(message.clone()) } else { warnings.push(message.clone()) }
                self.ml.push(message);
                continue;
            }
            let lost: Vec<&str> = d.dependencies.iter().filter(|id| failed.contains(id)).map(String::as_str).collect();
            if !lost.is_empty() {
                let message = format!("{prefix} left out this time: {} could not be installed.", lost.join(", "));
                if d.required { hard.push(message.clone()) } else { warnings.push(message.clone()) }
                self.both(message);
                failed.push(d.id.clone());
                continue;
            }
            let conflicts: Vec<&str> = d.conflicts.iter().filter(|id| enabled_ids.contains(id)).map(String::as_str).collect();
            if !conflicts.is_empty() {
                let message = format!("{prefix} conflicts with enabled core mods: {}.", conflicts.join(", "));
                if d.required { hard.push(message.clone()) } else { warnings.push(message.clone()) }
                self.ml.push(message);
                continue;
            }

            let step: Result<Option<(Value, String)>, String> = (|| {
                let artifact = match d.source_type.as_str() {
                    "bundled_local" => self.resolve_bundled(&d)?,
                    "artifact_url" => match cached.remove(&d.id) {
                        Some(a) => a,
                        None => self.resolve_direct(&d, &d.source_url, &d.fallback_url, &d.resolved_version, &d.checksum,
                            &d.checksum_algorithm, d.file_size_bytes)?,
                    },
                    "manifest_url" => self.resolve_manifest(&d)?,
                    other => return Err(format!("Unsupported sourceType: {other}")),
                };
                if crate::registry::is_perf_id(&d.id) {
                    let user = user_fabric.get_or_insert_with(|| user_fabric_mod_ids(&runtime_mods, &registry));
                    let overlap: Vec<String> = fabric_mod_ids(&artifact.cache).into_iter().filter(|id| user.contains(id)).collect();
                    if !overlap.is_empty() {
                        let message = format!("{prefix} skipped: mods/ already has your own copy of {}.", overlap.join(", "));
                        return Ok(Some((Value::Null, message)));
                    }
                }
                if d.id.starts_with(EXTRA_PREFIX) {
                    if let Some(mod_id) = extra_mod_ids[&d.id].as_str() {
                        if player_has_own_copy(&runtime_mods, mod_id, &registry) {
                            return Ok(Some((Value::Null, format!("{prefix} skipped: mods/ already has your own copy."))));
                        }
                    }
                }
                let source_name = file_name(&artifact.cache);
                if !registry_sources.contains(&source_name) {
                    registry_sources.push(source_name.clone());
                }
                let managed_name = if d.id.is_empty() { source_name.clone() } else { format!("{}-{source_name}", d.id) };
                let managed_target = managed.join(&managed_name);
                copy_if_changed(&artifact.cache, &managed_target).map_err(|e| e.to_string())?;
                self.remove_unmanaged_duplicate(&runtime_mods, &managed_name, &source_name, &d.id);
                self.remove_unmanaged_duplicate(&core_runtime, &managed_name, &source_name, &d.id);
                let runtime_target = core_runtime.join(&managed_name);
                copy_if_changed(&managed_target, &runtime_target).map_err(|e| e.to_string())?;
                if !deployed.contains(&managed_name) {
                    deployed.push(managed_name.clone());
                }
                let size = fs::metadata(&managed_target).map_err(|e| e.to_string())?.len();
                let update = json!({
                    "id": d.id, "resolvedVersion": artifact.version, "checksum": artifact.checksum,
                    "checksumAlgorithm": artifact.algorithm, "fileSizeBytes": size,
                    "cachePath": artifact.cache.to_string_lossy(), "installPath": managed_target.to_string_lossy(),
                });
                Ok(Some((update, managed_name)))
            })();
            match step {
                Ok(Some((Value::Null, skipped))) => {
                    warnings.push(skipped.clone());
                    self.both(skipped);
                }
                Ok(Some((update, runtime_name_written))) => {
                    ordered[i].resolved_version = update["resolvedVersion"].as_str().unwrap_or("").to_string();
                    updates.push(update);
                    installed.push(d.id.clone());
                    runtime_files.push(runtime_name_written.clone());
                    self.both(format!("Core mod ready: {prefix} -> {runtime_name_written}"));
                    if self.seed_config(&d.id, instance) {
                        self.both(format!("{prefix}: wrote Sour Client's default config."));
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    let message = format!("{prefix} failed: {e}");
                    if d.required { hard.push(message.clone()) } else { warnings.push(message.clone()) }
                    self.ml.push(message);
                    // The player's own copy does the job. Without our jar its mod id is only known from the row's id.
                    let user = user_fabric.get_or_insert_with(|| user_fabric_mod_ids(&runtime_mods, &registry));
                    if !crate::registry::is_perf_id(&d.id) || !user.iter().any(|m| d.id.split_once('-').is_some_and(|(_, slug)| slug == m)) {
                        failed.push(d.id.clone());
                    }
                }
            }
        }

        if required_enabled > 0 && required_matched == 0 {
            hard.push(format!(
                "No Core SourClient Mod supports {} / {}. The registry ships: {}. Pick a supported version, or set this profile's loader to Vanilla to launch without SourClient.",
                profile.game_version,
                normalize_loader(&profile.mod_loader),
                supports.join("; ")
            ));
        }

        // Only while it is OUR switch keeping it out: a row turned off in the launcher hides the in-game row as before.
        let marked = if replay_left_out { fs::write(&replay_marker, "Replay Mod left out: module.replay=false in config/sourclient-client.properties\n").is_ok() } else { delete_if_exists(&replay_marker).is_ok() };
        if !marked {
            self.ml.push(format!("Could not update {}", replay_marker.display()));
        }

        let profile_version = if jjson::java_blank(&profile.game_version) { "1.8.9".to_string() } else { jjson::java_trim(&profile.game_version).to_string() };
        self.deploy_central(&core_runtime, &profile_version, &registry_sources, &mut deployed, &mut runtime_files)
            .map_err(|e| io("central core mods", e))?;

        write_lock(&lock, &installed, &runtime_files, &warnings, &hard).map_err(|e| io("runtime-lock", e))?;
        write_report(&report, &ordered, &runtime_files, &warnings, &hard, profile).map_err(|e| io("layer-report", e))?;
        let error = if hard.is_empty() { None } else { Some(format!("Required Core SourClient Mods failed:\n- {}", hard.join("\n- "))) };
        Ok((updates, error))
    }

    /// Where a bundled row's jar comes from, its place in the installer, and whether it is the beta jar.
    fn bundled_source(&self, d: &Desc) -> (PathBuf, PathBuf, bool) {
        let configured = self.resolve_bundled_path(&d.bundled_path);
        let source = self.prefer_newest(&configured);
        // A beta version's jar is not in the installer; betajar.rs fetched it for an account on its beta list.
        // 1.21.11 is in the installer too: a tester's beta jar goes first, a dev build still beats both.
        if !source.is_file() || (source == configured && file_name(&configured) == crate::betajar::MODERN_JAR) {
            if let Some(beta) = crate::betajar::local_copy(&self.data_dir, &file_name(&configured)) {
                return (beta, configured, true);
            }
        }
        (source, configured, false)
    }

    fn resolve_bundled(&mut self, d: &Desc) -> Result<Artifact, String> {
        let (mut source, configured, beta) = self.bundled_source(d);
        if !source.is_file() && crate::install::install_dir().is_some() {
            source = self.restore_bundled(d, source);
        }
        if beta {
            self.ml.push(format!("Using the beta jar fetched for this account: {}", source.display()));
        }
        if !source.is_file() {
            self.ml.push(format!("Bundled core mod was not found at {}", source.display()));
            return Err(format!("{} is missing and couldn\u{2019}t be downloaded. Check your connection, or reinstall Sour Client.", file_name(&configured)));
        }
        if source != configured {
            self.ml.push(format!("Using newer local core jar override: {}", source.display()));
        }
        let version = if jjson::java_blank(&d.resolved_version) { "bundled".to_string() } else { d.resolved_version.clone() };
        let cache = self.data_dir.join("core-mod-cache").join(&d.id).join(safe(&version)).join(file_name(&source));
        fs::create_dir_all(cache.parent().unwrap()).map_err(|e| e.to_string())?;
        let existed = cache.exists();
        if copy_if_changed(&source, &cache).map_err(|e| e.to_string())? {
            let verb = if existed { "Updating" } else { "Copying new" };
            self.ml.push(format!("{verb} mod jar from bundled version: {} -> {}", file_name(&source), file_name(&cache)));
        }
        let known = self.verified.as_ref().and_then(|v| v.known_hash(&cache));
        let checksum = match known {
            Some(h) => h,
            None => {
                let h = hash(&cache, &d.checksum_algorithm).map_err(|e| e.to_string())?;
                if let Some(v) = self.verified.as_mut() {
                    v.remember(&cache, &h);
                }
                h
            }
        };
        Ok(Artifact { cache, version, checksum, algorithm: d.checksum_algorithm.clone() })
    }

    /// A jar the install folder lost (a hand-unpacked installer, antivirus): downloaded once per launcher version.
    fn restore_bundled(&mut self, d: &Desc, missing: PathBuf) -> PathBuf {
        let version = crate::meinfo::VERSION;
        let target = self.data_dir.join("core-mod-restore").join(version).join(file_name(&missing));
        if target.is_file() {
            return target;
        }
        self.both(format!("{} is missing, downloading it again", missing.display()));
        let done = self.client().and_then(|net| {
            crate::update::fetch_missing(&d.bundled_path, &target, version, crate::update::default_manifest(), net, crate::update::PUBLIC_KEY_B64)
        });
        match done {
            Ok(()) => target,
            Err(e) => {
                self.both(format!("Could not download {}: {e}", file_name(&missing)));
                missing
            }
        }
    }

    fn client(&mut self) -> Result<&crate::http::Client, String> {
        if self.client.is_none() {
            self.client = Some(crate::http::Client::new()?);
        }
        Ok(self.client.as_ref().unwrap())
    }

    /// `resolveDirectArtifact`: the cached jar if it verifies, else source then fallback; the LAST error wins.
    #[allow(clippy::too_many_arguments)]
    fn resolve_direct(&mut self, d: &Desc, source: &str, fallback: &str, version: &str, checksum: &str, algorithm: &str,
                      size: i64) -> Result<Artifact, String> {
        if !is_url_with_ext(source, ".jar") {
            return Err(format!("Expected a direct .jar artifact URL, got: {source}"));
        }
        if jjson::java_blank(checksum) {
            return Err(format!("Core mod {} has no checksum, so it will not be downloaded (an unverifiable jar would run in the game).", d.id));
        }
        let name = file_name_from_url(source).unwrap_or_else(|| format!("{}.jar", d.id));
        let resolved = if jjson::java_blank(version) { "unversioned".to_string() } else { version.to_string() };
        let cache = self.data_dir.join("core-mod-cache").join(&d.id).join(safe(&resolved)).join(name);
        let artifact = |cache: PathBuf| Artifact {
            cache,
            version: resolved.clone(),
            checksum: checksum.to_string(),
            algorithm: normalized_algorithm(algorithm),
        };
        if cache.exists() && self.verify(&cache, checksum, algorithm, size) {
            return Ok(artifact(cache));
        }
        let mut last: Option<String> = None;
        for url in [source, fallback] {
            if jjson::java_blank(url) {
                continue;
            }
            match self.download(url, &cache, checksum, algorithm, size) {
                Ok(()) => return Ok(artifact(cache)),
                Err(e) => last = Some(e),
            }
        }
        Err(last.unwrap_or_else(|| "No artifact URL was available.".into()))
    }

    /// One GET into `.part`, verify (which records the `.part` path in verified-mods.tsv), replacing move.
    fn download(&mut self, url: &str, target: &Path, checksum: &str, algorithm: &str, size: i64) -> Result<(), String> {
        let parent = target.parent().unwrap_or(Path::new(""));
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        let target_name = file_name(target);
        let shown = file_name_from_url(url).unwrap_or_else(|| target_name.clone());
        self.log.push(format!("Downloading core mod artifact: {shown}"));
        let temp = target.with_file_name(format!("{target_name}.part"));
        if let Some(status) = self.client()?.once_to_file(url, &temp)? {
            return Err(format!("Artifact download failed with HTTP {status} for {url}"));
        }
        if !self.verify(&temp, checksum, algorithm, size) {
            let _ = fs::remove_file(&temp);
            return Err(format!("Core mod checksum or size verification failed for {target_name}"));
        }
        fs::rename(&temp, target).map_err(|e| format!("{}: {e}", target.display()))
    }

    /// Resolve a manifest's artifact. A manifest that fails to PARSE fails at once; every other error - HTTP, a
    /// bad artifact URL, the download - moves on to the fallback manifest, and the last one wins.
    fn resolve_manifest(&mut self, d: &Desc) -> Result<Artifact, String> {
        if !is_url_with_ext(&d.source_url, ".json") {
            return Err(format!("Expected a direct .json manifest URL, got: {}", d.source_url));
        }
        let mut last: Option<String> = None;
        for url in [d.source_url.clone(), d.fallback_url.clone()] {
            if jjson::java_blank(&url) {
                continue;
            }
            let body = match self.client()?.once_text(&url, Some("Accept: application/json")) {
                Err(network) => {
                    last = Some(network);
                    continue;
                }
                Ok(Err(status)) => {
                    last = Some(format!("Manifest request failed with HTTP {status} for {url}"));
                    continue;
                }
                Ok(Ok(body)) => body,
            };
            let root = jjson::parse(&body).map_err(|e| throwable_message(&e))?;
            let empty = J::Map(vec![]);
            let artifact = match root.get("artifact") {
                Some(a) if a.is_map() => a,
                _ => &empty,
            };
            let s = |m: &J, k: &str| m.get(k).map(jstring).unwrap_or_default();
            let artifact_url = first_non_blank(&[s(&root, "artifactUrl"), s(artifact, "url"), s(&root, "downloadUrl")]);
            let fallback_url = first_non_blank(&[s(&root, "fallbackUrl"), s(artifact, "fallbackUrl")]);
            let version = first_non_blank(&[s(&root, "version"), s(&root, "resolvedVersion"), d.resolved_version.clone()]);
            let checksum = first_non_blank(&[
                s(&root, "checksum"),
                s(&root, "sha1"),
                s(artifact, "checksum"),
                s(artifact, "sha1"),
                d.checksum.clone(),
            ]);
            let any_sha1 = !jjson::java_blank(&s(&root, "sha1")) || !jjson::java_blank(&s(artifact, "sha1"));
            let algorithm = first_non_blank(&[
                s(&root, "checksumAlgorithm"),
                s(artifact, "checksumAlgorithm"),
                if any_sha1 { "SHA-1".to_string() } else { d.checksum_algorithm.clone() },
            ]);
            let size = long_value(root.get("fileSizeBytes"), long_value(artifact.get("fileSizeBytes"), d.file_size_bytes));
            match self.resolve_direct(d, &artifact_url, &fallback_url, &version, &checksum, &algorithm, size) {
                Ok(a) => return Ok(a),
                Err(e) => last = Some(e),
            }
        }
        Err(last.unwrap_or_else(|| "No manifest URL was available.".into()))
    }

    /// `CoreModService.verify`.
    fn verify(&mut self, file: &Path, checksum: &str, algorithm: &str, size: i64) -> bool {
        let Ok(meta) = fs::metadata(file) else { return false };
        if size > 0 && meta.len() as i64 != size {
            return false;
        }
        // No checksum = nothing to verify against = NOT verified (a blank one used to count as
        // a pass, so a manifest or registry row without a hash downloaded and ran any jar). Every built-in
        // artifact_url row is pinned; bundled_local jars never come through here.
        if jjson::java_blank(checksum) {
            return false;
        }
        if self.verified.as_ref().is_some_and(|v| v.known(file, checksum)) {
            return true;
        }
        let Ok(actual) = hash(file, algorithm) else { return false };
        let ok = jjson::java_eq_ignore_case(checksum, &actual);
        if ok {
            if let Some(v) = self.verified.as_mut() {
                v.remember(file, checksum);
            }
        }
        ok
    }

    fn resolve_bundled_path(&self, bundled: &str) -> PathBuf {
        let direct = normalize(&join_rel(Path::new(&self.user_dir), bundled));
        if direct.exists() {
            return direct;
        }
        if !self.code_base.is_empty() {
            let base = Path::new(&self.code_base);
            let sibling = normalize(&join_rel(base, bundled));
            if sibling.exists() {
                return sibling;
            }
            if let Some(parent) = base.parent().filter(|p| !p.as_os_str().is_empty()) {
                let ps = normalize(&join_rel(parent, bundled));
                if ps.exists() {
                    return ps;
                }
            }
        }
        direct
    }

    fn prefer_newest(&self, bundled: &Path) -> PathBuf {
        let mut preferred = bundled.to_path_buf();
        let Some(wanted) = bundled.file_name().map(|n| n.to_string_lossy().into_owned()) else { return preferred };
        let mut roots = vec![normalize(Path::new(&self.user_dir))];
        if !self.code_base.is_empty() {
            let base = PathBuf::from(&self.code_base);
            if let Some(parent) = base.parent().filter(|p| !p.as_os_str().is_empty()) {
                let parent = parent.to_path_buf();
                roots.push(base);
                roots.push(parent);
            } else {
                roots.push(base);
            }
        }
        for rel in DEV_CORE_JARS.iter().filter(|r| r.ends_with(&format!("/{wanted}"))) {
            for (i, root) in roots.iter().enumerate() {
                let dev = normalize(&join_rel(root, rel));
                if i == 0 && root.join("launcher-rs").join("Cargo.toml").is_file() && dev.is_file() {
                    return dev;
                }
                if is_newer(&dev, &preferred) {
                    preferred = dev;
                }
            }
        }
        preferred
    }

    fn remove_stale(&mut self, instance: &Path, runtime_mods: &Path, core_runtime: &Path) {
        for name in managed_runtime_files(instance) {
            // A failed first delete skips the second.
            let both = delete_if_exists(&core_runtime.join(&name))
                .and_then(|a| delete_if_exists(&runtime_mods.join(&name)).map(|b| a || b));
            match both {
                Ok(true) => self.ml.push(format!("Removed stale managed core mod: {name}")),
                Ok(false) => {}
                Err(e) => self.ml.push(format!("Failed to remove stale managed core mod {name}: {e}")),
            }
        }
    }

    fn remove_unmanaged_duplicate(&mut self, dir: &Path, managed_name: &str, source_name: &str, id: &str) {
        if jjson::java_blank(source_name) || source_name == managed_name {
            return;
        }
        let duplicate = dir.join(source_name);
        if !duplicate.exists() {
            return;
        }
        match delete_if_exists(&duplicate) {
            Ok(_) => self.ml.push(format!("Removed unmanaged duplicate for core mod {id}: {source_name}")),
            Err(e) => self.ml.push(format!("Failed to remove unmanaged duplicate for core mod {id}: {e}")),
        }
    }

    fn deploy_central(
        &mut self,
        core_runtime: &Path,
        profile_version: &str,
        registry_sources: &[String],
        deployed: &mut Vec<String>,
        runtime_files: &mut Vec<String>,
    ) -> std::io::Result<()> {
        let central = self.data_dir.join("core-mods");
        fs::create_dir_all(&central)?;
        for jar in glob_jars(&central)? {
            if !jar.is_file() {
                continue;
            }
            let name = file_name(&jar);
            if registry_sources.contains(&name) {
                continue;
            }
            if let Some(declared) = declared_mc_version(&jar) {
                if declared != profile_version {
                    self.both(format!(
                        "Central core mod {name} declares mcversion {declared}; this profile is {profile_version} - skipped."
                    ));
                    continue;
                }
            }
            if deployed.contains(&name) {
                continue;
            }
            deployed.push(name.clone());
            copy_if_changed(&jar, &core_runtime.join(&name))?;
            runtime_files.push(name.clone());
            self.both(format!("Central core mod ready: {name} -> mods/{}/{name}", file_name(core_runtime)));
        }
        Ok(())
    }

    /// Seed a modern perf mod's config file from the registry's table.
    fn seed_config(&self, id: &str, instance: &Path) -> bool {
        if id == IXERIS_ID {
            return IXERIS_OFF_ON_LINUX
                && cfg!(target_os = "linux")
                && ixeris_linux_off(&instance.join("config")).unwrap_or(false);
        }
        let entry = &self.ask["seedConfigs"][id];
        let (Some(name), Some(body)) = (entry["name"].as_str(), entry["body"].as_str()) else { return false };
        let file = instance.join("config").join(name);
        if file.exists() {
            return self.ask["moreCullingId"].as_str() == Some(id) && move_old_leaves_to_depth(&file).unwrap_or(false);
        }
        fs::create_dir_all(file.parent().unwrap()).and_then(|_| fs::write(&file, body)).is_ok()
    }
}

const IXERIS_ID: &str = "perf12111-ixeris";
/// THE TOGGLE: `false` puts Ixeris back on for Linux players. Ixeris runs the game on a second thread and
/// polls GLFW from the first only when the game thread asks, handing the events back on its next ask. On Windows
/// that buys buffered Win32 raw input; on X11 there is no buffered path (`RawInputHandler` is win32-only), so Linux
/// pays the extra hop and gets nothing - the mouse feels delayed at high frame rates.
/// Ixeris ships its own `enabledOnLinux` (and `enabledOnMacOS = false` by default): every one of its mixins is gated
/// on it (`IxerisMixinPlugin.shouldApplyMixin` -> `IxerisConfig.isEnabled`), so the jar stays installed and inert.
const IXERIS_OFF_ON_LINUX: bool = true;

/// Sets `enabledOnLinux = false` in `config/ixeris.toml` ONCE per instance (`.sour-ixeris-linux-off` marks it), so a
/// player who sets it back to `true` keeps that - the line in the file is the per-instance switch. A missing file is
/// written whole with Ixeris 4.6.8's own defaults (copied from a file it wrote), only that one line changed.
fn ixeris_linux_off(config: &Path) -> std::io::Result<bool> {
    let marker = config.join(".sour-ixeris-linux-off");
    if marker.exists() {
        return Ok(false);
    }
    fs::create_dir_all(config)?;
    let file = config.join("ixeris.toml");
    let existed = file.is_file();
    let body = match fs::read(&file) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => IXERIS_DEFAULT_TOML.to_string(),
    };
    let mut found = false;
    let mut out = String::with_capacity(body.len() + 32);
    for line in body.split_inclusive('\n') {
        let key = line.trim_start();
        let is_linux = key.strip_prefix("enabledOnLinux").is_some_and(|rest| rest.trim_start().starts_with('='));
        if is_linux {
            found = true;
            let indent = &line[..line.len() - key.len()];
            let eol = if line.ends_with("\r\n") { "\r\n" } else if line.ends_with('\n') { "\n" } else { "" };
            out.push_str(indent);
            out.push_str("enabledOnLinux = false");
            out.push_str(eol);
        } else {
            out.push_str(line);
        }
    }
    if !found {
        out = format!("enabledOnLinux = false\n{out}");
    }
    let changed = !existed || out != body;
    if changed {
        fs::write(&file, &out)?;
    }
    fs::write(
        &marker,
        "Sour Client set ixeris.toml enabledOnLinux = false once (delayed mouse on Linux, 17-11). Set it back to true to turn Ixeris on.\n",
    )?;
    Ok(changed)
}

const IXERIS_DEFAULT_TOML: &str = "#Specifies whether to enable the mod on Windows
enabledOnWindows = true
#Specifies whether to enable the mod on macOS
enabledOnMacOS = false
#Specifies whether to enable the mod on Linux
enabledOnLinux = false
#Specifies whether to enable the mod on other platforms
enabledOnOtherPlatforms = true
#Enable to allow busy-waiting in the framerate limiter, which improves FPS stability. Disable for lower CPU usage.
#This option has no effect on 26.1 and above.
allowBusyWaitInFramerateLimiter = true
#Enable to use some experimental GLFW state cache, which may improve performance with some mods
aggressiveCaching = false
#Enable to use a more flexible threading model, which improves performance while obeying threading requirements of the underlying operating system.
flexibleThreading = true
#Enable to disallow delaying of any GLFW/SDL call. Might reduce performance considerably.
fullyBlockingMode = false
#Specifies the priority of the event polling thread. Valid values are 0~10, where 0 = auto decide.
eventPollingThreadPriority = 0
#Enables logging of GLFW event polling calls and stacktrace. Debug Only.
logPollingCalls = false
#Enables logging of blocking calls and stacktrace. Debug Only.
logBlockingCalls = false
#Enables logging of cache issues. Debug Only.
logCacheIssues = false

[bufferedRawInput]
\t#Enable to use buffered raw input for the mouse when supported, which can greatly improve event polling performance and reduce CPU usage.
\tmouse = true
\t#Enable to use buffered raw input for the keyboard when supported, which can offer a small performance boost to event polling performance.
\tkeyboard = false
\t#Specifies the initial raw input buffer size.
\tminRawInputBufferSize = 32
\t#Specifies the maximum raw input buffer size.
\tmaxRawInputBufferSize = 1024
\t#Specifies the optimization strategy for legacy messages. Valid values:
\t#DEFAULT: uses the default strategy. Currently, this translates to NOLEGACY.
\t#UNOPTIMIZED: uses a basic event loop.
\t#THROTTLED: similar to UNOPTIMIZED, but with a limit on the number of messages read during each event polling to improve performance.
\t#NOLEGACY: disables legacy messages completely. Best performance.
\t#If you experience compatibility issues with external programs, try setting this to THROTTLED.
\tmessageOptimizationStrategy = \"DEFAULT\"
";

#[cfg(test)]
mod ixeris_linux_tests {
    use super::*;

    fn dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sour-ixeris-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn writes_defaults_when_missing_then_respects_the_player() {
        let cfg = dir("missing");
        assert!(ixeris_linux_off(&cfg).unwrap());
        let t = fs::read_to_string(cfg.join("ixeris.toml")).unwrap();
        assert!(t.contains("\nenabledOnLinux = false\n"));
        assert!(t.contains("enabledOnWindows = true"));
        assert!(t.contains("\tmouse = true"));
        // The player turns it back on: never flipped again.
        fs::write(cfg.join("ixeris.toml"), t.replace("enabledOnLinux = false", "enabledOnLinux = true")).unwrap();
        assert!(!ixeris_linux_off(&cfg).unwrap());
        assert!(fs::read_to_string(cfg.join("ixeris.toml")).unwrap().contains("enabledOnLinux = true"));
        let _ = fs::remove_dir_all(&cfg);
    }

    #[test]
    fn flips_only_that_line_in_an_existing_file() {
        let cfg = dir("existing");
        fs::create_dir_all(&cfg).unwrap();
        let before = "enabledOnWindows = true\r\nenabledOnLinux = true\r\nflexibleThreading = true\r\n";
        fs::write(cfg.join("ixeris.toml"), before).unwrap();
        assert!(ixeris_linux_off(&cfg).unwrap());
        assert_eq!(
            fs::read_to_string(cfg.join("ixeris.toml")).unwrap(),
            "enabledOnWindows = true\r\nenabledOnLinux = false\r\nflexibleThreading = true\r\n"
        );
        let _ = fs::remove_dir_all(&cfg);
    }
}

fn move_old_leaves_to_depth(file: &Path) -> std::io::Result<bool> {
    let marker = file.with_file_name(".sour-moreculling-depth");
    if marker.exists() {
        return Ok(false);
    }
    let cfg = String::from_utf8(fs::read(file)?).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let moved = leaves_default_to_depth(&cfg);
    let changed = moved.is_some();
    if let Some(m) = moved {
        fs::write(file, m)?;
    }
    fs::write(&marker, "leavesCullingMode DEFAULT -> DEPTH checked once\n")?;
    Ok(changed)
}

/// `replaceFirst("(?m)^leavesCullingMode = \"DEFAULT\"[ \\t]*\\r?$", "leavesCullingMode = \"DEPTH\"")` with
/// java.util.regex semantics, None when it would not match. Mirrors its MULTILINE anchors, not a split on '\n': a line ends at
/// \n, \r, \u0085,   or  ; `^` never matches between \r and \n, `$` never matches between them either,
/// and the greedy `\r?` takes a final \r only when `$` still holds after it (end of input, or another terminator
/// that is not the \n of a \r\n pair).
fn leaves_default_to_depth(cfg: &str) -> Option<String> {
    const WANTED: &str = "leavesCullingMode = \"DEFAULT\"";
    let terminator = |c: char| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
    let at = |i: usize| cfg[i..].chars().next();
    let mut from = 0;
    while let Some(off) = cfg[from..].find(WANTED) {
        let p = from + off;
        from = p + 1;
        let caret = p == 0 || cfg[..p].chars().next_back().is_some_and(terminator);
        if !caret {
            continue;
        }
        let mut q = p + WANTED.len();
        while matches!(at(q), Some(' ' | '\t')) {
            q += 1;
        }
        let end = match at(q) {
            None => q,
            Some('\r') => match at(q + 1) {
                None | Some('\r' | '\u{85}' | '\u{2028}' | '\u{2029}') => q + 1,
                _ => q,
            },
            Some(c) if terminator(c) => q,
            _ => continue,
        };
        return Some(format!("{}leavesCullingMode = \"DEPTH\"{}", &cfg[..p], &cfg[end..]));
    }
    None
}

// ---------------------------------------------------------------------------------------------

/// `coreModsVersionSubfolder`.
fn core_subfolder(profile: &Profile) -> String {
    let v = if jjson::java_blank(&profile.game_version) { "1.8.9".to_string() } else { jjson::java_trim(&profile.game_version).to_string() };
    if normalize_loader(&profile.mod_loader) == "fabric" || is_modern_forge(&v) {
        String::new()
    } else {
        v
    }
}

/// `isModernForgeVersion`: 1.13+.
pub(crate) fn is_modern_forge(version: &str) -> bool {
    let mut parts: Vec<&str> = jjson::java_trim(version).split('.').collect();
    while parts.len() > 1 && parts.last() == Some(&"") {
        parts.pop(); // String.split drops trailing empties
    }
    if parts.len() < 2 || parts[0] != "1" {
        return false;
    }
    let digits: String = parts[1].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<i32>().map(|n| n >= 13).unwrap_or(false)
}

/// `GameVersionCatalog.normalizeLoader`.
fn normalize_loader(loader: &str) -> &'static str {
    let lower = loader.to_lowercase();
    if lower.contains("neo") {
        "neoforge"
    } else if lower.contains("quilt") {
        "quilt"
    } else if lower.contains("fabric") {
        "fabric"
    } else if lower.contains("forge") {
        "forge"
    } else if lower.contains("any") {
        "any"
    } else {
        "vanilla"
    }
}

fn is_vanilla(loader: &str) -> bool {
    normalize_loader(loader) == "vanilla"
}

/// Rows left out because Ciderlight is going in on this profile: Sodium (`breaks: sodium` in Ciderlight's
/// fabric.mod.json) and every row that needs it, directly or through another left-out row. Empty when Ciderlight
/// is off, absent (not an Apple-chip Mac) or not for this profile.
///
/// WalksyLib too: its `liquid_glass_gui` pipeline binds 12 samplers and 4 uniform blocks, Ciderlight
/// throws "has more uniforms than the Metal backend supports", and the game crashes the moment a world is opened - the
/// main menu still works, so a start-up test does not see it. Shield Fixes goes with it (needs WalksyLib).
fn metal_left_out(rows: &[Desc], enabled_ids: &[String], profile: &Profile) -> Vec<String> {
    let cider = format!("{}{}", crate::registry::MAC_PREFIX, crate::registry::CIDERLIGHT.slug);
    let cider_in = enabled_ids.contains(&cider) && rows.iter().any(|d| d.id == cider && matches_profile(d, profile));
    if !cider_in {
        return Vec::new();
    }
    with_dependents(rows, profile, &["-sodium", "-walksylib"])
}

/// The rows' indexes in their own order, except that a row's dependencies come before it (Iris sorts before Sodium).
fn deps_first(rows: &[Desc]) -> Vec<usize> {
    fn visit(i: usize, rows: &[Desc], seen: &mut [bool], out: &mut Vec<usize>) {
        if std::mem::replace(&mut seen[i], true) {
            return;
        }
        for dep in &rows[i].dependencies {
            if let Some(j) = rows.iter().position(|d| d.id == *dep) {
                visit(j, rows, seen, out);
            }
        }
        out.push(i);
    }
    let mut out = Vec::with_capacity(rows.len());
    let mut seen = vec![false; rows.len()];
    for i in 0..rows.len() {
        visit(i, rows, &mut seen, &mut out);
    }
    out
}

/// This profile's perf rows whose id ends in one of `ends`, and every row that needs one of them.
fn with_dependents(rows: &[Desc], profile: &Profile, ends: &[&str]) -> Vec<String> {
    let here = |d: &&Desc| matches_profile(d, profile);
    let mut out: Vec<String> =
        rows.iter().filter(here).filter(|d| ends.iter().any(|e| d.id.ends_with(e)) && crate::registry::is_perf_id(&d.id)).map(|d| d.id.clone()).collect();
    loop {
        let more: Vec<String> = rows
            .iter()
            .filter(here)
            .filter(|d| !out.contains(&d.id) && d.dependencies.iter().any(|dep| out.contains(dep)))
            .map(|d| d.id.clone())
            .collect();
        if more.is_empty() {
            return out;
        }
        out.extend(more);
    }
}

/// A Sour jar that draws terrain itself carries this empty file (the 26.3 and 1.21.11 targets' resources).
fn draws_own_terrain(jar: &Path) -> bool {
    zip_text(jar, "sourclient-own-terrain", 64).is_some()
}

/// A mod the player added needs Sodium, or one of the mods that go out with it.
fn needs_sodium(mods: &Path, registry: &[Desc]) -> bool {
    player_mod_needs(mods, registry).iter().any(|m| ["sodium", "sodium-extra", "reeses-sodium-options", "iris"].contains(&m.as_str()))
}

/// [`metal_left_out`] from the saved state, for the Mods tab.
pub fn left_out_for_metal(state: &Value, game_version: &str, loader: &str) -> Vec<String> {
    let rows: Vec<Desc> = state["coreMods"].as_array().map(|a| a.iter().map(Desc::from).collect()).unwrap_or_default();
    let on: Vec<String> = rows.iter().filter(|d| d.enabled).map(|d| d.id.clone()).collect();
    metal_left_out(&rows, &on, &Profile { name: String::new(), game_version: game_version.into(), mod_loader: loader.into(), java_major: 0 })
}

fn matches_profile(d: &Desc, profile: &Profile) -> bool {
    if !d.versions.is_empty() && !d.versions.contains(&profile.game_version) {
        return false;
    }
    let expected = normalize_loader(&d.loader_type);
    expected == "any" || expected == normalize_loader(&profile.mod_loader)
}

/// `String.CASE_INSENSITIVE_ORDER`.
fn case_insensitive_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (a, b): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    for (x, y) in a.iter().zip(b.iter()) {
        if x == y {
            continue;
        }
        let up = |c: u16| char::from_u32(c as u32).map(|c| c.to_uppercase().next().unwrap_or(c) as u32).unwrap_or(c as u32);
        let low = |c: u32| char::from_u32(c).map(|c| c.to_lowercase().next().unwrap_or(c) as u32).unwrap_or(c);
        let (ux, uy) = (up(*x), up(*y));
        if ux == uy {
            continue;
        }
        let (lx, ly) = (low(ux), low(uy));
        if lx != ly {
            return lx.cmp(&ly);
        }
    }
    a.len().cmp(&b.len())
}

fn normalized_algorithm(algorithm: &str) -> String {
    if jjson::java_blank(algorithm) {
        return "SHA-256".into();
    }
    let n = jjson::java_trim(algorithm).to_uppercase().replace('_', "-");
    match n.as_str() {
        "SHA1" => "SHA-1".into(),
        "SHA256" => "SHA-256".into(),
        _ => n,
    }
}

fn supported(algorithm: &str) -> bool {
    let n = normalized_algorithm(algorithm);
    matches!(n.as_str(), "SHA-256" | "SHA-512") || crate::http::digest_supported(&n)
}

/// `isDirectArtifactUrl` / `isManifestUrl`: http(s), and `URI.getPath()` lowercased ends with `ext`.
fn is_url_with_ext(url: &str, ext: &str) -> bool {
    let lower = url.to_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) || url.chars().any(|c| c.is_whitespace()) {
        return false;
    }
    let rest = &url[url.find("//").map(|i| i + 2).unwrap_or(0)..];
    let path = rest.find('/').map(|i| &rest[i..]).unwrap_or("");
    let path = path.split(['?', '#']).next().unwrap_or("");
    percent_decode(path).to_lowercase().ends_with(ext)
}

/// `firstNonBlank`: the first value with text, TRIMMED; "" when none.
fn first_non_blank(values: &[String]) -> String {
    values.iter().find(|v| !jjson::java_blank(v)).map(|v| jjson::java_trim(v).to_string()).unwrap_or_default()
}

/// `Jsons.longValue(value, fallback)`.
fn long_value(value: Option<&J>, fallback: i64) -> i64 {
    match value {
        Some(J::Long(l)) => *l,
        Some(J::Double(d)) => *d as i64,
        Some(v) => jstring(v).parse::<i64>().unwrap_or(fallback),
        None => fallback,
    }
}

/// `Throwable.getMessage()` from the `toString()` jjson reports ("java.lang.X: message").
fn throwable_message(to_string: &str) -> String {
    match to_string.split_once(": ") {
        Some((class, message)) if class.starts_with("java.") && !class.contains(' ') => message.to_string(),
        _ => to_string.to_string(),
    }
}

fn hash(file: &Path, algorithm: &str) -> std::io::Result<String> {
    let mut f = fs::File::open(file)?;
    let mut buf = vec![0u8; 1 << 16];
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    match normalized_algorithm(algorithm).as_str() {
        "SHA-512" => {
            let mut d = Sha512::new();
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                d.update(&buf[..n]);
            }
            Ok(hex(&d.finalize()))
        }
        "SHA-256" => {
            let mut d = Sha256::new();
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                d.update(&buf[..n]);
            }
            Ok(hex(&d.finalize()))
        }
        other => crate::http::digest_file(file, other).map_err(std::io::Error::other),
    }
}

/// `safe`: blank -> "unknown", runs of anything outside [a-zA-Z0-9._-] -> "_".
fn safe(text: &str) -> String {
    if jjson::java_blank(text) {
        return "unknown".into();
    }
    let mut out = String::new();
    let mut in_run = false;
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
            out.push(c);
            in_run = false;
        } else if !in_run {
            out.push('_');
            in_run = true;
        }
    }
    out
}

/// `fileNameFromUrl`: the last segment of `URI.getPath()` (percent-decoded). None = use the fallback.
fn file_name_from_url(url: &str) -> Option<String> {
    let rest = url.split_once(':').map(|(_, r)| r)?;
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let path = match rest.strip_prefix("//") {
        Some(after) => after.find('/').map(|i| &after[i..]).unwrap_or(""),
        None => rest,
    };
    if path.trim().is_empty() {
        return None;
    }
    let last = path.rsplit('/').next().unwrap_or(path);
    Some(percent_decode(last))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| (b as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `copyIfChanged`: skip when the target is a file of the same size and millisecond mtime.
fn copy_if_changed(source: &Path, target: &Path) -> std::io::Result<bool> {
    if let (Ok(s), Ok(t)) = (fs::metadata(source), fs::metadata(target)) {
        if t.is_file() && s.len() == t.len() && millis(&s) == millis(&t) {
            return Ok(false);
        }
    }
    fs::copy(source, target)?;
    Ok(true)
}

fn millis(m: &fs::Metadata) -> i128 {
    m.modified()
        .ok()
        .map(|t| match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_millis() as i128,
            Err(e) => -(e.duration().as_millis() as i128) - if e.duration().subsec_nanos() % 1_000_000 != 0 { 1 } else { 0 },
        })
        .unwrap_or(0)
}

fn is_newer(candidate: &Path, current: &Path) -> bool {
    if !candidate.is_file() {
        return false;
    }
    if !current.is_file() {
        return true;
    }
    match (fs::metadata(candidate), fs::metadata(current)) {
        (Ok(a), Ok(b)) => millis(&a) > millis(&b),
        _ => false,
    }
}

/// `Files.deleteIfExists`: a file, or an empty folder.
fn delete_if_exists(path: &Path) -> std::io::Result<bool> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
        Ok(m) if m.is_dir() => fs::remove_dir(path).map(|_| true),
        Ok(_) => fs::remove_file(path).map(|_| true),
    }
}

/// `readManagedRuntimeFiles`.
pub(crate) fn managed_runtime_files(instance: &Path) -> Vec<String> {
    let lock = instance.join("sourclient").join("core-mods").join("runtime-lock.json");
    let mut out: Vec<String> = vec![];
    if !lock.is_file() {
        return out;
    }
    let Ok(text) = fs::read(&lock).map(|b| String::from_utf8_lossy(&b).into_owned()) else { return out };
    if let Ok(root) = jjson::parse(&text) {
        if let Some(J::List(items)) = root.get("runtimeFiles") {
            for item in items {
                let s = jstring(item);
                if !jjson::java_blank(&s) && !out.contains(&s) {
                    out.push(s);
                }
            }
        }
    }
    out
}

fn jstring(v: &J) -> String {
    match v {
        J::Null => String::new(),
        J::Str(s) => s.clone(),
        J::Bool(b) => b.to_string(),
        J::Long(l) => l.to_string(),
        J::Double(d) => d.to_string(),
        _ => String::new(),
    }
}

fn str_list(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// `Files.newDirectoryStream(dir, "*.jar")` - Windows matches the glob without case.
fn glob_jars(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut out = vec![];
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if file_name(&p).to_lowercase().ends_with(".jar") {
            out.push(p);
        }
    }
    Ok(out)
}

fn zip_text(jar: &Path, entry: &str, limit: u64) -> Option<String> {
    let mut zip = zip::ZipArchive::new(fs::File::open(jar).ok()?).ok()?;
    let f = zip.by_name(entry).ok()?;
    let mut bytes = vec![];
    f.take(limit).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn is_java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r')
}

/// `declaredMcVersion`.
fn declared_mc_version(jar: &Path) -> Option<String> {
    // Unreadable jar: null.
    zip::ZipArchive::new(fs::File::open(jar).ok()?).ok()?;
    if let Some(text) = zip_text(jar, "mcmod.info", u64::MAX) {
        if let Some(v) = find_mcversion(&text) {
            return Some(jjson::java_trim(&v).to_string());
        }
    }
    zip_text(jar, "fabric.mod.json", u64::MAX).and_then(|t| exact_fabric_minecraft(&t))
}

/// `"mcversion"\s*:\s*"([^"]+)"`, first match.
fn find_mcversion(text: &str) -> Option<String> {
    let needle = "\"mcversion\"";
    let mut from = 0;
    while let Some(i) = text[from..].find(needle) {
        let mut rest = &text[from + i + needle.len()..];
        rest = rest.trim_start_matches(is_java_space);
        if let Some(r) = rest.strip_prefix(':') {
            let r = r.trim_start_matches(is_java_space);
            if let Some(r) = r.strip_prefix('"') {
                if let Some(end) = r.find('"') {
                    if end > 0 {
                        return Some(r[..end].to_string());
                    }
                }
            }
        }
        from += i + 1;
    }
    None
}

fn exact_fabric_minecraft(json_text: &str) -> Option<String> {
    let root = jjson::parse(json_text).ok()?;
    let Some(J::Str(range)) = root.get("depends").and_then(|d| d.get("minecraft")) else { return None };
    let mut v = jjson::java_trim(range);
    if let Some(r) = v.strip_prefix('~').or_else(|| v.strip_prefix('=')) {
        v = jjson::java_trim(r);
    }
    let parts: Vec<&str> = v.split('.').collect();
    let ok = (parts.len() == 2 || parts.len() == 3) && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    ok.then(|| v.to_string())
}

/// `fabricModIds`: id + provides.
fn fabric_mod_ids(jar: &Path) -> Vec<String> {
    let mut ids = vec![];
    let Some(text) = zip_text(jar, "fabric.mod.json", u64::MAX) else { return ids };
    let Ok(root) = jjson::parse(&text) else { return ids };
    let id = root.get("id").map(jstring).unwrap_or_default();
    if !jjson::java_blank(&id) {
        ids.push(id);
    }
    if let Some(J::List(items)) = root.get("provides") {
        for p in items {
            let p = jstring(p);
            if !jjson::java_blank(&p) && !ids.contains(&p) {
                ids.push(p);
            }
        }
    }
    ids
}

/// Perf rows that are libraries only: deployed when a player's OWN mod in mods/ depends on them, never otherwise.
/// Nothing Sour ships uses them, and together they cost ~1.2 s of every 1.21.11 boot. (row id, its Fabric mod id).
const ON_DEMAND_LIBS: [(&str, &str); 2] =
    [("perf12111-fzzy-config", "fzzy_config"), ("perf12111-fabric-language-kotlin", "fabric-language-kotlin")];

/// Which on-demand library rows the player's own (unmanaged) jars need. Fzzy Config itself needs Kotlin.
fn on_demand_needed(mods: &Path, registry: &[Desc]) -> Vec<String> {
    let wanted = player_mod_needs(mods, registry);
    let mut rows: Vec<String> = ON_DEMAND_LIBS.iter().filter(|(_, m)| wanted.iter().any(|w| w == m)).map(|(r, _)| r.to_string()).collect();
    if rows.iter().any(|r| r == ON_DEMAND_LIBS[0].0) && !rows.iter().any(|r| r == ON_DEMAND_LIBS[1].0) {
        rows.push(ON_DEMAND_LIBS[1].0.to_string());
    }
    rows
}

/// The mod ids the player's own (unmanaged) jars list under `depends`.
fn player_mod_needs(mods: &Path, registry: &[Desc]) -> Vec<String> {
    let mut wanted: Vec<String> = vec![];
    if mods.is_dir() {
        for jar in glob_jars(mods).unwrap_or_default() {
            let name = file_name(&jar);
            if registry.iter().any(|r| !jjson::java_blank(&r.id) && name.starts_with(&format!("{}-", r.id))) {
                continue;
            }
            for dep in fabric_depends(&jar) {
                if !wanted.contains(&dep) {
                    wanted.push(dep);
                }
            }
        }
    }
    wanted
}

/// The mod ids a jar's fabric.mod.json lists under `depends` (map keys).
fn fabric_depends(jar: &Path) -> Vec<String> {
    let Some(text) = zip_text(jar, "fabric.mod.json", u64::MAX) else { return vec![] };
    let Ok(root) = jjson::parse(&text) else { return vec![] };
    match root.get("depends") {
        Some(J::Map(entries)) => entries.iter().map(|(k, _)| k.clone()).collect(),
        _ => vec![],
    }
}

fn user_fabric_mod_ids(mods: &Path, registry: &[Desc]) -> Vec<String> {
    let mut ids: Vec<String> = vec![];
    if !mods.is_dir() {
        return ids;
    }
    for jar in glob_jars(mods).unwrap_or_default() {
        let name = file_name(&jar);
        let managed = registry.iter().any(|r| !jjson::java_blank(&r.id) && name.starts_with(&format!("{}-", r.id)));
        if !managed {
            for id in fabric_mod_ids(&jar) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    ids
}

/// `Forge189ExtraMods.playerHasOwnCopy`.
fn player_has_own_copy(mods: &Path, mod_id: &str, registry: &[Desc]) -> bool {
    for dir in [mods.to_path_buf(), mods.join("1.8.9")] {
        if !dir.is_dir() {
            continue;
        }
        for jar in glob_jars(&dir).unwrap_or_default() {
            let name = file_name(&jar);
            let managed = registry.iter().any(|r| !jjson::java_blank(&r.id) && name.contains(&r.id));
            if !managed {
                if let Some(text) = zip_text(&jar, "mcmod.info", 256 * 1024) {
                    let squeezed: String = text.chars().filter(|c| !is_java_space(*c)).collect();
                    if squeezed.contains(&format!("\"modid\":\"{mod_id}\"")) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn write_lock(lock: &Path, installed: &[String], files: &[String], warnings: &[String], errors: &[String]) -> std::io::Result<()> {
    fs::create_dir_all(lock.parent().unwrap())?;
    let arr = |v: &[String]| format!("[{}]", v.iter().map(|s| format!("\"{}\"", java_escape(s))).collect::<Vec<_>>().join(","));
    fs::write(
        lock,
        format!(
            "{{\"installedIds\":{},\"runtimeFiles\":{},\"warnings\":{},\"errors\":{}}}",
            arr(installed),
            arr(files),
            arr(warnings),
            arr(errors)
        ),
    )
}

/// `SimpleJson.escape`.
fn java_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 32 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn write_report(report: &Path, ordered: &[Desc], files: &[String], warnings: &[String], errors: &[String], profile: &Profile) -> std::io::Result<()> {
    fs::create_dir_all(report.parent().unwrap())?;
    const NL: &str = "\r\n";
    let mut out = format!("Core SourClient Mods{NL}Profile: {}{NL}Game version: {}{NL}Loader: {}{NL}{NL}", profile.name, profile.game_version, profile.mod_loader);
    out += &format!("Installed runtime files{NL}");
    for f in files {
        out += &format!("- {f}{NL}");
    }
    out += &format!("{NL}Registry{NL}");
    for d in ordered {
        out += &format!(
            "- {} | enabled={} | required={} | type={} | version={}{NL}",
            d.id, d.enabled, d.required, d.source_type, d.resolved_version
        );
    }
    if !warnings.is_empty() {
        out += &format!("{NL}Warnings{NL}");
        for w in warnings {
            out += &format!("- {w}{NL}");
        }
    }
    if !errors.is_empty() {
        out += &format!("{NL}Errors{NL}");
        for e in errors {
            out += &format!("- {e}{NL}");
        }
    }
    fs::write(report, out)
}

/// `Path.resolve` of a forward-slash relative path, one component at a time.
fn join_rel(base: &Path, rel: &str) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in rel.split(['/', '\\']).filter(|s| !s.is_empty()) {
        p.push(part);
    }
    p
}

/// `Path.normalize`: drop `.`, fold `..` lexically.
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

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// VerifiedFiles (cache/verified-mods.tsv): sha \t size \t mtime-ms \t absolute path, keyed by the path.

pub(crate) struct Verified {
    store: PathBuf,
    entries: HashMap<String, [String; 4]>,
    order: Vec<String>,
    dirty: bool,
}

impl Verified {
    pub(crate) fn load(store: &Path) -> Verified {
        let mut v = Verified { store: store.to_path_buf(), entries: HashMap::new(), order: vec![], dirty: false };
        if store.is_file() {
            match fs::read(store).ok().and_then(|b| String::from_utf8(b).ok()) {
                Some(text) => {
                    for line in java_lines(&text) {
                        let parts: Vec<&str> = line.splitn(4, '\t').collect();
                        if parts.len() == 4 && !parts[0].is_empty() && !parts[3].is_empty() {
                            v.put(parts[3].to_string(), [parts[0].into(), parts[1].into(), parts[2].into(), parts[3].into()]);
                        }
                    }
                }
                None => {}
            }
        }
        v
    }
    fn put(&mut self, key: String, entry: [String; 4]) {
        if self.entries.insert(key.clone(), entry).is_none() {
            self.order.push(key);
        }
    }
    fn key(target: &Path) -> String {
        normalize(target).to_string_lossy().into_owned()
    }
    pub(crate) fn known(&self, target: &Path, sha: &str) -> bool {
        let Some(e) = self.entries.get(&Self::key(target)) else { return false };
        if !jjson::java_eq_ignore_case(&e[0], sha) {
            return false;
        }
        match fs::metadata(target) {
            Ok(m) => m.is_file() && e[1] == m.len().to_string() && e[2] == millis(&m).to_string(),
            Err(_) => false,
        }
    }
    fn known_hash(&self, target: &Path) -> Option<String> {
        let e = self.entries.get(&Self::key(target))?;
        self.known(target, &e[0]).then(|| e[0].clone())
    }
    pub(crate) fn remember(&mut self, target: &Path, sha: &str) {
        let Ok(m) = fs::metadata(target) else { return };
        let key = Self::key(target);
        self.put(key.clone(), [sha.to_lowercase(), m.len().to_string(), millis(&m).to_string(), key]);
        self.dirty = true;
    }
    pub(crate) fn save(&self) {
        if !self.dirty {
            return;
        }
        let mut text = String::new();
        for k in &self.order {
            text += &self.entries[k].join("\t");
            text += "\r\n";
        }
        let tmp = self.store.with_file_name(format!("{}.part", file_name(&self.store)));
        let _ = self
            .store
            .parent()
            .map(fs::create_dir_all)
            .unwrap_or(Ok(()))
            .and_then(|_| fs::write(&tmp, text))
            .and_then(|_| fs::rename(&tmp, &self.store));
    }
}

/// `Files.readAllLines`: \n, \r\n and \r all end a line.
fn java_lines(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let b = text.as_bytes();
    let (mut start, mut i) = (0, 0);
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            out.push(&text[start..i]);
            if b[i] == b'\r' && i + 1 < b.len() && b[i + 1] == b'\n' {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    if start < b.len() {
        out.push(&text[start..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fabric_jar(path: &Path, json: &str) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        zip.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut zip, json.as_bytes()).unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn fzzy_and_kotlin_go_in_only_when_a_player_mod_needs_them() {
        let dir = std::env::temp_dir().join(format!("sour-ondemand-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let registry = vec![Desc::from(&serde_json::json!({ "id": "perf12111-fzzy-config" }))];
        // Our own managed copy depends on Kotlin, but it is ours: it must not count as a player's need.
        fabric_jar(&dir.join("perf12111-fzzy-config-fzzy_config-0.7.7.jar"),
            r#"{"id":"fzzy_config","depends":{"fabric-language-kotlin":">=1.12"}}"#);
        fabric_jar(&dir.join("sodiumish.jar"), r#"{"id":"plain","depends":{"fabricloader":"*","minecraft":"1.21.11"}}"#);
        assert!(on_demand_needed(&dir, &registry).is_empty(), "nothing of the player's needs them");

        fabric_jar(&dir.join("players-mod.jar"), r#"{"id":"cool","depends":{"fzzy_config":">=0.7"}}"#);
        let need = on_demand_needed(&dir, &registry);
        assert!(need.contains(&"perf12111-fzzy-config".to_string()));
        assert!(need.contains(&"perf12111-fabric-language-kotlin".to_string()), "fzzy brings Kotlin");

        std::fs::remove_file(dir.join("players-mod.jar")).unwrap();
        fabric_jar(&dir.join("kt-mod.jar"), r#"{"id":"kt","depends":{"fabric-language-kotlin":"*"}}"#);
        assert_eq!(on_demand_needed(&dir, &registry), vec!["perf12111-fabric-language-kotlin".to_string()]);
        assert!(!needs_sodium(&dir, &registry));
        fabric_jar(&dir.join("sodium-addon.jar"), r#"{"id":"addon","depends":{"sodium":"*"}}"#);
        assert!(needs_sodium(&dir, &registry), "the player's own mod keeps Sodium in");
        assert!(!draws_own_terrain(&dir.join("sodium-addon.jar")));
        let own = dir.join("own.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&own).unwrap());
        zip.start_file("sourclient-own-terrain", zip::write::SimpleFileOptions::default()).unwrap();
        zip.finish().unwrap();
        assert!(draws_own_terrain(&own));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Deploys made-up 1.21.11 rows `(id, dependencies)`, each from `<dir>/src/<id>.jar`; a row with no such file fails.
    fn deploy(dir: &Path, rows: &[(&str, &[&str])]) -> (Vec<String>, Outcome) {
        let registry: Vec<Value> = rows
            .iter()
            .map(|(id, deps)| {
                json!({ "id": id, "displayName": id, "required": *id == "sour", "sourceType": "bundled_local", "bundledPath": format!("{id}.jar"),
                    "supportedMcVersions": ["1.21.11"], "loaderType": "fabric", "checksumAlgorithm": "SHA-256", "dependencies": deps })
            })
            .collect();
        let src = dir.join("src").display().to_string();
        let ask = json!({ "instance": dir.join("instance").display().to_string(), "dataDir": dir.join("data").display().to_string(),
            "userDir": src, "codeBase": src, "profile": { "name": "T", "gameVersion": "1.21.11", "modLoader": "Fabric" },
            "registry": registry, "validationErrors": [], "extraModIds": {}, "seedConfigs": {}, "verifyAll": true });
        let out = handle_ask(&ask).unwrap();
        let mut ids: Vec<String> = out.updates.iter().map(|u| u["id"].as_str().unwrap().to_string()).collect();
        ids.sort();
        let mut files: Vec<String> = managed_runtime_files(&dir.join("instance"));
        files.sort();
        assert_eq!(files, ids.iter().map(|id| format!("{id}-{id}.jar")).collect::<Vec<_>>(), "the lock lists the same mods");
        (ids, out)
    }

    #[test]
    fn a_mod_whose_library_failed_stays_out_until_it_downloads() {
        let dir = std::env::temp_dir().join(format!("sour-missinglib-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("instance").join("mods")).unwrap();
        let jar = |id: &str| fabric_jar(&dir.join("src").join(format!("{id}.jar")), &json!({ "id": id.trim_start_matches("perf12111-") }).to_string());
        // "aaa" needs "mid", which needs "zlib": all sort before what they need.
        let rows: &[(&str, &[&str])] = &[
            ("sour", &[]),
            ("perf12111-aaa", &["perf12111-mid"]),
            ("perf12111-mid", &["perf12111-zlib"]),
            ("perf12111-other", &[]),
            ("perf12111-zlib", &[]),
        ];
        for id in ["sour", "perf12111-aaa", "perf12111-mid", "perf12111-other", "perf12111-zlib"] {
            jar(id);
        }
        assert_eq!(deploy(&dir, rows).0.len(), 5, "everything there: everything goes in");

        // The library fails: it and the chain on it go, the rest and the launch stay.
        fs::remove_file(dir.join("src").join("perf12111-zlib.jar")).unwrap();
        let (ids, out) = deploy(&dir, rows);
        assert_eq!((ids, out.error), (vec!["perf12111-other".to_string(), "sour".to_string()], None));
        for (id, lost) in [("perf12111-mid", "perf12111-zlib"), ("perf12111-aaa", "perf12111-mid")] {
            assert!(out.log.iter().any(|l| l.contains(id) && l.contains(&format!("left out this time: {lost} could not"))), "{:?}", out.log);
        }
        let left: Vec<String> = glob_jars(&dir.join("instance/mods/1.21.11")).unwrap_or_default().iter().map(|j| file_name(j)).collect();
        assert!(!left.iter().any(|f| f.contains("mid") || f.contains("aaa") || f.contains("zlib")), "{left:?}");

        // The player's own copy of the library counts, whether ours fails or is skipped for it.
        let own = dir.join("instance").join("mods").join("my-zlib.jar");
        fabric_jar(&own, r#"{"id":"zlib"}"#);
        assert_eq!(deploy(&dir, rows).0, ["perf12111-aaa", "perf12111-mid", "perf12111-other", "sour"]);
        jar("perf12111-zlib");
        assert_eq!(deploy(&dir, rows).0, ["perf12111-aaa", "perf12111-mid", "perf12111-other", "sour"]);
        fs::remove_file(&own).unwrap();
        assert_eq!(deploy(&dir, rows).0.len(), 5, "the library is back, so is the chain");

        // Our own mod failing still stops the launch.
        fs::remove_file(dir.join("src").join("sour.jar")).unwrap();
        assert!(deploy(&dir, rows).1.error.is_some_and(|e| e.contains("sour")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ciderlight_keeps_sodium_and_its_family_out_of_263() {
        let row = |id: &str, ver: &str, deps: &[&str]| {
            Desc::from(&serde_json::json!({ "id": id, "supportedMcVersions": [ver], "loaderType": "fabric", "dependencies": deps }))
        };
        let rows = vec![
            row("mac263-ciderlight", "26.3", &[]),
            row("perf263-sodium", "26.3", &[]),
            row("perf263-sodium-extra", "26.3", &["perf263-sodium"]),
            row("perf263-reeses-sodium-options", "26.3", &["perf263-sodium"]),
            row("perf263-iris", "26.3", &["perf263-sodium"]),
            row("perf263-lithium", "26.3", &[]),
            row("perf263-walksylib", "26.3", &[]),
            row("perf263-complete-shield-fixes", "26.3", &["perf263-walksylib"]),
            row("perf12111-sodium", "1.21.11", &[]),
        ];
        let p263 = Profile { name: "Survival".into(), game_version: "26.3".into(), mod_loader: "fabric".into(), java_major: 25 };
        let all: Vec<String> = rows.iter().map(|d| d.id.clone()).collect();
        let mut out = metal_left_out(&rows, &all, &p263);
        out.sort();
        assert_eq!(
            out,
            ["perf263-complete-shield-fixes", "perf263-iris", "perf263-reeses-sodium-options", "perf263-sodium", "perf263-sodium-extra", "perf263-walksylib"]
        );

        // Ciderlight switched off: Sodium comes back (26.3 on OpenGL).
        let no_cider: Vec<String> = all.iter().filter(|id| *id != "mac263-ciderlight").cloned().collect();
        assert!(metal_left_out(&rows, &no_cider, &p263).is_empty());
        // Our own terrain: only Sodium's family goes, and only for that version.
        let mut own = with_dependents(&rows, &p263, &["-sodium"]);
        own.sort();
        assert_eq!(own, ["perf263-iris", "perf263-reeses-sodium-options", "perf263-sodium", "perf263-sodium-extra"]);
        // 1.21.11 never has Ciderlight in it.
        let p12111 = Profile { name: "M".into(), game_version: "1.21.11".into(), mod_loader: "fabric".into(), java_major: 21 };
        assert!(metal_left_out(&rows, &all, &p12111).is_empty());
    }

    #[test]
    fn replay_module_switch_is_read_from_the_active_profile() {
        let props = "#Sour\nactiveProfileId=profile-a\nprofile.profile-a.module.replay=false\nprofile.profile-b.module.replay=true\n";
        assert!(module_off_in(props, "replay"));
        assert!(!module_off_in(&props.replace("activeProfileId=profile-a", "activeProfileId=profile-b"), "replay"));
        assert!(!module_off_in("activeProfileId=profile-a\n", "replay"), "absent key = default on");
        assert!(!module_off_in("profile.profile-a.module.replay=false\n", "replay"), "no active profile = default on");
        assert!(!module_off_in(props, "replay_indicator"), "another module's key never counts");
        assert!(module_off_in("activeProfileId = profile-a\r\nprofile.profile-a.module.replay = FALSE\r\n", "replay"));
        let dir = std::env::temp_dir().join(format!("sour-replay-off-{}", std::process::id()));
        fs::create_dir_all(dir.join("config")).unwrap();
        assert!(replay_module_off(&dir), "no properties file = off (default off since 20-11)");
        fs::write(dir.join("config").join("sourclient-client.properties"), props).unwrap();
        assert!(replay_module_off(&dir));
        fs::write(dir.join("config").join("sourclient-client.properties"), "activeProfileId=profile-a
").unwrap();
        assert!(replay_module_off(&dir), "no key = off");
        fs::write(dir.join("config").join("sourclient-client.properties"), props.replace("activeProfileId=profile-a", "activeProfileId=profile-b")).unwrap();
        assert!(!replay_module_off(&dir), "stored on = on");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn helpers_match_java() {
        assert!(is_modern_forge("1.20.1") && is_modern_forge("1.13") && !is_modern_forge("1.12.2") && !is_modern_forge("26.2"));
        assert!(!is_modern_forge("1.x") && !is_modern_forge("1") && is_modern_forge("1.13-pre"));
        assert_eq!(safe("1.0.0+mc 1.21/x"), "1.0.0_mc_1.21_x");
        assert_eq!(safe("  "), "unknown");
        assert_eq!(file_name_from_url("https://cdn.modrinth.com/data/a/versions/b/fabric-api-0.1%2B1.21.11.jar?x=1").unwrap(), "fabric-api-0.1+1.21.11.jar");
        assert_eq!(normalized_algorithm(" sha_512 "), "SHA-512");
        assert_eq!(normalized_algorithm("sha256"), "SHA-256");
        assert_eq!(exact_fabric_minecraft(r#"{"depends":{"minecraft":"~1.21.11"}}"#).as_deref(), Some("1.21.11"));
        assert_eq!(exact_fabric_minecraft(r#"{"depends":{"minecraft":">=1.21"}}"#), None);
        assert_eq!(find_mcversion("[{\"modid\":\"x\", \"mcversion\" :\n \"1.8.9\"}]").as_deref(), Some("1.8.9"));
        assert_eq!(case_insensitive_cmp("sour", "Sour"), std::cmp::Ordering::Equal);
        assert_eq!(case_insensitive_cmp("a", "B"), std::cmp::Ordering::Less);
        assert_eq!(java_lines("a\r\nb\rc\n\nd"), vec!["a", "b", "c", "", "d"]);
        #[cfg(windows)]
        assert_eq!(normalize(Path::new(r"C:\a\.\b\..\c")), PathBuf::from(r"C:\a\c"));
        #[cfg(not(windows))]
        assert_eq!(normalize(Path::new("/a/./b/../c")), PathBuf::from("/a/c"));
    }

    /// Each expectation is what java.util.regex's replaceFirst gives on the same input.
    #[test]
    fn leaves_regex_matches_java() {
        let d = "leavesCullingMode = \"DEFAULT\"";
        let t = "leavesCullingMode = \"DEPTH\"";
        let r = |s: &str| leaves_default_to_depth(s);
        assert_eq!(r(&format!("a\r\n{d}  \r\nb")).as_deref(), Some(format!("a\r\n{t}\r\nb").as_str()));
        assert_eq!(r(&format!("a = 1\r{d}\rb = 2\n")).as_deref(), Some(format!("a = 1\r{t}\rb = 2\n").as_str()));
        assert_eq!(r(&format!("{d}\r")).as_deref(), Some(t));
        assert_eq!(r(&format!("{d}\r\r")).as_deref(), Some(format!("{t}\r").as_str()));
        assert_eq!(r(&format!("{d}\rx")).as_deref(), Some(format!("{t}\rx").as_str()));
        assert_eq!(r(&format!("x\u{2028}{d}\t")).as_deref(), Some(format!("x\u{2028}{t}").as_str()));
        assert_eq!(r(&format!("x{d}\n")), None);
        assert_eq!(r(&format!("{d} x\n{d}\n")).as_deref(), Some(format!("{d} x\n{t}\n").as_str()));
        assert_eq!(r("nothing"), None);
    }

    /// Driven by SOUR_PARITY_COREMODS=<cases json>; skipped when unset.
    #[test]
    fn parity_coremods() {
        let Ok(cases) = std::env::var("SOUR_PARITY_COREMODS") else { return };
        let cases: Vec<Value> = serde_json::from_str(&fs::read_to_string(cases).unwrap()).unwrap();
        for case in &cases {
            let out = Path::new(case["out"].as_str().unwrap());
            let mut ask: Value = serde_json::from_str(&fs::read_to_string(case["ask"].as_str().unwrap()).unwrap()).unwrap();
            ask["instance"] = case["instance"].clone();
            ask["dataDir"] = case["dataDir"].clone();
            let answer = match handle_ask(&ask) {
                Ok(o) => {
                    // What the launch does with it: descriptor fields written back, mod-loader.log appended.
                    let mut registry = ask["registry"].as_array().cloned().unwrap_or_default();
                    for u in &o.updates {
                        for d in registry.iter_mut().filter(|d| d["id"] == u["id"]) {
                            for k in ["resolvedVersion", "checksum", "checksumAlgorithm", "fileSizeBytes", "cachePath", "installPath"] {
                                d[k] = u[k].clone();
                            }
                        }
                    }
                    if !o.mod_loader_log.is_empty() {
                        let logs = Path::new(case["dataDir"].as_str().unwrap()).join("logs");
                        fs::create_dir_all(&logs).unwrap();
                        let lines: String = o.mod_loader_log.iter().map(|l| format!("[0000-00-00 00:00:00] {l}\r\n")).collect();
                        use std::io::Write;
                        fs::OpenOptions::new().create(true).append(true).open(logs.join("mod-loader.log")).unwrap().write_all(lines.as_bytes()).unwrap();
                    }
                    json!({ "log": o.log, "error": o.error.unwrap_or_default(), "registry": registry })
                }
                Err(e) => json!({ "declined": e }),
            };
            fs::write(out.join("answer.json"), serde_json::to_string_pretty(&answer).unwrap()).unwrap();
        }
        println!("PARITY ok");
    }
}
