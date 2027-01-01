#![allow(dead_code)]

//! The game command line: JVM arguments, classpath, main class and game arguments.
//!
//! The caller (run.rs) has already decided the two things that install, download or probe a JVM - the
//! version id (which installs Forge/Fabric) and the Java executable (javasel.rs, which runs `java -version`
//! and may need a Temurin download). This takes both as inputs and builds everything else from disk. For
//! 1.8.9 on Java 21 the caller also passes the two staged jars; their flags go on here.

use serde_json::Value;
use std::path::Path;

pub struct Inputs<'a> {
    /// The parsed state.json.
    pub state: &'a Value,
    /// The one in `state` that is started.
    pub profile: &'a Value,
    pub version_id: &'a str,
    pub java_exec: &'a str,
    /// The home the launcher runs under - experiment-jvm-flags.txt lives there.
    pub home: &'a Path,
    /// Overrides `settings.dataDirectory` (the parity run points it at a copy).
    pub data_dir: Option<&'a str>,
    /// The session token as it goes on the line (the parity run passes `<token>`).
    pub token: &'a str,
    pub total_ram_mb: u64,
    pub threads: u32,
    /// 1.8.9 on Java 21: the staged (boot jar, shim jar). None for every other launch.
    pub modern_189: Option<(&'a str, &'a str)>,
}

pub fn build(inp: &Inputs) -> Result<Vec<String>, String> {
    let settings = &inp.state["settings"];
    let profile = inp.profile;
    let game_version = non_blank(jstr(&profile["gameVersion"]), DEFAULT_GAME_VERSION);
    let data_dir = jpath(inp.data_dir.map(str::to_string).unwrap_or_else(|| jstr(&settings["dataDirectory"])).as_str());
    let game_root = join(&data_dir, "minecraft");
    let merged = load_merged(&game_root, inp.version_id)?;
    let instance = join(&join(&data_dir, "instances"), &safe(&profile_name(profile)));
    let natives = join(&instance, "natives");

    let account = active_account(inp.state).ok_or("No signed-in Microsoft account.")?;
    if jstr(&account["type"]).eq_ignore_ascii_case("Local") {
        return Err("No signed-in Microsoft account.".into());
    }
    let vars = launch_vars(&merged, &game_root, &instance, &natives, account, inp.token);

    let mut command = command_prefix(inp.java_exec);
    let mut jvm = jvm_args(inp, profile, &game_version, &merged, &vars);
    if let Some((boot, shim)) = inp.modern_189 {
        // Drop the Java-8-only flags, then the Java 21 flags in front.
        jvm.retain(|a| a != "-XX:-UseBiasedLocking" && a != "-XX:+UseBiasedLocking");
        let mut flags: Vec<String> = MODERN_189_OPENS.iter().map(|p| format!("--add-opens={p}=ALL-UNNAMED")).collect();
        if cfg!(target_os = "macos") {
            // LWJGL 2's Sys.openURL on a Mac calls com.apple.eio.FileManager, which Java 9+ no longer exports.
            flags.push("--add-exports=java.desktop/com.apple.eio=ALL-UNNAMED".into());
        }
        flags.push(format!("-Xbootclasspath/a:{}", jpath(boot)));
        flags.push("-Djava.system.class.loader=sourclient.boot.ModernSystemLoader".into());
        flags.push(format!("-Dsour.boot.prepend={}", jpath(shim)));
        flags.push("-Djava.security.manager=allow".into());
        flags.push("-XX:+IgnoreUnrecognizedVMOptions".into());
        flags.extend(jvm);
        jvm = flags;
    }
    let legacy = !merged.legacy_args.trim().is_empty();
    let join = join_server();
    // Quick join into a WORLD on an old version: there is no game argument for it, so the mod opens it from the title
    // screen (SourJoinWorld, 1.8.9). A JVM flag, so it is in front of the main class.
    if let (Some(world), true) = (join.as_deref().and_then(|j| j.strip_prefix(WORLD_PREFIX)), legacy) {
        jvm.push(format!("-Dsour.joinWorld={world}"));
    }
    jvm.extend(crate::perfshare::launch_flag(settings, inp.home));
    command.extend(jvm);
    command.push(merged.main_class.clone());
    command.extend(game_args(profile, &merged, &vars, &jstr(&settings["gameResolution"])));
    if let Some(server) = join {
        if legacy && !server.starts_with(WORLD_PREFIX) {
            // 1.8.9's --server never connected under Sour's own title screen (a friend's Join only
            // launched the game). The mod joins from a file instead (SourJoinServer) - the same file a game that
            // is already open is handed, so there is one path.
            if let Err(e) = write_join_request(&instance, &server) {
                crate::slog!("[launch] could not hand the game its server: {e}");
            }
        } else {
            command.extend(join_args(&server, legacy));
        }
    }
    Ok(command)
}

/// The file the mod's SourJoinServer (1.8.9, 1.21.11, 26.3) reads about once a second and then deletes:
/// `<game dir>/sourclient/join-server.txt`, holding `host` or `host:port`.
pub fn write_join_request(instance: &str, server: &str) -> Result<(), String> {
    let server = server.trim();
    if !is_server_address(server) {
        return Err(format!("not a server address: {server}"));
    }
    let dir = std::path::Path::new(instance).join("sourclient");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // written aside and renamed in, so the game never reads half an address
    let part = dir.join("join-server.txt.part");
    std::fs::write(&part, server.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&part, dir.join("join-server.txt")).map_err(|e| e.to_string())
}

/// Quick join (Home widget): the server the NEXT launch goes straight into. Set by `launch.start {server}`,
/// cleared when that launch ends, so a plain Play afterwards opens the menu as usual.
static JOIN: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn set_join_server(server: Option<String>) {
    *JOIN.lock().unwrap() = server.map(|s| s.trim().to_string()).filter(|s| {
        s.strip_prefix(WORLD_PREFIX).map_or_else(|| is_server_address(s), is_world_folder)
    });
}

/// A quick join into a singleplayer world arrives as `world:<saves folder name>`.
const WORLD_PREFIX: &str = "world:";

/// A saves folder name, one path segment: no separators, no `..`, no control characters. It is passed as its own
/// argument (never through a shell), so this only keeps it inside `saves`.
pub fn is_world_folder(s: &str) -> bool {
    !s.is_empty() && s.len() <= 255 && s != "." && s != ".." && !s.contains(['/', '\\', ':'])
        && !s.chars().any(|c| c.is_control())
}

fn join_server() -> Option<String> {
    JOIN.lock().unwrap().clone()
}

/// host or host:port, letters/digits/dots/dashes only - it goes on a command line.
fn is_server_address(s: &str) -> bool {
    let (host, port) = s.rsplit_once(':').map_or((s, None), |(h, p)| (h, Some(p)));
    !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && port.map_or(true, |p| p.parse::<u16>().is_ok())
}

