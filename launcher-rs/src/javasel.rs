// The Java choice (run.rs uses it for the Play button).
#![allow(dead_code)]

//! Which Java a launch runs on: candidate discovery, `java -version` probes, picking a runtime by major,
//! 1.8.9 on Java 21, and javaw for windowed starts.
//!
//! **Never downloads.** For a runtime that is not already installed and `.ready`, this returns
//! `Choice::NeedsDownload`; run.rs downloads Temurin itself and then asks again.

use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub enum Choice {
    /// Run on this executable; `modern_189` = (boot jar, shim jar) for 1.8.9 on Java 21.
    Java { exec: String, modern_189: Option<(String, String)> },
    /// Temurin `major` must be downloaded first (run.rs does that, then asks again).
    NeedsDownload(u32),
}

pub struct Inputs<'a> {
    pub profile: &'a Value,
    pub settings: &'a Value,
    /// The data dir as the launcher uses it.
    pub data_dir: &'a str,
    pub main_class: &'a str,
    /// `javaVersion.majorVersion` of the merged json, 0 when absent.
    pub json_java_major: u32,
    /// `<bundled-mods>/sour-forge-1.8.9/modern-java`.
    pub modern_bundle: &'a Path,
    /// The launcher's own home - `~/.jdk` and `~/java8mesa` are searched.
    pub home: &'a Path,
}

pub fn choose(inp: &Inputs, probe: &mut Probe) -> Result<Choice, String> {
    choose_logged(inp, probe, &mut Vec::new())
}

/// [`choose`], with its progress lines (run.rs shows them).
pub fn choose_logged(inp: &Inputs, probe: &mut Probe, log: &mut Vec<String>) -> Result<Choice, String> {
    let version = non_blank(jstr(&inp.profile["gameVersion"]), "1.8.9");
    let profile_java = non_blank(jstr(&inp.profile["javaPath"]), "java");
    let mut preferred = if profile_java.trim().is_empty() || profile_java == "java" {
        jstr(&inp.settings["javaPath"])
    } else {
        profile_java.clone()
    };
    if preferred.trim().is_empty() {
        preferred = "java".into();
    }
    let profile_major = inp.profile["javaMajor"].as_u64().unwrap_or(0) as u32;
    let lower_main = inp.main_class.to_lowercase();
    let legacy = requires_java8(&version, &lower_main);
    let candidate = resolve_executable(&preferred);
    let fabric = lower_main.contains("fabricmc.loader.impl.launch.knot");
    let modern_forge = lower_main.contains("bootstraplauncher");

    let exec = if !legacy && (modern_forge || fabric) {
        let major = if inp.json_java_major > 0 { inp.json_java_major } else if fabric { 21 } else { 17 };
        match pinned(inp, probe, &candidate, &profile_java, fabric, major, profile_major, &version, log) {
            Ok(exec) => exec,
            Err(download) => return Ok(Choice::NeedsDownload(download)),
        }
    } else if !legacy {
        candidate.clone()
    } else {
        // Java 21 for 1.8.9 (the profile's opt-in); every failure falls through to Java 8.
        let mut modern = None;
        // Apple chip too: Temurin 21 arm64 + the same arm64 LWJGL 2 natives as Java 8. A crash
        // before the menu moves the profile back to Java 8 (play.rs), and "Run on Java 21" off picks Java 8 (Zulu).
        if profile_major == 21 || profile_major == 17 {
            if stage_modern_189(inp.modern_bundle, inp.data_dir)?.is_some() {
                if let Some(found) = probe.find_major(inp, 21).filter(|p| is_absolute_file(p) && natives_cpu_matches(p)) {
                    log.push(format!("1.8.9 on Java 21 (this profile's choice): {found}"));
                    modern = Some(found);
                } else if let Some(ready) = managed_ready(inp.data_dir, 21) {
                    log.push(format!("1.8.9 on Java 21 (this profile's choice): {ready}"));
                    modern = Some(ready);
                } else {
                    return Ok(Choice::NeedsDownload(21));
                }
            } else {
                log.push("Java 21 for 1.8.9: this build has no modern-java files; launching on Java 8.".into());
            }
        }
        match modern {
            Some(m) => m,
            None => {
                let current = probe.version(&candidate).to_lowercase();
                if is_java8(&current) && current.contains("64-bit") && runs_legacy_natives(&candidate, 8) {
                    candidate.clone()
                } else if is_script(&candidate) && current.contains("not runnable") {
                    log.push(format!("Legacy Minecraft detected. Using custom Java wrapper: {candidate}"));
                    candidate.clone()
                } else {
                    let recommended = probe.recommend(inp, &version);
                    let rv = if recommended.trim().is_empty() { String::new() } else { probe.version(&recommended).to_lowercase() };
                    if !recommended.trim().is_empty() && is_java8(&rv) && rv.contains("64-bit") && runs_legacy_natives(&recommended, 8) {
                        log.push(format!("Legacy Minecraft detected. Switching to Java 8 runtime: {recommended}"));
                        recommended
                    } else if let Some(ready) = managed_ready(inp.data_dir, 8) {
                        ready
                    } else {
                        return Ok(Choice::NeedsDownload(8));
                    }
                }
            }
        }
    };

    // 1.8.9 on Java 21: only when the chosen Java really is 21.
    let mut modern_189 = None;
    if (profile_major == 21 || profile_major == 17) && legacy && major_of(&probe.version(&exec)) == 21 {
        let shims = stage_modern_189(inp.modern_bundle, inp.data_dir)?
            .ok_or("Java 21 was chosen for 1.8.9 but its modern-java files are missing.")?;
        modern_189 = Some(shims);
    }
    Ok(Choice::Java { exec: windowed(&version, &exec), modern_189 })
}

/// The modern-Forge / Fabric branch: an exact major, or a Fabric profile's own newer choice.
/// Err(major) = that Temurin must be downloaded.
///
/// The Fabric own-choice branch takes the first runtime of that major that is an absolute file
/// (`find_major_file`). Taking the first answer and rejecting it when it was the bare PATH `java`
/// would download Temurin over an installed JDK of the same major.
fn pinned(
    inp: &Inputs,
    probe: &mut Probe,
    candidate: &str,
    profile_java: &str,
    fabric: bool,
    major: u32,
    profile_major: u32,
    version: &str,
    log: &mut Vec<String>,
) -> Result<String, u32> {
    let loader = if fabric { "Fabric" } else { "Forge" };
    if fabric && profile_major > major {
        let chosen = profile_major;
        if let Some(found) = probe.find_major_file(inp, chosen) {
            log.push(format!("{loader} {version}: this profile runs on Java {chosen}. Using {found}"));
            return Ok(found);
        }
        if let Some(ready) = managed_ready(inp.data_dir, chosen) {
            log.push(format!("{loader} {version}: this profile runs on Java {chosen}. Using {ready}"));
            return Ok(ready);
        }
        // Not installed: run.rs downloads it.
        return Err(chosen);
    }
    let candidate_major = major_of(&probe.version(candidate));
    if candidate_major == major as i32 && runs_legacy_natives(candidate, major) {
        return Ok(candidate.to_string());
    }
    let chosen_for_profile = !profile_java.trim().is_empty() && profile_java != "java";
    if fabric && chosen_for_profile && candidate_major > major as i32 {
        log.push(format!("{loader} {version} is pinned to Java {major}; using this profile's own Java {candidate_major} ({candidate})"));
        return Ok(candidate.to_string());
    }
    if let Some(exact) = probe.find_major(inp, major) {
        log.push(format!("{loader} {version} needs Java {major}. Using {exact}"));
        return Ok(exact);
    }
    managed_ready(inp.data_dir, major).ok_or(major)
}

/// Anything but 1.8.x starts under javaw.exe when it sits beside java.exe.
pub fn windowed(version: &str, exec: &str) -> String {
    let v = version.trim();
    if v.is_empty() || v == "1.8" || v.starts_with("1.8.") {
        return exec.to_string();
    }
    let cleaned = if exec.len() >= 2 && exec.starts_with('"') && exec.ends_with('"') { &exec[1..exec.len() - 1] } else { exec };
    let path = Path::new(cleaned);
    let (Some(name), Some(parent)) = (path.file_name().and_then(|n| n.to_str()), path.parent()) else {
        return exec.to_string();
    };
    if !name.eq_ignore_ascii_case("java.exe") || parent.as_os_str().is_empty() {
        return exec.to_string();
    }
    let javaw = parent.join("javaw.exe");
    if javaw.is_file() {
        java_path_string(&javaw)
    } else {
        exec.to_string()
    }
}