/// Old versions (minecraftArguments, up to 1.12) take --server/--port; 1.20+ takes --quickPlayMultiplayer.
fn join_args(server: &str, legacy: bool) -> Vec<String> {
    if let Some(world) = server.strip_prefix(WORLD_PREFIX) {
        // 1.20+ opens it itself; an old version gets the JVM flag instead (see the command build)
        return if legacy { Vec::new() } else { vec!["--quickPlaySingleplayer".into(), world.into()] };
    }
    if legacy {
        let (host, port) = server.rsplit_once(':').unwrap_or((server, "25565"));
        vec!["--server".into(), host.into(), "--port".into(), port.into()]
    } else {
        vec!["--quickPlayMultiplayer".into(), server.into()]
    }
}

#[cfg(test)]
mod join_tests {
    use super::*;
    #[test]
    fn join_args_by_era() {
        assert_eq!(join_args("mc.hypixel.net", true), vec!["--server", "mc.hypixel.net", "--port", "25565"]);
        assert_eq!(join_args("as.minemen.club:25566", true), vec!["--server", "as.minemen.club", "--port", "25566"]);
        assert_eq!(join_args("mc.hypixel.net", false), vec!["--quickPlayMultiplayer", "mc.hypixel.net"]);
        assert_eq!(join_args("world:New World", false), vec!["--quickPlaySingleplayer", "New World"]);
        assert!(join_args("world:New World", true).is_empty());
        assert!(is_world_folder("My World (2)") && !is_world_folder("..") && !is_world_folder("a/b") && !is_world_folder("a\\b"));
        assert!(is_server_address("play.pika-network.net"));
        assert!(!is_server_address("a b"));
        assert!(!is_server_address("x;calc"));
        assert!(!is_server_address("host:99999"));
    }

    #[test]
    fn join_request_file() {
        let dir = std::env::temp_dir().join(format!("sour-join-{}", std::process::id()));
        let inst = dir.to_string_lossy().to_string();
        write_join_request(&inst, " mc.hypixel.net ").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("sourclient").join("join-server.txt")).unwrap(), "mc.hypixel.net");
        write_join_request(&inst, "as.minemen.club:25566").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("sourclient").join("join-server.txt")).unwrap(), "as.minemen.club:25566");
        assert!(write_join_request(&inst, "x;calc").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

const MODERN_189_OPENS: [&str; 12] = [
    "java.base/java.lang", "java.base/java.lang.reflect", "java.base/java.lang.invoke", "java.base/java.util",
    "java.base/java.io", "java.base/java.net", "java.base/java.nio", "java.base/sun.nio.ch",
    "java.base/jdk.internal.loader", "java.base/java.security", "java.base/sun.security.util",
    "java.desktop/sun.awt",
];

/// `launch.shadow`: a command (token masked) plus the state it was built from; build ours from the same
/// inputs and log whether they match. Never touches the launch itself.
pub fn shadow_compare(message: &Value) {
    let profile = message["profile"].as_str().unwrap_or("");
    let java: Vec<String> = message["command"]
        .as_array()
        .map(|a| a.iter().map(jstr).collect())
        .unwrap_or_default();
    let boot = message["boot"].as_str().unwrap_or("");
    let shim = message["shim"].as_str().unwrap_or("");
    let home = crate::install::home();
    let started = std::time::Instant::now();
    let built = build(&Inputs {
        state: &message["state"],
        profile: message["state"]["profiles"].as_array().and_then(|l| l.iter().find(|p| profile_name(p) == profile)).unwrap_or(&Value::Null),
        version_id: message["version"].as_str().unwrap_or(""),
        java_exec: message["java"].as_str().unwrap_or(""),
        home: &home,
        data_dir: None,
        token: message["token"].as_str().unwrap_or(""),
        total_ram_mb: total_ram_mb(),
        threads: threads(),
        modern_189: (!boot.is_empty()).then_some((boot, shim)),
    });
    let ms = started.elapsed().as_millis();
    match built {
        Err(e) => crate::slog!("[parity] launch {profile:?}: Rust could not build ({e})"),
        Ok(rust) if rust == java => {
            crate::slog!("[parity] launch {profile:?}: identical, {} args ({ms} ms)", java.len())
        }
        Ok(rust) => {
            let differ = (0..java.len().max(rust.len())).filter(|&i| java.get(i) != rust.get(i)).count();
            crate::slog!("[parity] launch {profile:?}: DIFFERS in {differ} of {}/{} args", java.len(), rust.len());
            for i in (0..java.len().max(rust.len())).filter(|&i| java.get(i) != rust.get(i)).take(6) {
                crate::slog!("[parity]   [{i}] java: {}", java.get(i).map(String::as_str).unwrap_or("<none>"));
                crate::slog!("[parity]   [{i}] rust: {}", rust.get(i).map(String::as_str).unwrap_or("<none>"));
            }
        }
    }
}

// ---- version json ----------------------------------------------------------------------------

const DEFAULT_GAME_VERSION: &str = "1.8.9";

pub struct Merged {
    pub id: String,
    pub main_class: String,
    pub assets: String,
    pub kind: String,
    pub legacy_args: String,
    pub arguments: Value,
    pub asset_index: Value,
    pub libraries: Vec<Value>,
    pub chain: Vec<String>,
    /// `javaVersion.majorVersion`, 0 when the json does not say.
    pub java_major: u32,
}

/// The merged version json: parents first, libraries and arguments.* concatenated, the rest overwritten.
/// Reads only what is on disk - a missing json is an error here, never a download.
pub(crate) fn load_merged(game_root: &str, version_id: &str) -> Result<Merged, String> {
    let mut acc = serde_json::Map::new();
    let mut chain = Vec::new();
    load_recursive(game_root, version_id, &mut acc, &mut chain, 0)?;
    let root = Value::Object(acc);
    Ok(Merged {
        id: jstr(&root["id"]),
        main_class: jstr(&root["mainClass"]),
        assets: jstr(&root["assets"]),
        kind: jstr(&root["type"]),
        legacy_args: jstr(&root["minecraftArguments"]),
        arguments: map_or_empty(&root["arguments"]),
        asset_index: map_or_empty(&root["assetIndex"]),
        // Apple chip: 1.8.9 runs native arm64, so its Intel-only LWJGL 2 natives are swapped (armlwjgl.rs).
        libraries: if crate::armlwjgl::APPLE_CHIP { crate::armlwjgl::for_apple_chip(list(&root["libraries"])) } else { list(&root["libraries"]) },
        chain,
        java_major: match &root["javaVersion"]["majorVersion"] {
            Value::Number(n) => n.as_f64().map(|f| f as u32).unwrap_or(0),
            Value::String(s) => s.trim().parse::<f64>().map(|f| f as u32).unwrap_or(0),
            _ => 0,
        },
    })
}

fn load_recursive(
    game_root: &str,
    id: &str,
    acc: &mut serde_json::Map<String, Value>,
    chain: &mut Vec<String>,
    depth: usize,
) -> Result<(), String> {
    if depth > 16 {
        return Err("inheritsFrom loop".into());
    }
    let file = join(&join(&join(game_root, "versions"), id), &format!("{id}.json"));
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e} (Rust reads only installed versions)"))?;
    let current: Value = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
    let parent = jstr(&current["inheritsFrom"]);
    if !parent.trim().is_empty() {
        load_recursive(game_root, &parent, acc, chain, depth + 1)?;
    }
    if let Value::Object(map) = current {
        for (key, value) in map {
            match key.as_str() {
                "libraries" => {
                    let mut merged = list(acc.get("libraries").unwrap_or(&Value::Null));
                    merged.extend(list(&value));
                    acc.insert(key, Value::Array(merged));
                }
                "arguments" => {
                    let mut merged = match acc.get("arguments") {
                        Some(Value::Object(m)) => m.clone(),
                        _ => serde_json::Map::new(),
                    };
                    if let Value::Object(cur) = value {
                        for (k, v) in cur {
                            let mut items = list(merged.get(&k).unwrap_or(&Value::Null));
                            items.extend(list(&v));
                            merged.insert(k, Value::Array(items));
                        }
                    }
                    acc.insert(key, Value::Object(merged));
                }
                _ => {
                    acc.insert(key, value);
                }
            }
        }
    }
    chain.push(id.to_string());
    Ok(())
}