/// Copy the two 1.8.9-on-Java-21 jars into `<data>/runtimes/modern-java-189` when changed.
fn stage_modern_189(bundle: &Path, data_dir: &str) -> Result<Option<(String, String)>, String> {
    let boot = bundle.join("sour-modern-boot.jar");
    let shim = bundle.join("sour-modern-java-189.jar");
    if !boot.is_file() || !shim.is_file() {
        return Ok(None);
    }
    let target = Path::new(data_dir).join("runtimes").join("modern-java-189");
    std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    Ok(Some((copy_if_changed(&boot, &target.join("sour-modern-boot.jar"))?, copy_if_changed(&shim, &target.join("sour-modern-java-189.jar"))?)))
}

fn copy_if_changed(from: &Path, to: &Path) -> Result<String, String> {
    let src = std::fs::metadata(from).map_err(|e| e.to_string())?;
    let stale = match std::fs::metadata(to) {
        Ok(dst) => !dst.is_file() || dst.len() != src.len() || dst.modified().ok() < src.modified().ok(),
        Err(_) => true,
    };
    if stale {
        std::fs::copy(from, to).map_err(|e| format!("{}: {e}", to.display()))?;
        // Keep the source's mtime, or the next launch copies again.
        if let Ok(mtime) = src.modified() {
            if let Ok(file) = std::fs::OpenOptions::new().write(true).open(to) {
                let _ = file.set_modified(mtime);
            }
        }
    }
    Ok(java_path_string(&std::path::absolute(to).unwrap_or_else(|_| to.to_path_buf())))
}

/// An already downloaded Temurin: `<data>/runtimes/temurin-N` with `.ready`.
fn managed_ready(data_dir: &str, major: u32) -> Option<String> {
    let home = Path::new(data_dir).join("runtimes").join(crate::temurin::runtime_dir(major as i64));
    let exe = find_java_in(&home, 6)?;
    (home.join(".ready").exists() && starts(Path::new(&exe))).then_some(exe)
}

/// False when `java -version` fails, as it does with a damaged runtime (`lib/modules` missing gives "Failed
/// setting boot class path"). One that is only slow counts as working, so a busy PC never downloads Java again.
pub fn starts(java: &Path) -> bool {
    let mut command = std::process::Command::new(java);
    command.arg("-version").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    hide_window(&mut command);
    let Ok(mut child) = command.spawn() else { return false };
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    true
}

/// First `bin\java.exe` under `root` in walk order, up to `depth` levels down.
fn find_java_in(root: &Path, depth: usize) -> Option<String> {
    let mut found = Vec::new();
    walk_java(root, depth, &mut found, true);
    found.into_iter().next()
}

fn walk_java(dir: &Path, depth: usize, out: &mut Vec<String>, first_only: bool) {
    if depth == 0 || (first_only && !out.is_empty()) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if first_only && !out.is_empty() {
            return;
        }
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_file() {
            let is_java = path.file_name().and_then(|n| n.to_str()).is_some_and(is_java_exe);
            let in_bin = path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("bin"));
            if is_java && in_bin {
                out.push(java_path_string(&path));
            }
        } else if kind.is_dir() {
            walk_java(&path, depth - 1, out, first_only);
        }
    }
}

// ---- Runtime discovery and probes ------------------------------------------------------------

/// The `java -version` probe cache and the candidate list - one per choice.
#[derive(Default)]
pub struct Probe {
    versions: HashMap<String, String>,
    runtimes: Option<Vec<(String, String, bool)>>,
}

impl Probe {
    /// First banner line + " [64-bit]" / " [32-bit]", "not runnable", "unknown version".
    pub fn version(&mut self, exec: &str) -> String {
        let resolved = resolve_executable(exec);
        if let Some(cached) = self.versions.get(&resolved) {
            return cached.clone();
        }
        let result = probe_version(&resolved);
        self.versions.insert(resolved, result.clone());
        result
    }

    /// Every candidate: (executable, version text, exists), deduped on the normalised path.
    fn runtimes(&mut self, inp: &Inputs) -> Vec<(String, String, bool)> {
        if let Some(list) = &self.runtimes {
            return list.clone();
        }
        let mut candidates: Vec<String> = Vec::new();
        let add = |c: String, list: &mut Vec<String>| {
            if !c.trim().is_empty() && !list.contains(&c) {
                list.push(c);
            }
        };
        add(jstr(&inp.settings["javaPath"]), &mut candidates);
        add("java".into(), &mut candidates);
        if let Ok(home) = std::env::var("JAVA_HOME") {
            if !home.trim().is_empty() {
                add(java_path_string(&Path::new(&home).join("bin").join(JAVA_EXE)), &mut candidates);
            }
        }
        for line in where_java() {
            add(line, &mut candidates);
        }
        #[cfg(windows)]
        let roots = [
            PathBuf::from("C:/Program Files (x86)/Common Files/Oracle/Java"),
            PathBuf::from("C:/Program Files/Common Files/Oracle/Java"),
            PathBuf::from("C:/Program Files/Java"),
            PathBuf::from("C:/Program Files/Eclipse Adoptium"),
            PathBuf::from("C:/Program Files/Microsoft"),
            PathBuf::from("C:/Program Files/Zulu"),
            PathBuf::from("C:/Program Files/AdoptOpenJDK"),
            inp.home.join(".jdk"),
            inp.home.join("java8mesa"),
        ];
        // Where JDK installers (system and per-user), Homebrew, SDKMAN and IntelliJ put JDKs on a Mac.
        #[cfg(target_os = "macos")]
        let roots = [
            PathBuf::from("/Library/Java/JavaVirtualMachines"),
            crate::install::user_home().join("Library").join("Java").join("JavaVirtualMachines"),
            PathBuf::from("/opt/homebrew/opt"),
            PathBuf::from("/usr/local/opt"),
            crate::install::user_home().join(".sdkman").join("candidates").join("java"),
            crate::install::user_home().join(".jdks"),
            inp.home.join(".jdk"),
        ];
        // Where distro packages (Debian/Ubuntu/Fedora/Arch all use /usr/lib/jvm), SDKMAN and IntelliJ put JDKs.
        #[cfg(not(any(windows, target_os = "macos")))]
        let roots = [
            PathBuf::from("/usr/lib/jvm"),
            PathBuf::from("/usr/lib64/jvm"),
            PathBuf::from("/usr/java"),
            PathBuf::from("/opt/java"),
            crate::install::user_home().join(".sdkman").join("candidates").join("java"),
            crate::install::user_home().join(".jdks"),
            inp.home.join(".jdk"),
        ];
        for root in roots {
            for found in if_present(&root) {
                add(found, &mut candidates);
            }
        }
        // Managed runtimes: every bin\java.exe under <data>/runtimes, 5 levels, walk order.
        if !inp.data_dir.trim().is_empty() {
            let runtimes = Path::new(inp.data_dir).join("runtimes");
            if runtimes.is_dir() {
                let mut found = Vec::new();
                walk_java(&runtimes, 5, &mut found, false);
                for f in found {
                    add(f, &mut candidates);
                }
            }
        }
        let mut seen = Vec::new();
        let mut out = Vec::new();
        for candidate in candidates {
            let normalized = resolve_executable(&candidate);
            if seen.contains(&normalized) {
                continue;
            }
            seen.push(normalized.clone());
            let version = self.version(&normalized);
            let exists = Path::new(&normalized).exists() || normalized.eq_ignore_ascii_case("java");
            out.push((normalized, version, exists));
        }
        self.runtimes = Some(out.clone());
        out
    }

    /// The first existing, not-32-bit runtime of exactly this major.
    pub fn find_major(&mut self, inp: &Inputs, major: u32) -> Option<String> {
        self.runtimes(inp)
            .into_iter()
            .find(|(_, text, exists)| {
                let t = text.to_lowercase();
                *exists && major_of(&t) == major as i32 && !t.contains("32-bit")
            })
            .filter(|(exe, _, _)| runs_legacy_natives(exe, major))
            .map(|(exe, _, _)| exe)
    }