// ---- variables -------------------------------------------------------------------------------

fn launch_vars(
    merged: &Merged,
    game_root: &str,
    instance: &str,
    natives: &str,
    account: &Value,
    token: &str,
) -> Vec<(&'static str, String)> {
    let assets = join(game_root, "assets");
    let asset_name = if merged.assets.trim().is_empty() { jstr(&merged.asset_index["id"]) } else { merged.assets.clone() };
    vec![
        ("${natives_directory}", natives.to_string()),
        ("${launcher_name}", "SourClient".into()),
        ("${launcher_version}", "2.0.0".into()),
        ("${classpath}", classpath(game_root, merged)),
        ("${classpath_separator}", CP_SEP.into()),
        ("${library_directory}", join(game_root, "libraries")),
        ("${auth_player_name}", non_blank(jstr(&account["displayName"]), "Unnamed Account")),
        ("${version_name}", merged.id.clone()),
        ("${game_directory}", instance.to_string()),
        ("${assets_root}", assets.clone()),
        ("${assets_index_name}", asset_name),
        ("${auth_uuid}", jstr(&account["uuid"])),
        ("${auth_access_token}", token.to_string()),
        ("${clientid}", jstr(&account["id"])),
        ("${auth_xuid}", jstr(&account["xuid"])),
        ("${user_type}", "msa".into()),
        ("${version_type}", if merged.kind.trim().is_empty() { "custom".into() } else { merged.kind.clone() }),
        ("${user_properties}", "{}".into()),
        ("${game_assets}", assets),
        ("${auth_session}", token.to_string()),
    ]
}

/// Every variable in insertion order, plain substring replace - the order matters.
fn replace_vars(input: &str, vars: &[(&str, String)]) -> String {
    let mut out = input.to_string();
    for (key, value) in vars {
        out = out.replace(key, value);
    }
    out
}

fn var<'a>(vars: &'a [(&str, String)], key: &str) -> &'a str {
    vars.iter().find(|(k, _)| *k == key).map(|(_, v)| v.as_str()).unwrap_or("")
}

// ---- jvm arguments ---------------------------------------------------------------------------

fn jvm_args(inp: &Inputs, profile: &Value, game_version: &str, merged: &Merged, vars: &[(&str, String)]) -> Vec<String> {
    let max = int_or(&profile["maxRamMb"], 4096);
    let min = int_or(&profile["minRamMb"], 1024);
    let mut args = heap_args(game_version, max, min, inp.total_ram_mb, inp.threads);
    args.extend(tokenize(&extra_java_args_for(profile, game_version, inp.modern_189.is_some(), inp.total_ram_mb)));
    args.extend(experiment_flags(inp.home));
    // Java4Shell (CVE-2026-114938, OpenJDK advisory 17-11-2026, https://www.cve.org/CVERecord?id=CVE-2026-114938):
    // the AVX-512 Base64 decode intrinsic can write out of bounds on Ice Lake+ / Zen 4+ CPUs.
    // Turning the intrinsic off is the vendors' own mitigation and costs nothing a game notices.
    // Java 8 has neither the bug nor the flag (and would refuse to start on an unknown -XX), so only where the
    // version asks for 11+ or 1.8.9 runs on the bundled Java 21.
    if inp.modern_189.is_some() || merged.java_major >= 11 {
        args.push("-XX:-UseBASE64Intrinsics".into());
    }

    let metadata_jvm = list(&merged.arguments["jvm"]);
    if metadata_jvm.is_empty() {
        args.push(format!("-Djava.library.path={}", var(vars, "${natives_directory}")));
        args.push("-cp".into());
        args.push(var(vars, "${classpath}").to_string());
    } else {
        for arg in &metadata_jvm {
            args.extend(argument_object(arg, vars));
        }
    }
    dedupe_classpath(args)
}

/// The heap flags for the memory slider.
pub fn heap_args(game_version: &str, slider_mb: i64, profile_min_mb: i64, total_ram_mb: u64, threads: u32) -> Vec<String> {
    let max = slider_mb.max(512);
    let mut extra = Vec::new();
    let initial = if game_version.starts_with("1.8") {
        max.min(legacy_pinned_mb(total_ram_mb))
    } else if (total_ram_mb > 0 && total_ram_mb < 11000) || (threads > 0 && threads <= 4) {
        let modern = runs_on_modern_java(game_version);
        if modern {
            extra.push("-XX:MinHeapFreeRatio=10".to_string());
            extra.push("-XX:MaxHeapFreeRatio=30".to_string());
            extra.push("-XX:G1PeriodicGCInterval=30000".to_string());
        }
        max.min(if modern { 2048 } else { 1024 })
    } else {
        max.min(profile_min_mb.max(256))
    };
    let mut out = vec![format!("-Xms{initial}M"), format!("-Xmx{max}M")];
    out.extend(extra);
    out
}

fn legacy_pinned_mb(total: u64) -> i64 {
    match total {
        t if t >= 15000 => 4096,
        t if t >= 11000 => 3584,
        t if t >= 7500 => 3072,
        t if t >= 5500 => 2048,
        t if t >= 3500 => 1536,
        t if t >= 1 => 1024,
        _ => 2048,
    }
}

/// The version runs on a modern Java (1.17+, or any non-`1.` version).
pub fn runs_on_modern_java(version: &str) -> bool {
    if version.trim().is_empty() {
        return false;
    }
    if !version.starts_with("1.") {
        return version.chars().next().is_some_and(|c| c.is_ascii_digit());
    }
    let parts: Vec<&str> = version.split(['.', '-']).collect();
    parts.len() > 1 && parts[1].parse::<i64>().map(|n| n >= 17).unwrap_or(false)
}