    /// `find_major`, skipping anything that is not an absolute path to a file.
    pub fn find_major_file(&mut self, inp: &Inputs, major: u32) -> Option<String> {
        self.runtimes(inp)
            .into_iter()
            .find(|(exe, text, exists)| {
                let t = text.to_lowercase();
                *exists && major_of(&t) == major as i32 && !t.contains("32-bit") && is_absolute_file(exe) && runs_legacy_natives(exe, major)
            })
            .map(|(exe, _, _)| exe)
    }

    /// Highest score wins, first on ties; none = the settings path, resolved.
    fn recommend(&mut self, inp: &Inputs, version: &str) -> String {
        let legacy = ["1.7", "1.8", "1.9", "1.10", "1.11", "1.12"].iter().any(|p| version.starts_with(p));
        let settings_java = resolve_executable(&jstr(&inp.settings["javaPath"]));
        let mut best: Option<String> = None;
        let mut best_score = i64::MIN;
        for (exe, text, exists) in self.runtimes(inp) {
            let score = score(&exe, &text, exists, legacy, &settings_java);
            if score > best_score {
                best_score = score;
                best = Some(exe);
            }
        }
        best.unwrap_or(settings_java)
    }
}

fn score(exe: &str, text: &str, exists: bool, legacy: bool, settings_java: &str) -> i64 {
    let lower = text.to_lowercase();
    if legacy && (!is_java8(&lower) || !lower.contains("64-bit")) {
        return i64::MIN;
    }
    if !legacy && !(lower.contains("21") || lower.contains("17")) {
        return i64::MIN;
    }
    let mut score = 0;
    if legacy && has_mesa(exe) {
        score += 100;
    }
    if !legacy && lower.contains("21") {
        score += 20;
    }
    if !legacy && lower.contains("17") {
        score += 10;
    }
    if exists {
        score += 8;
    }
    if !exe.eq_ignore_ascii_case("java") {
        score += 4;
    }
    if exe == settings_java {
        score += 1;
    }
    score
}

fn has_mesa(exe: &str) -> bool {
    let path = Path::new(exe);
    let dir = if path.is_dir() { Some(path) } else { path.parent() };
    dir.is_some_and(|d| d.join("opengl32.dll").exists() || d.join("libgallium_wgl.dll").exists())
}

fn probe_version(exec: &str) -> String {
    let probe = probe_executable(exec);
    let lower = probe.to_lowercase();
    let mut command = if lower.ends_with(".bat") || lower.ends_with(".cmd") {
        let mut c = std::process::Command::new("cmd.exe");
        c.args(["/c", &probe, "-version"]);
        c
    } else if lower.ends_with(".ps1") {
        let mut c = std::process::Command::new("powershell.exe");
        c.args(["-ExecutionPolicy", "Bypass", "-File", &probe, "-version"]);
        c
    } else {
        let mut c = std::process::Command::new(&probe);
        c.arg("-version");
        c
    };
    hide_window(&mut command);
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let Ok(mut child) = command.spawn() else { return "not runnable".into() };
    // java -version is a few short lines: the pipes never fill, so waiting first is safe.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return "not runnable".into();
            }
        }
    }
    let Ok(output) = child.wait_with_output() else { return "not runnable".into() };
    // Both streams, stderr first: java -version writes the banner to stderr.
    let mut bytes = output.stderr;
    bytes.extend_from_slice(&output.stdout);
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_matches(|c: char| c <= ' ');
    if text.is_empty() {
        return "unknown version".into();
    }
    let first = banner(text);
    let bits = if text.to_lowercase().contains("64-bit") { " [64-bit]" } else { " [32-bit]" };
    format!("{first}{bits}")
}

/// The first line with a version: with JAVA_TOOL_OPTIONS set, Java prints "Picked up ..." above it.
fn banner(text: &str) -> &str {
    let mut lines = text.split(['\n', '\r']);
    lines.clone().find(|l| major_of(l) > 0).or_else(|| lines.next()).unwrap_or(text)
}

/// `resolveProbeExecutable`: probe javaw.exe through its java.exe sibling (javaw prints nothing).
fn probe_executable(exec: &str) -> String {
    let path = Path::new(exec);
    if let (Some(name), Some(parent)) = (path.file_name().and_then(|n| n.to_str()), path.parent()) {
        let n = name.to_lowercase();
        if (n == "javaw" || n == "javaw.exe") && !parent.as_os_str().is_empty() {
            let sibling = parent.join(JAVA_EXE);
            if sibling.exists() {
                return java_path_string(&sibling);
            }
        }
    }
    exec.to_string()
}

fn where_java() -> Vec<String> {
    // `where java` on Windows; `which -a java` lists every java on PATH elsewhere, in PATH order like where.
    #[cfg(windows)]
    let mut command = std::process::Command::new("where.exe");
    #[cfg(windows)]
    command.arg("java");
    #[cfg(not(windows))]
    let mut command = std::process::Command::new("which");
    #[cfg(not(windows))]
    command.args(["-a", "java"]);
    hide_window(&mut command);
    match command.output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// A directory's first 30 children, each guessed for a java.exe; a file is itself.
fn if_present(root: &Path) -> Vec<String> {
    if !root.exists() {
        return Vec::new();
    }
    if !root.is_dir() {
        return vec![java_path_string(root)];
    }
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    entries.flatten().take(30).filter_map(|e| guess_java(&e.path())).collect()
}

/// The java launcher in `root` or its usual subfolders (`bin`, `jre/bin`, a Mac JDK's `Contents/Home/bin`).
fn guess_java(root: &Path) -> Option<String> {
    if root.is_file() && root.file_name().and_then(|n| n.to_str()).is_some_and(is_java_exe) {
        return Some(java_path_string(root));
    }
    [
        root.join(JAVA_EXE),
        root.join("bin").join(JAVA_EXE),
        root.join("jre").join("bin").join(JAVA_EXE),
        root.join("Contents").join("Home").join("bin").join(JAVA_EXE),
        root.join("Home").join("bin").join(JAVA_EXE),
    ]
    .into_iter()
    .find(|p| p.exists())
    .map(|p| java_path_string(&p))
}

/// Blank = "java"; quotes stripped; a directory becomes the java.exe inside it.
/// Anything else is returned AS TYPED, not normalised.
pub fn resolve_executable(candidate: &str) -> String {
    let trimmed = candidate.trim_matches(|c: char| c <= ' ');
    if trimmed.is_empty() {
        return "java".into();
    }
    let stripped = if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') { &trimmed[1..trimmed.len() - 1] } else { trimmed };
    let path = Path::new(stripped);
    if path.is_dir() {
        if let Some(guessed) = guess_java(path) {
            return guessed;
        }
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten().take(30) {
                if let Some(guessed) = guess_java(&entry.path()) {
                    return guessed;
                }
            }
        }
    }
    stripped.to_string()
}

/// `version "17.0.1"` -> 17, `version "1.8.0_202"` -> 8, `openjdk 21` -> 21, else -1.
pub fn major_of(text: &str) -> i32 {
    let lower = text.to_lowercase();
    let mut best: Option<(usize, i32)> = None;
    for marker in ["version \"", "openjdk "] {
        let mut from = 0;
        while let Some(at) = lower[from..].find(marker) {
            let start = from + at + marker.len();
            let digits: String = lower[start..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                let first: i32 = digits.parse().unwrap_or(-1);
                let rest = &lower[start + digits.len()..];
                let second: Option<i32> = rest.strip_prefix('.').and_then(|r| {
                    let d: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
                    (!d.is_empty()).then(|| d.parse().unwrap_or(-1))
                });
                let major = if first == 1 && second.is_some() { second.unwrap() } else { first };
                // The regex takes the EARLIEST match of either marker.
                if best.map_or(true, |(pos, _)| at + from < pos) {
                    best = Some((from + at, major));
                }
                break;
            }
            from = start;
        }
    }
    best.map_or(-1, |(_, m)| m)
}

fn requires_java8(version: &str, lower_main: &str) -> bool {
    ["1.7", "1.8", "1.9", "1.10", "1.11", "1.12"].iter().any(|p| version.starts_with(p)) || lower_main.contains("launchwrapper")
}

fn is_java8(lower: &str) -> bool {
    lower.contains("1.8") || lower.contains("version \"8") || lower.contains("openjdk 8")
}