const MODERN_PAUSE_FLAGS: &str = "-XX:-ClassUnloadingWithConcurrentMark -XX:MetaspaceSize=512M";
/// 26.3 too: on G1 its young pauses reached 20 ms, which showed up as frame spikes. Java 25 there: ZGC is generational
/// anyway, and `-XX:+ZGenerational` is only an "obsolete" warning.
fn zgc_version(version: &str) -> bool {
    version == "1.21.11" || version == "26.3"
}
/// Pause target 10 ms (was 50).
const LEGACY_G1: &str = "-XX:+UseG1GC -XX:MaxGCPauseMillis=10 -XX:G1HeapRegionSize=8M -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:SurvivorRatio=32 -XX:MaxTenuringThreshold=1 -XX:-UseBiasedLocking -XX:+ParallelRefProcEnabled";
const MODERN_G1: &str = "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=37 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC";
const MODERN_ZGC: &str = "-XX:+UseZGC -XX:+ZGenerational -XX:+DisableExplicitGC";
/// 1.8.9 on Java 21 (the profile's opt-in; Java 8 has no ZGC and keeps LEGACY_G1). Flyworld, Vulkan, 100 s,
/// frames over 4 ms: full machine G1 40 (25 young pauses of ~13 ms) vs ZGC 29 (none); 4 cores + 2 GB heap G1 1,800
/// (42 pauses of ~26 ms, ~1,300 fps) vs ZGC 244 / 423 (none, ~2,200 fps); Hypixel lobby about even, ZGC fps a little
/// higher. ZCollectionIntervalMajor=30: off-heap chunk buffers are only freed by a collection that reaches them, and
/// young ZGC cycles never do - without it a few world joins ran out of direct memory. Same heap shape as 1.21.11.
const LEGACY_ZGC: &str = "-XX:+UseZGC -XX:+ZGenerational -XX:+DisableExplicitGC -XX:ZCollectionIntervalMajor=30";
const OLD_LEGACY_G1_V1: &str = "-XX:+UseG1GC -XX:+UnlockExperimentalVMOptions -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=32M";
const OLD_MODERN_G1_V1: &str = "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=37 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch";
const OLD_LEGACY_G1_V2: &str = "-XX:+UseG1GC -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=8M -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:SurvivorRatio=32 -XX:MaxTenuringThreshold=1 -XX:-UseBiasedLocking -XX:+ParallelRefProcEnabled";
/// The previous set (pause target 50): new profiles were stored with it verbatim.
const OLD_LEGACY_G1_V3: &str = "-XX:+UseG1GC -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=8M -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:SurvivorRatio=32 -XX:MaxTenuringThreshold=1 -XX:-UseBiasedLocking -XX:+ParallelRefProcEnabled";

/// The default GC flags for a version.
fn default_args(version: &str) -> &'static str {
    if version.starts_with("1.8") || version.starts_with("1.12") {
        LEGACY_G1
    } else if zgc_version(version) {
        MODERN_ZGC
    } else {
        MODERN_G1
    }
}

/// On the ZGC default the heap grows when the game needs it and shrinks again instead of being preallocated.
/// Start at 512 MB, keep under 5/6 of the slider unless it really needs the rest, hand freed memory back after
/// 30 s instead of ZGC's 5 min. Tested on an i5-2400 at a 3 GB slider: ~1 GB free -> 2.6 GB with Discord open,
/// 4 GB free after leaving a server, one 1 s dip with shaders; a 2 GB soft cap collected too often.
/// Later on the line than the heap flags, so these win; the box's own text still comes after and wins over both.
/// `cap_mb` is the profile's own "Clean up memory at" (`gcCapMb`, for PCs with 8 GB or less): 0 keeps 5/6 of the
/// slider capped at 1.5 GB, anything else is clamped to 512 MB..the slider so it can never ask for more than -Xmx allows.
/// The 1.5 GB cap is only for machines under 16 GB (`ROOMY_RAM_MB`). On a 16 GB Mac with a
/// 4 GB slider it cost ~12% on the 1% lows and doubled the clean-ups; it is there for 8 GB PCs, which keep it. `total_ram_mb` 0 (unknown) keeps the cap.
pub fn zgc_heap_args(version: &str, slider_mb: i64, cap_mb: i64, total_ram_mb: u64) -> String {
    if !zgc_version(version) {
        return String::new();
    }
    zgc_heap(slider_mb, cap_mb, total_ram_mb)
}

/// 16 GB machines report a little under 16384 MB; same line as `legacy_pinned_mb`'s top step.
const ROOMY_RAM_MB: u64 = 15000;

fn zgc_heap(slider_mb: i64, cap_mb: i64, total_ram_mb: u64) -> String {
    let max = slider_mb.max(512);
    let auto = if total_ram_mb >= ROOMY_RAM_MB { max * 5 / 6 } else { (max * 5 / 6).min(1536) };
    let soft = if cap_mb > 0 { cap_mb.clamp(512, max) } else { auto };
    format!("-Xms{}M -XX:SoftMaxHeapSize={}M -XX:ZUncommitDelay=30", max.min(512), soft)
}

#[cfg(test)]
fn extra_java_args(profile: &Value, version: &str) -> String {
    extra_java_args_for(profile, version, false, 8000)
}

/// The profile's extra JVM arguments, or the defaults when its box is empty. `modern_189`: 1.8.9 running on
/// Java 21, which defaults to LEGACY_ZGC.
fn extra_java_args_for(profile: &Value, version: &str, modern_189: bool, total_ram_mb: u64) -> String {
    let boxed = jstr(&profile["extraJavaArgs"]);
    // A smaller -Xmx in the box wins over the slider, and Java will not start with SoftMaxHeapSize above -Xmx.
    let slider = int_or(&profile["maxRamMb"], 4096);
    let heap_max = boxed_xmx_mb(&boxed).map_or(slider, |mb| mb.min(slider));
    let defaults = || {
        if modern_189 {
            let heap = zgc_heap(heap_max, int_or(&profile["gcCapMb"], 0), total_ram_mb);
            return format!("{LEGACY_ZGC} {heap}");
        }
        let heap = zgc_heap_args(version, heap_max, int_or(&profile["gcCapMb"], 0), total_ram_mb);
        if heap.is_empty() { default_args(version).to_string() } else { format!("{} {heap}", default_args(version)) }
    };
    let mut args = if boxed.trim().is_empty() {
        defaults()
    } else {
        let trimmed = boxed.trim();
        // A seeded profile stores the ZGC set verbatim in the box; that is our default, not a choice.
        let upgrade = trimmed == OLD_LEGACY_G1_V1
            || trimmed == OLD_MODERN_G1_V1
            || trimmed == OLD_LEGACY_G1_V2
            || trimmed == OLD_LEGACY_G1_V3
            || ((trimmed == MODERN_G1 || trimmed == MODERN_ZGC) && zgc_version(version))
            // StateStore writes the G1 default into a new 1.8.9 profile's box; on Java 21 that is not a choice either.
            || (modern_189 && trimmed == LEGACY_G1);
        if upgrade {
            defaults()
        } else if !chooses_collector(&boxed) {
            format!("{} {}", defaults(), boxed)
        } else {
            boxed
        }
    };
    if runs_on_modern_java(version) {
        args = format!("{MODERN_PAUSE_FLAGS} {args}");
    }
    args
}

/// The last `-Xmx` in the Java arguments box, in MB (Java takes the last one). None when there is none it can read.
fn boxed_xmx_mb(args: &str) -> Option<i64> {
    let value = tokenize(args).into_iter().rev().find_map(|t| t.strip_prefix("-Xmx").map(str::to_lowercase))?;
    let digits = value.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let n: i64 = digits.parse().ok()?;
    match &value[digits.len()..] {
        "" => Some(n >> 20),
        "k" => Some(n >> 10),
        "m" => Some(n),
        "g" => n.checked_mul(1024),
        "t" => n.checked_mul(1024 * 1024),
        _ => None,
    }
}