fn is_script(exec: &str) -> bool {
    let l = exec.to_lowercase();
    l.ends_with(".bat") || l.ends_with(".cmd") || l.ends_with(".ps1")
}

fn is_absolute_file(p: &str) -> bool {
    let path = Path::new(p);
    path.is_absolute() && path.is_file()
}

/// The java launcher's file name here: `java.exe` on Windows, `java` elsewhere.
pub(crate) const JAVA_EXE: &str = if cfg!(windows) { "java.exe" } else { "java" };

/// `name` is the java launcher (any case on Windows, like its file system; exact elsewhere).
pub(crate) fn is_java_exe(name: &str) -> bool {
    if cfg!(windows) {
        name.eq_ignore_ascii_case(JAVA_EXE)
    } else {
        name == JAVA_EXE
    }
}

/// A path in its normalised printed form for this platform (launch.rs `jpath`).
fn java_path_string(p: &Path) -> String {
    crate::launch::jpath(&p.to_string_lossy())
}

fn jstr(v: &Value) -> String {
    crate::launch::jstr(v)
}

fn non_blank(s: String, fallback: &str) -> String {
    if s.trim().is_empty() { fallback.to_string() } else { s }
}

/// On a Mac, a Java 8 must match the LWJGL 2 natives 1.8.9 gets: an Apple-chip launcher hands it arm64 natives
/// (armlwjgl.rs), so the Java must be arm64 (the launcher's Zulu 8); an Intel Mac keeps Mojang's x86_64 ones.
/// The wrong one dies at `UnsatisfiedLinkError`. Read the Mach-O header rather than the version text, which does not
/// name the CPU. Unreadable (the bare PATH `java` stub) counts as no: the Java 8 the launcher downloads is always
/// readable. Everywhere else, and for Java 9+, always yes.
pub fn runs_legacy_natives(exe: &str, major: u32) -> bool {
    major > 8 || natives_cpu_matches(exe)
}

/// The Mach-O check itself, for any Java version: 1.8.9 on Java 21 loads the same LWJGL 2 natives as on Java 8, so an
/// Intel Java 21 under Rosetta on an Apple chip must be passed over too (the launcher then downloads its own).
fn natives_cpu_matches(exe: &str) -> bool {
    if !cfg!(target_os = "macos") {
        return true;
    }
    let path = std::fs::canonicalize(exe).unwrap_or_else(|_| PathBuf::from(exe));
    let mut head = Vec::new();
    std::fs::File::open(&path)
        .and_then(|f| std::io::Read::read_to_end(&mut std::io::Read::take(f, 4096), &mut head))
        .map(|_| if crate::armlwjgl::APPLE_CHIP { macho_has_arm64(&head) } else { macho_has_x86_64(&head) })
        .unwrap_or(false)
}

/// A thin arm64 Mach-O, or a universal one with an arm64 slice (macOS picks it on an Apple chip).
fn macho_has_arm64(b: &[u8]) -> bool {
    const ARM64: u32 = 0x0100_000c;
    let le = |o: usize| b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    let be = |o: usize| b.get(o..o + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]));
    match be(0) {
        Some(0xcffa_edfe) => le(4) == Some(ARM64),
        Some(0xcafe_babe) | Some(0xcafe_babf) => {
            let step = if be(0) == Some(0xcafe_babf) { 32 } else { 20 };
            let n = be(4).unwrap_or(0).min(16) as usize;
            (0..n).filter_map(|i| be(8 + i * step)).any(|c| c == ARM64)
        }
        _ => false,
    }
}

/// A thin x86_64 Mach-O, or a universal one with an x86_64 slice and no arm64 slice (macOS would pick arm64).
fn macho_has_x86_64(b: &[u8]) -> bool {
    const X86_64: u32 = 0x0100_0007;
    const ARM64: u32 = 0x0100_000c;
    let le = |o: usize| b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    let be = |o: usize| b.get(o..o + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]));
    match be(0) {
        Some(0xcffa_edfe) => le(4) == Some(X86_64), // MH_MAGIC_64, little-endian file
        Some(0xcafe_babe) | Some(0xcafe_babf) => {
            let wide = be(0) == Some(0xcafe_babf);
            let n = be(4).unwrap_or(0).min(16) as usize;
            let step = if wide { 32 } else { 20 };
            let cpus: Vec<u32> = (0..n).filter_map(|i| be(8 + i * step)).collect();
            cpus.contains(&X86_64) && !cpus.contains(&ARM64)
        }
        _ => false,
    }
}

#[cfg(windows)]
fn hide_window(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}

#[cfg(not(windows))]
fn hide_window(_: &mut std::process::Command) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macho_cpu_check() {
        let thin = |cpu: u32| [&0xcffa_edfeu32.to_be_bytes()[..], &cpu.to_le_bytes()[..]].concat();
        assert!(macho_has_x86_64(&thin(0x0100_0007)));
        assert!(!macho_has_x86_64(&thin(0x0100_000c)));
        let fat = |cpus: &[u32]| {
            let mut b = [0xcafe_babeu32.to_be_bytes(), (cpus.len() as u32).to_be_bytes()].concat();
            for c in cpus {
                b.extend_from_slice(&c.to_be_bytes());
                b.extend_from_slice(&[0u8; 16]);
            }
            b
        };
        assert!(macho_has_x86_64(&fat(&[0x0100_0007])));
        assert!(macho_has_arm64(&thin(0x0100_000c)));
        assert!(!macho_has_arm64(&thin(0x0100_0007)));
        assert!(macho_has_arm64(&fat(&[0x0100_0007, 0x0100_000c])));
        assert!(!macho_has_x86_64(&fat(&[0x0100_0007, 0x0100_000c])));
        assert!(!macho_has_x86_64(b"#!/bin/sh"));
        assert!(runs_legacy_natives("java", 21));
    }

    #[test]
    fn major_of_matches_java() {
        assert_eq!(major_of("java version \"1.8.0_202\" [64-bit]"), 8);
        assert_eq!(major_of("openjdk version \"21.0.5\" 2024-10-15 [64-bit]"), 21);
        assert_eq!(major_of("openjdk 17 2024"), 17);
        assert_eq!(major_of("not runnable"), -1);
        assert_eq!(major_of("java version \"25\" 2026"), 25);
        let picked = "Picked up JAVA_TOOL_OPTIONS: -Da=b\r\nopenjdk version \"21.0.5\" 2024-10-15\r\nOpenJDK Runtime Environment";
        assert_eq!(banner(picked), "openjdk version \"21.0.5\" 2024-10-15");
        assert_eq!(banner("no such option\nx"), "no such option");
    }

    /// Prints the Java choice as JSON for SOUR_PARITY_JAVA = {"home","profile","version","data","bundle"}; skipped when unset.
    #[test]
    fn parity_java_choice() {
        let Ok(spec) = std::env::var("SOUR_PARITY_JAVA") else { return };
        let spec: Value = serde_json::from_str(&spec).unwrap();
        let home = PathBuf::from(spec["home"].as_str().unwrap());
        let state: Value =
            serde_json::from_str(&std::fs::read_to_string(home.join(".sourclient").join("state.json")).unwrap()).unwrap();
        let profile = state["profiles"].as_array().unwrap().iter()
            .find(|p| non_blank(jstr(&p["name"]), "New Profile") == spec["profile"].as_str().unwrap()).unwrap();
        let data = spec["data"].as_str().unwrap();
        let game_root = crate::launch::jpath(&format!("{data}\\minecraft"));
        let merged = crate::launch::load_merged(&game_root, spec["version"].as_str().unwrap()).unwrap();
        let bundle = PathBuf::from(spec["bundle"].as_str().unwrap());
        let choice = choose(
            &Inputs {
                profile,
                settings: &state["settings"],
                data_dir: data,
                main_class: &merged.main_class,
                json_java_major: merged.java_major,
                modern_bundle: &bundle,
                home: &home,
            },
            &mut Probe::default(),
        );
        let out = match choice {
            Ok(Choice::Java { exec, modern_189 }) => {
                let (b, s) = modern_189.unwrap_or_default();
                serde_json::json!({"java": exec, "boot": b, "shim": s})
            }
            Ok(Choice::NeedsDownload(m)) => serde_json::json!({"download": m}),
            Err(e) => serde_json::json!({"error": e}),
        };
        println!("PARITY-JAVA {out}");
    }
}