/// `choosesCollector`: `-XX:\+Use\w*GC\b`.
fn chooses_collector(args: &str) -> bool {
    let bytes = args.as_bytes();
    let mut from = 0;
    while let Some(at) = args[from..].find("-XX:+Use") {
        let start = from + at + "-XX:+Use".len();
        let mut end = start;
        while end < bytes.len() && is_word(bytes[end]) {
            end += 1;
        }
        // \w* is greedy then backtracks: any "GC" inside the run followed by a non-word (or the run's end).
        let run = &args[start..end];
        if run.ends_with("GC") {
            return true;
        }
        // A "GC" earlier in the run is followed by a word char, so \b fails there.
        from = start;
    }
    false
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// `~/SourClientData/settings/experiment-jvm-flags.txt`: expired = deleted and ignored.
fn experiment_flags(home: &Path) -> Vec<String> {
    let file = home.join("SourClientData").join("settings").join("experiment-jvm-flags.txt");
    let Ok(text) = std::fs::read_to_string(&file) else { return Vec::new() };
    let lines: Vec<&str> = text.lines().collect();
    let expires = experiment_expiry(&lines);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    if expires > 0 && now > expires {
        let _ = std::fs::remove_file(&file);
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in lines {
        let t = line.trim();
        if !t.is_empty() && !t.starts_with('#') && !starts_with_ci(t, "expires=") {
            out.extend(tokenize(t));
        }
    }
    out
}

fn experiment_expiry(lines: &[&str]) -> i64 {
    for line in lines {
        let mut t = line.trim();
        if let Some(rest) = t.strip_prefix('#') {
            t = rest.trim();
        }
        if starts_with_ci(t, "expires=") {
            return t[8..].trim().parse().unwrap_or(0);
        }
    }
    0
}

fn starts_with_ci(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len() && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

fn dedupe_classpath(args: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        if arg == "-cp" || arg == "-classpath" {
            out.push("-cp".to_string());
            if let Some(next) = it.next() {
                out.push(next);
            }
        } else {
            out.push(arg);
        }
    }
    out
}

// ---- game arguments --------------------------------------------------------------------------

fn game_args(profile: &Value, merged: &Merged, vars: &[(&str, String)], resolution: &str) -> Vec<String> {
    let legacy = !merged.legacy_args.trim().is_empty();
    let mut args: Vec<String> = if legacy {
        tokenize(&merged.legacy_args).iter().map(|t| replace_vars(t, vars)).collect()
    } else {
        list(&merged.arguments["game"]).iter().flat_map(|a| argument_object(a, vars)).collect()
    };
    let fullscreen = profile["fullscreen"].as_bool().unwrap_or(false);
    if fullscreen {
        add_fullscreen_flag(&mut args, legacy);
    }
    if let Some((w, h)) = parse_resolution(resolution) {
        if !fullscreen && !args.iter().any(|a| a == "--width") {
            args.extend(["--width".into(), w.to_string(), "--height".into(), h.to_string()]);
        }
    }
    args
}

/// `addFullscreenFlag`: `--fullscreen` goes first. On the legacy (`minecraftArguments`) versions - Forge 1.8.9 / 1.12.2 -
/// it carries a value, `--fullscreen true`. Forge's FMLTweaker holds a `-`-argument until the next token: a plain token
/// is its value, but another `-`-argument stores the held one with "" and is itself THROWN AWAY (javap: the held key
/// becomes `put()`'s return, null). A bare `--fullscreen` last was dropped; a bare one first ate `--username`,
/// so every default 1.8.9 launch in 1.2.13 came up as Minecraft's own `Player<n>` and servers refused it.
/// With its own value nothing after it is touched, and Minecraft's parser ignores the stray `true`.
fn add_fullscreen_flag(args: &mut Vec<String>, legacy: bool) {
    if args.iter().any(|a| a == "--fullscreen") {
        return;
    }
    if legacy {
        args.splice(0..0, ["--fullscreen".to_string(), "true".to_string()]);
    } else {
        args.insert(0, "--fullscreen".into());
    }
}

/// "1280x720" (spaces round the x allowed), 320x240..16384 each, else none.
pub fn parse_resolution(text: &str) -> Option<(i32, i32)> {
    let lower = text.trim().to_lowercase();
    let parts: Vec<&str> = lower.split('x').map(str::trim).collect();
    if parts.len() != 2 {
        return None;
    }
    let w: i32 = java_parse_int(parts[0])?;
    let h: i32 = java_parse_int(parts[1])?;
    ((320..=16384).contains(&w) && (240..=16384).contains(&h)).then_some((w, h))
}

/// Integer.parseInt: optional sign, ASCII digits, nothing else.
fn java_parse_int(text: &str) -> Option<i32> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn argument_object(arg: &Value, vars: &[(&str, String)]) -> Vec<String> {
    match arg {
        Value::String(s) => vec![replace_vars(s, vars)],
        Value::Object(map) => {
            if !passes_rules(&list(map.get("rules").unwrap_or(&Value::Null))) {
                return Vec::new();
            }
            match map.get("value") {
                Some(Value::String(s)) => vec![replace_vars(s, vars)],
                Some(value) => list(value).iter().map(|v| replace_vars(&jstr(v), vars)).collect(),
                None => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

/// The library's rules allow it on this platform.
pub(crate) fn library_allowed(lib: &Value) -> bool {
    passes_rules(&list(&lib["rules"]))
}

/// Os name only; any `features` rule never applies (no demo, no custom resolution).
fn passes_rules(rules: &[Value]) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        let mut applies = true;
        if let Value::Object(os) = &rule["os"] {
            let name = jstr(os.get("name").unwrap_or(&Value::Null));
            if !os.is_empty() && !name.trim().is_empty() {
                applies = name == OS_NAME;
            }
        }
        if let Value::Object(features) = &rule["features"] {
            if !features.is_empty() {
                applies = false;
            }
        }
        if applies {
            allowed = jstr(&rule["action"]) == "allow";
        }
    }
    allowed
}

/// Minecraft's rule and natives name for this platform.
#[cfg(windows)]
const OS_NAME: &str = "windows";
#[cfg(target_os = "macos")]
const OS_NAME: &str = "osx";
#[cfg(not(any(windows, target_os = "macos")))]
const OS_NAME: &str = "linux";
const ARCH: &str = "64";

// ---- classpath -------------------------------------------------------------------------------

fn classpath(game_root: &str, merged: &Merged) -> String {
    let libraries = join(game_root, "libraries");
    let patched_root = join(game_root, "libraries-sour-patched");
    let mut entries: Vec<String> = Vec::new();
    let add = |entry: String, entries: &mut Vec<String>| {
        if !entries.contains(&entry) {
            entries.push(entry);
        }
    };
    for lib in &merged.libraries {
        if !passes_rules(&list(&lib["rules"])) {
            continue;
        }
        if let Some(path) = library_artifact_path(lib) {
            let jar = join(&libraries, &path);
            add(lwjgl_patched(&jar, &patched_root, &path), &mut entries);
        }
    }
    if !merged.main_class.to_lowercase().contains("bootstraplauncher") {
        let versions = join(game_root, "versions");
        for id in &merged.chain {
            let jar = join(&join(&versions, id), &format!("{id}.jar"));
            if Path::new(&jar).exists() {
                add(jar, &mut entries);
            }
        }
    }
    entries.join(CP_SEP)
}

/// `File.pathSeparator`: what a JVM splits `-cp` on.
pub(crate) const CP_SEP: &str = if cfg!(windows) { ";" } else { ":" };

/// A library's artifact path under `libraries`, None for a natives-only library.
fn library_artifact_path(lib: &Value) -> Option<String> {
    let downloads = &lib["downloads"];
    if let Value::Object(artifact) = &downloads["artifact"] {
        if !artifact.is_empty() {
            return Some(jstr(artifact.get("path").unwrap_or(&Value::Null)));
        }
    }
    let has = |v: &Value| matches!(v, Value::Object(m) if !m.is_empty());
    if has(&lib["natives"]) || has(&downloads["classifiers"]) {
        return None;
    }
    let name = jstr(&lib["name"]);
    if name.trim().is_empty() {
        return None;
    }
    let classifier = if name.starts_with("net.minecraftforge:forge:") { "universal" } else { "" };
    maven_path(&name, classifier)
}

/// The Maven path of `group:artifact:version[:classifier][@ext]`.
pub fn maven_path(coordinate: &str, classifier_override: &str) -> Option<String> {
    let (gav, ext) = match coordinate.split_once('@') {
        Some((g, e)) if !e.trim().is_empty() => (g, e),
        Some((g, _)) => (g, "jar"),
        None => (coordinate, "jar"),
    };
    let parts: Vec<&str> = gav.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let mut classifier = classifier_override.to_string();
    if parts.len() >= 4 && classifier.trim().is_empty() {
        classifier = parts[3].to_string();
    }
    let mut file = format!("{}-{}", parts[1], parts[2]);
    if !classifier.trim().is_empty() {
        file.push('-');
        file.push_str(&classifier);
    }
    Some(format!("{}/{}/{}/{}.{}", parts[0].replace('.', "/"), parts[1], parts[2], file, ext))
}

/// The patched LWJGL copy, made on first use (`natives::lwjgl_patch`); any
/// failure keeps the stock jar, so the fix can never stop a launch.
fn lwjgl_patched(jar: &str, patched_root: &str, library_path: &str) -> String {
    let p = library_path.replace('\\', "/");
    let name = p.rsplit('/').next().unwrap_or(&p);
    // The fix patches WindowsDisplay; Linux runs LinuxDisplay, so there is nothing to patch there.
    let candidate = cfg!(windows) && p.contains("org/lwjgl/lwjgl/lwjgl/") && name.starts_with("lwjgl-2.") && name.ends_with(".jar");
    if !candidate {
        return jar.to_string();
    }
    let Ok(meta) = std::fs::metadata(jar) else { return jar.to_string() };
    if !meta.is_file() {
        return jar.to_string();
    }
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let file = Path::new(jar).file_name().and_then(|n| n.to_str()).unwrap_or("");
    let base = file.strip_suffix(".jar").unwrap_or(file);
    let target = join(patched_root, &format!("{base}-sourxbutton1-{:x}-{:x}.jar", meta.len(), mtime));
    if let Ok(m) = std::fs::metadata(&target) {
        if m.is_file() && m.len() > 0 {
            return target;
        }
    }
    match crate::natives::lwjgl_patch(Path::new(jar), Path::new(&target)) {
        Ok(Some(())) => target,
        Ok(None) => jar.to_string(),
        Err(e) => {
            eprintln!("[SourLwjglPatch] side-button fix skipped, using stock LWJGL: {e}");
            jar.to_string()
        }
    }
}

// ---- command prefix --------------------------------------------------------------------------

fn command_prefix(exec: &str) -> Vec<String> {
    let cleaned = if exec.len() >= 2 && exec.starts_with('"') && exec.ends_with('"') { &exec[1..exec.len() - 1] } else { exec };
    let lower = cleaned.to_lowercase();
    if lower.ends_with(".bat") || lower.ends_with(".cmd") {
        return vec!["cmd.exe".into(), "/c".into(), cleaned.into()];
    }
    if lower.ends_with(".ps1") {
        return vec!["powershell.exe".into(), "-ExecutionPolicy".into(), "Bypass".into(), "-File".into(), cleaned.into()];
    }
    vec![cleaned.to_string()]
}

// ---- small helpers ---------------------------------------------------------------------------

/// Whitespace-split, double quotes group and are dropped.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in text.chars() {
        if c == '"' {
            quoted = !quoted;
            continue;
        }
        if java_whitespace(c) && !quoted {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Character.isWhitespace: Unicode space separators except the no-break ones, plus \t\n\u{b}\f\r and \u{1c}-\u{1f}.
fn java_whitespace(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}'..='\u{1f}')
        || (c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}' | '\u{85}'))
}

/// Runs of anything outside [a-zA-Z0-9._-] become one underscore.
pub fn safe(value: &str) -> String {
    let mut out = String::new();
    let mut in_run = false;
    for c in value.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            out.push(c);
            in_run = false;
        } else if !in_run {
            out.push('_');
            in_run = true;
        }
    }
    // A name of only dots ("." / "..") or nothing at all would make <instances>/<name> the instances folder or
    // the data folder itself: a crafted modpack or shared profile could then write into core-mods/ (copied into
    // every game) and deleting the profile would bin the whole data folder Prefix it.
    if out.chars().all(|c| c == '.') {
        out.insert(0, '_');
    }
    out
}

/// The profile's name, "New Profile" when blank.
fn profile_name(p: &Value) -> String {
    non_blank(jstr(&p["name"]), "New Profile")
}

fn active_account(state: &Value) -> Option<&Value> {
    let id = jstr(&state["activeAccountId"]);
    state["accounts"].as_array()?.iter().find(|a| jstr(&a["id"]) == id)
}

/// Null is "", a string is itself, anything else its JSON text.
pub(crate) fn jstr(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn non_blank(s: String, fallback: &str) -> String {
    if s.trim().is_empty() { fallback.to_string() } else { s }
}

fn int_or(v: &Value, fallback: i64) -> i64 {
    let n = v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0);
    if n <= 0 { fallback } else { n }
}

fn list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

fn map_or_empty(v: &Value) -> Value {
    if v.is_object() { v.clone() } else { Value::Object(serde_json::Map::new()) }
}

/// The platform's path separator, for the few places that build a path as text.
#[cfg(windows)]
pub const SEP: char = '\\';
#[cfg(not(windows))]
pub const SEP: char = '/';

/// A Unix path, normalised: repeated '/' collapse, no trailing '/' (except the root "/").
/// A '\\' is turned into '/' first, because code shared with Windows builds paths with "{a}\\{b}" and on
/// Linux that backslash would be a literal character inside one file name.
#[cfg(not(windows))]
pub fn jpath(raw: &str) -> String {
    let swapped = raw.replace('\\', "/");
    let mut out = String::with_capacity(swapped.len());
    let mut prev_sep = false;
    for c in swapped.chars() {
        if c == '/' {
            if prev_sep {
                continue;
            }
            prev_sep = true;
        } else {
            prev_sep = false;
        }
        out.push(c);
    }
    if out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

/// A Windows path, normalised: '/' becomes '\', repeated separators collapse, no
/// trailing separator (except a bare root).
#[cfg(windows)]
pub fn jpath(raw: &str) -> String {
    let swapped = raw.replace('/', "\\");
    let unc = swapped.starts_with("\\\\");
    let mut out = String::with_capacity(swapped.len());
    let mut prev_sep = false;
    for c in swapped.chars() {
        if c == '\\' {
            if prev_sep {
                continue;
            }
            prev_sep = true;
        } else {
            prev_sep = false;
        }
        out.push(c);
    }
    if unc {
        out.insert(0, '\\');
    }
    if out.len() > 3 && out.ends_with('\\') {
        out.pop();
    }
    out
}

fn join(base: &str, rel: &str) -> String {
    jpath(&format!("{base}\\{rel}"))
}

/// Physical RAM in MB (GlobalMemoryStatusEx), 0 if unknown.
#[cfg(windows)]
pub fn total_ram_mb() -> u64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        if GlobalMemoryStatusEx(&mut status).is_ok() {
            return status.ullTotalPhys / (1024 * 1024);
        }
    }
    0
}

/// macOS: `hw.memsize` (bytes).
#[cfg(target_os = "macos")]
pub fn total_ram_mb() -> u64 {
    let mut bytes: u64 = 0;
    let mut len = std::mem::size_of::<u64>();
    let ok = unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), &mut bytes as *mut u64 as *mut libc::c_void, &mut len, std::ptr::null_mut(), 0) };
    if ok == 0 { bytes / (1024 * 1024) } else { 0 }
}

/// Linux: `MemTotal` from /proc/meminfo (kB).
#[cfg(not(any(windows, target_os = "macos")))]
pub fn total_ram_mb() -> u64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|l| l.strip_prefix("MemTotal:"))
                .and_then(|rest| rest.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
        })
        .map(|kb| kb / 1024)
        .unwrap_or(0)
}

pub fn threads() -> u32 {
    std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FMLTweaker.acceptOptions' loop as forgeBin 1.8.9-11.15.1.2318's bytecode has it: a "-" argument after a held
    /// key stores the held key with "" and the held key becomes put()'s return (null) - the new "-" argument is lost.
    fn fml_tweaker(args: &[String]) -> std::collections::HashMap<String, String> {
        let mut seen = std::collections::HashMap::new();
        let mut held: Option<String> = None;
        for arg in args {
            if arg.starts_with('-') {
                if let Some(key) = held.take() {
                    held = seen.insert(key, String::new());
                } else if let Some((k, v)) = arg.split_once('=') {
                    held = seen.insert(k.to_string(), v.to_string());
                } else {
                    held = Some(arg.clone());
                }
            } else if let Some(key) = held.take() {
                held = seen.insert(key, arg.clone());
            }
        }
        seen
    }

    fn leftovers() -> Vec<String> {
        ["--username", "NovaRunner", "--uuid", "u", "--accessToken", "t", "--userType", "msa"].iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn bare_flag_first_eats_the_username_on_forge() {
        let mut args = leftovers();
        args.insert(0, "--fullscreen".into()); // 1.2.13
        assert!(!fml_tweaker(&args).contains_key("--username"));
    }

    #[test]
    fn legacy_fullscreen_keeps_every_option_on_forge() {
        let mut args = leftovers();
        add_fullscreen_flag(&mut args, true);
        assert_eq!(&args[..2], ["--fullscreen", "true"]);
        let seen = fml_tweaker(&args);
        assert_eq!(seen.get("--fullscreen").map(String::as_str), Some("true"));
        assert_eq!(seen.get("--username").map(String::as_str), Some("NovaRunner"));
        assert_eq!(seen.get("--accessToken").map(String::as_str), Some("t"));
        assert_eq!(seen.len(), 5);
        add_fullscreen_flag(&mut args, true);
        assert_eq!(args.iter().filter(|a| *a == "--fullscreen").count(), 1);
    }

    #[test]
    fn modern_fullscreen_stays_a_bare_flag() {
        let mut args = leftovers();
        add_fullscreen_flag(&mut args, false);
        assert_eq!(args[0], "--fullscreen");
        assert_eq!(args.len(), 9);
    }

    #[test]
    fn helpers_match_java() {
        #[cfg(windows)]
        {
            assert_eq!(jpath("C:\\Users\\x/SourClientData"), "C:\\Users\\x\\SourClientData");
            assert_eq!(jpath("C:/a//b/"), "C:\\a\\b");
        }
        #[cfg(not(windows))]
        {
            assert_eq!(jpath("/home/x\\SourClientData"), "/home/x/SourClientData");
            assert_eq!(jpath("/a//b/"), "/a/b");
            assert_eq!(jpath("/"), "/");
            assert_eq!(CP_SEP, ":");
        }
        assert_eq!(safe("My Profile!!"), "My_Profile_");
        // never the instances folder or its parent
        assert_eq!(safe(".."), "_..");
        assert_eq!(safe("."), "_.");
        assert_eq!(safe(""), "_");
        assert_eq!(safe("..."), "_...");
        assert_eq!(safe("../x"), ".._x");
        assert_eq!(tokenize("-Da=\"b c\"  -Xmx1G"), vec!["-Da=b c", "-Xmx1G"]);
        assert_eq!(parse_resolution("1280 x 720"), Some((1280, 720)));
        assert_eq!(parse_resolution("Auto"), None);
        assert!(chooses_collector("-XX:+UseZGC -Dx"));
        assert!(!chooses_collector("-XX:+UseGCOverheadLimit"));
        assert!(runs_on_modern_java("1.21.11") && !runs_on_modern_java("1.12.2") && runs_on_modern_java("26.1"));
        assert_eq!(
            maven_path("net.minecraftforge:forge:1.8.9-11.15.1.2318-1.8.9", "universal").unwrap(),
            "net/minecraftforge/forge/1.8.9-11.15.1.2318-1.8.9/forge-1.8.9-11.15.1.2318-1.8.9-universal.jar"
        );
        assert_eq!(heap_args("1.8.9", 4096, 1024, 32000, 16), vec!["-Xms4096M", "-Xmx4096M"]);
        assert_eq!(heap_args("1.21.11", 4096, 4096, 8000, 4)[0], "-Xms2048M");
        assert_eq!(zgc_heap_args("1.21.11", 3072, 0, 8000), "-Xms512M -XX:SoftMaxHeapSize=1536M -XX:ZUncommitDelay=30");
        assert_eq!(zgc_heap_args("1.21.11", 4096, 2048, 8000), "-Xms512M -XX:SoftMaxHeapSize=2048M -XX:ZUncommitDelay=30");
        assert_eq!(zgc_heap_args("1.21.11", 3072, 9000, 8000), "-Xms512M -XX:SoftMaxHeapSize=3072M -XX:ZUncommitDelay=30");
        assert_eq!(zgc_heap_args("1.21.11", 3072, 100, 8000), "-Xms512M -XX:SoftMaxHeapSize=512M -XX:ZUncommitDelay=30");
        assert_eq!(zgc_heap_args("1.21.11", 1536, 0, 8000), "-Xms512M -XX:SoftMaxHeapSize=1280M -XX:ZUncommitDelay=30");
        assert_eq!(zgc_heap_args("1.20.1", 3072, 2048, 8000), "");
        // 26.3 is on ZGC too, with the same heap shape.
        assert_eq!(zgc_heap_args("26.3", 4096, 0, 16384), "-Xms512M -XX:SoftMaxHeapSize=3413M -XX:ZUncommitDelay=30");
        assert_eq!(default_args("26.3"), MODERN_ZGC);
        assert_eq!(default_args("1.20.1"), MODERN_G1);
        // 16 GB machines lose the 1.5 GB auto cap; a cap the player set still wins; unknown RAM keeps it.
        assert_eq!(zgc_heap_args("1.21.11", 4096, 0, 16384), "-Xms512M -XX:SoftMaxHeapSize=3413M -XX:ZUncommitDelay=30");
        assert_eq!(zgc_heap_args("1.21.11", 4096, 0, 15000), "-Xms512M -XX:SoftMaxHeapSize=3413M -XX:ZUncommitDelay=30");
        assert_eq!(zgc_heap_args("1.21.11", 4096, 0, 14999), "-Xms512M -XX:SoftMaxHeapSize=1536M -XX:ZUncommitDelay=30");
        assert_eq!(zgc_heap_args("1.21.11", 4096, 2048, 32768), "-Xms512M -XX:SoftMaxHeapSize=2048M -XX:ZUncommitDelay=30");
        assert_eq!(zgc_heap_args("1.21.11", 4096, 0, 0), "-Xms512M -XX:SoftMaxHeapSize=1536M -XX:ZUncommitDelay=30");
        let capped = serde_json::json!({"extraJavaArgs": "", "maxRamMb": 4096, "gcCapMb": 2048});
        assert!(extra_java_args(&capped, "1.21.11").ends_with("-XX:SoftMaxHeapSize=2048M -XX:ZUncommitDelay=30"));
        let p = |b: &str| serde_json::json!({"extraJavaArgs": b, "maxRamMb": 3072});
        let zgc = "-XX:+UseZGC -XX:+ZGenerational -XX:+DisableExplicitGC -Xms512M -XX:SoftMaxHeapSize=1536M -XX:ZUncommitDelay=30";
        assert!(extra_java_args(&p(""), "1.21.11").ends_with(zgc));
        assert!(extra_java_args(&p(MODERN_ZGC), "1.21.11").ends_with(zgc));
        assert!(extra_java_args(&p("-Xmx3G"), "1.21.11").ends_with(&format!("{zgc} -Xmx3G")));
        // On a 16 GB machine the clean-up line is 5/6 of the slider, above a smaller -Xmx: Java refused to start.
        assert!(extra_java_args_for(&p("-Xmx2G"), "1.21.11", false, 16384).ends_with("-XX:SoftMaxHeapSize=1706M -XX:ZUncommitDelay=30 -Xmx2G"));
        assert!(extra_java_args_for(&p("-Xmx1024m"), "1.21.11", false, 8000).contains("-XX:SoftMaxHeapSize=853M "));
        assert!(extra_java_args_for(&p("-Xmx8G"), "1.21.11", false, 16384).contains("-XX:SoftMaxHeapSize=2560M "));
        assert_eq!((boxed_xmx_mb("-Xmx1G -Xmx3g"), boxed_xmx_mb("-Xmx2147483648"), boxed_xmx_mb("-Xmxlots"), boxed_xmx_mb("-Xss2m")), (Some(3072), Some(2048), None, None));
        assert!(extra_java_args(&p("-XX:+UseZGC -Xms4G"), "1.21.11").ends_with("-XX:+UseZGC -Xms4G"));
        assert!(!extra_java_args(&p(""), "1.20.1").contains("SoftMax"));
        assert_eq!(extra_java_args(&p(OLD_LEGACY_G1_V3), "1.8.9"), LEGACY_G1);
        // 1.8.9 on Java 21: ZGC for an empty box, a stored G1 default and an old default; Java 8 keeps G1.
        let z189 = format!("{LEGACY_ZGC} -Xms512M -XX:SoftMaxHeapSize=1536M -XX:ZUncommitDelay=30");
        assert_eq!(extra_java_args_for(&p(""), "1.8.9", true, 8000), z189);
        assert_eq!(extra_java_args_for(&p(LEGACY_G1), "1.8.9", true, 8000), z189);
        assert_eq!(extra_java_args_for(&p(OLD_LEGACY_G1_V3), "1.8.9", true, 8000), z189);
        assert_eq!(extra_java_args_for(&p(LEGACY_G1), "1.8.9", false, 8000), LEGACY_G1);
        assert_eq!(extra_java_args_for(&p(""), "1.8.9", false, 8000), LEGACY_G1);
        assert_eq!(extra_java_args_for(&p("-XX:+UseG1GC -Xmn1G"), "1.8.9", true, 8000), "-XX:+UseG1GC -Xmn1G");
        assert_eq!(extra_java_args_for(&p("-Dx=1"), "1.8.9", true, 8000), format!("{z189} -Dx=1"));
    }

    /// Prints the command as one JSON line for the state SOUR_PARITY points at; skipped when unset.
    ///   $env:SOUR_PARITY = '{"home":"C:\\scratch\\home","profile":"g","version":"...","java":"...","data":"..."}'
    ///   cargo test launch::tests::parity_dump -- --nocapture
    #[test]
    fn parity_dump() {
        let Ok(spec) = std::env::var("SOUR_PARITY") else { return };
        let spec: Value = serde_json::from_str(&spec).unwrap();
        let home = std::path::PathBuf::from(spec["home"].as_str().unwrap());
        let state: Value =
            serde_json::from_str(&std::fs::read_to_string(home.join(".sourclient").join("state.json")).unwrap()).unwrap();
        let data = spec["data"].as_str();
        let total = spec["totalRamMb"].as_u64().unwrap_or_else(total_ram_mb);
        let threads = spec["threads"].as_u64().map(|t| t as u32).unwrap_or_else(threads);
        let result = build(&Inputs {
            state: &state,
            profile: state["profiles"].as_array().unwrap().iter().find(|p| profile_name(p) == spec["profile"].as_str().unwrap()).unwrap(),
            version_id: spec["version"].as_str().unwrap(),
            java_exec: spec["java"].as_str().unwrap(),
            home: &home,
            data_dir: data,
            token: "<token>",
            total_ram_mb: total,
            threads,
            modern_189: spec["modern189"].as_str().and_then(|s| s.split_once(';')),
        });
        let out = match result {
            Ok(command) => serde_json::json!({"command": command, "totalRamMb": total_ram_mb(), "threads": self::threads()}),
            Err(e) => serde_json::json!({"error": e}),
        };
        println!("PARITY {out}");
    }
}
