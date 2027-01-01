//! A self-contained JRE fetched from Azul (Zulu) or Adoptium (Temurin) when no suitable Java is installed, kept under
//! `<dataDir>/runtimes/temurin-<major>/` with a `.ready` marker. Ask `{major, dataDir}` (run.rs, during a launch).
//! Answers `{java}` or `{error}` (the launch fails with it); Err = a malformed ask.
//!
//! Windows gets the zip; Linux gets the tar.gz, unpacked by the system `tar` so the executable bits and the
//! JRE's own symlinks survive (a zip extract would lose both).

use crate::http::Client;
use serde_json::{json, Value};
use std::fs;
use std::path::{Component, Path, PathBuf};

pub trait Net {
    fn download(&self, url: &str, target: &Path) -> Result<(), String>;
    /// Whether an installed runtime runs; here so the tests can use a stand-in java.
    fn starts(&self, java: &Path) -> bool {
        crate::javasel::starts(java)
    }
}

impl Net for Client {
    fn download(&self, url: &str, target: &Path) -> Result<(), String> {
        self.download_to(url, target)
    }
}

pub fn handle_ask(ask: &Value, log: &mut dyn FnMut(String)) -> Result<Value, String> {
    let major = ask["major"].as_i64().filter(|m| *m > 0).ok_or("no major")?;
    let data_dir = PathBuf::from(ask["dataDir"].as_str().unwrap_or(""));
    if data_dir.as_os_str().is_empty() {
        return Err("no dataDir".into());
    }
    let client = Client::new()?;
    Ok(match ensure_runtime(&client, major, &data_dir, &arch_for(major), log) {
        Ok(java) => json!({ "java": java.display().to_string() }),
        Err(e) => json!({ "error": e }),
    })
}

/// The Adoptium arch for a runtime of `major`: the running CPU's. (An Apple-chip Mac's Java 8 is Azul Zulu, below -
/// 1.8.9 runs native there, with arm64 LWJGL 2 natives from armlwjgl.rs.)
fn arch_for(_major: i64) -> String {
    arch()
}

/// Apple chip, Java 8: Eclipse Temurin publishes no macOS aarch64 Java 8, Azul Zulu does. Pinned (URL + SHA-256 from
/// Azul's metadata API, package 2bd688b7), so a changed file fails instead of running.
const ZULU8_ARM_URL: &str = "https://cdn.azul.com/zulu/bin/zulu8.98.0.201-ca-jre8.0.514-macosx_aarch64.tar.gz";
const ZULU8_ARM_SHA256: &str = "1731820c55382fdf2cc49e99b90817b98035e3936f8a785670263820e0ea3fa3";

fn zulu8(major: i64) -> bool {
    crate::armlwjgl::APPLE_CHIP && major <= 8
}

/// The folder under `<data>/runtimes` a managed runtime of `major` lives in. The Apple-chip Java 8 has its own, so the
/// Intel `temurin-8` an earlier build downloaded is never mistaken for it.
pub fn runtime_dir(major: i64) -> String {
    if zulu8(major) { "zulu-8-arm64".into() } else { format!("temurin-{major}") }
}

/// Adoptium's arch name for the running CPU.
fn arch() -> String {
    match std::env::consts::ARCH {
        "aarch64" => "aarch64",
        "x86_64" => "x64",
        _ => "x86",
    }
    .into()
}

/// Adoptium's assets query for the newest GA JRE of `major` (its answer names the package link and SHA-256).
fn assets_url(major: i64, os: &str, arch: &str) -> String {
    format!("https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse")
}

/// (link, sha256) of the first package in an Adoptium assets answer; None unless both are there and sane.
fn adoptium_package(text: &str) -> Option<(String, String)> {
    let v: Value = serde_json::from_str(text).ok()?;
    v.as_array()?.iter().find_map(|a| {
        let pkg = &a["binary"]["package"];
        sane_package(pkg["link"].as_str()?, pkg["checksum"].as_str()?)
    })
}

/// Azul's package query, asked first: Adoptium took its API offline after its release secrets
/// leaked, and its SHA-256 comes from that same API. Adoptium is the backup (Azul has no Java 8 for Windows on ARM).
fn azul_url(major: i64, os: &str, arch: &str, ext: &str) -> String {
    let os = match os {
        "mac" => "macos",
        "linux" => "linux-glibc",
        other => other,
    };
    format!("https://api.azul.com/metadata/v1/zulu/packages/?java_version={major}&os={os}&arch={arch}&archive_type={ext}&java_package_type=jre&javafx_bundled=false&crac_supported=false&latest=true&release_status=ga&availability_types=CA&include_fields=sha256_hash&page_size=5")
}

/// (link, sha256) of the first package in an Azul answer, newest first; the same rules as `adoptium_package`.
fn azul_package(text: &str) -> Option<(String, String)> {
    let v: Value = serde_json::from_str(text).ok()?;
    v.as_array()?.iter().find_map(|p| sane_package(p["download_url"].as_str()?, p["sha256_hash"].as_str()?))
}

fn sane_package(link: &str, sha: &str) -> Option<(String, String)> {
    let (link, sha) = (link.trim().to_string(), sha.trim().to_lowercase());
    (link.starts_with("https://") && sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some((link, sha))
}

/// One vendor's package list, downloaded to `meta` and read with `parse`.
fn listed(net: &dyn Net, url: &str, meta: &Path, vendor: &str, parse: fn(&str) -> Option<(String, String)>) -> Result<(String, String), String> {
    let _ = fs::remove_file(meta);
    net.download(url, meta)?;
    let text = fs::read_to_string(meta).map_err(|e| format!("{}: {e}", meta.display()));
    let _ = fs::remove_file(meta);
    parse(&text?).ok_or_else(|| format!("{vendor} did not list a Java runtime with a checksum ({url})"))
}

pub fn ensure_runtime(net: &dyn Net, major: i64, data_dir: &Path, arch: &str, log: &mut dyn FnMut(String)) -> Result<PathBuf, String> {
    let root = data_dir.join("runtimes");
    let home = root.join(runtime_dir(major));
    let marker = home.join(".ready");
    if let Some(java) = find_java(&home) {
        if marker.exists() {
            if net.starts(&java) {
                return Ok(java);
            }
            log(format!("Java {major} is damaged and does not start. Downloading it again..."));
        }
    }
    fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    let (os, ext) = if cfg!(windows) {
        ("windows", "zip")
    } else if cfg!(target_os = "macos") {
        ("mac", "tar.gz")
    } else {
        ("linux", "tar.gz")
    };
    let dir = runtime_dir(major);
    // The package's link AND its SHA-256 come from the vendor's package API first, and the archive is checked
    // against that before it is unpacked (it used to be the binary redirect with no check).
    // Only a failed listing moves on to Adoptium: an archive that fails its checksum stays an error. The folder
    // keeps its `temurin-<major>` name whichever vendor filled it, because javasel looks there.
    let mut vendor = "Azul Zulu";
    let (url, want_sha) = if zulu8(major) {
        (ZULU8_ARM_URL.to_string(), ZULU8_ARM_SHA256.to_string())
    } else {
        let meta = root.join(format!("{dir}.assets.json"));
        match listed(net, &azul_url(major, os, arch, ext), &meta, vendor, azul_package) {
            Ok(package) => package,
            Err(why) => {
                log(format!("Azul Zulu is not available ({why}). Trying Eclipse Temurin..."));
                vendor = "Eclipse Temurin";
                listed(net, &assets_url(major, os, arch), &meta, vendor, adoptium_package).map_err(|e| format!("{why}; {e}"))?
            }
        }
    };
    let archive = root.join(format!("{dir}.{ext}"));
    if zulu8(major) {
        log(format!("No Java {major} found \u{2014} downloading Azul Zulu {major} (Apple chip)..."));
    } else {
        log(format!("No Java {major} found \u{2014} downloading {vendor} {major} ({os}/{arch})..."));
    }
    let _ = fs::remove_file(&archive);
    // A "Downloading x..." line, then .part -> SHA-256 check -> rename.
    log(format!("Downloading {dir}.{ext}..."));
    let part = root.join(format!("{dir}.{ext}.part"));
    net.download(&url, &part)?;
    {
        let bytes = fs::read(&part).map_err(|e| format!("{}: {e}", part.display()))?;
        let got = crate::cloakfiles::sha256_hex(&bytes);
        if !got.eq_ignore_ascii_case(&want_sha) {
            let _ = fs::remove_file(&part);
            return Err(format!("The Java {major} download did not match its checksum (got {got}); not installing it."));
        }
    }
    fs::rename(&part, &archive).map_err(|e| format!("{}: {e}", archive.display()))?;
    // A stale, partial or damaged install goes only now, so a failed download never leaves less than there was.
    remove_all(&home);
    fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    log(format!("Unpacking Java {major} runtime..."));
    let unpacked = if cfg!(windows) { extract_zip(&archive, &home) } else { extract_tar_gz(&archive, &home) };
    let _ = fs::remove_file(&archive);
    if let Err(e) = unpacked {
        remove_all(&home);
        return Err(e);
    }
    let Some(java) = find_java(&home) else {
        remove_all(&home);
        return Err(format!("Downloaded Java {major} runtime did not contain a java executable."));
    };
    fs::write(&marker, format!("{dir}\n")).map_err(|e| format!("{}: {e}", marker.display()))?;
    log(format!("Java {major} runtime ready: {}", java.display()));
    Ok(java)
}

/// A `java.exe` whose parent folder is `bin`, at most 6 levels down.
fn find_java(home: &Path) -> Option<PathBuf> {
    fn walk(dir: &Path, depth: usize) -> Option<PathBuf> {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in &entries {
            let is_bin = p.parent().and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("bin"));
            if p.is_file() && is_bin && p.file_name().and_then(|n| n.to_str()).is_some_and(crate::javasel::is_java_exe) {
                return Some(p.clone());
            }
        }
        if depth == 0 {
            return None;
        }
        entries.iter().filter(|p| p.is_dir()).find_map(|p| walk(p, depth - 1))
    }
    home.is_dir().then(|| walk(home, 5)).flatten()
}

/// `tar -xzf` into `target`. GNU and BSD tar both refuse absolute and `..` member names by default.
fn extract_tar_gz(archive: &Path, target: &Path) -> Result<(), String> {
    let out = std::process::Command::new("tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(target)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("tar: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("tar could not unpack {}: {}", archive.display(), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// Unzip into `target`, refusing any entry that would land outside it (zip slip).
fn extract_zip(archive: &Path, target: &Path) -> Result<(), String> {
    let f = fs::File::open(archive).map_err(|e| format!("{}: {e}", archive.display()))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("{}: {e}", archive.display()))?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        let rel = Path::new(&name);
        let escapes = rel.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir));
        if escapes {
            return Err(format!("Refusing zip entry that escapes the target directory: {name}"));
        }
        let out = target.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
            continue;
        }
        if let Some(dir) = out.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let mut file = fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        std::io::copy(&mut entry, &mut file).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    Ok(())
}

fn remove_all(dir: &Path) {
    if dir.exists() {
        let _ = fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use std::io::Write;
    use std::sync::Mutex;

    struct FakeNet {
        zip: Vec<u8>,
        calls: Mutex<Vec<String>>,
    }

    const PKG_LINK: &str = "https://cdn.azul.com/zulu/bin/jre.archive";

    impl Net for FakeNet {
        /// The package query answers with a package whose checksum is the archive's own; anything else is the archive.
        fn download(&self, url: &str, target: &Path) -> Result<(), String> {
            self.calls.lock().unwrap().push(url.into());
            if url.starts_with("https://api.azul.com/") {
                let body = json!([{ "download_url": PKG_LINK, "sha256_hash": crate::cloakfiles::sha256_hex(&self.zip) }]);
                return fs::write(target, body.to_string()).map_err(|e| e.to_string());
            }
            fs::write(target, &self.zip).map_err(|e| e.to_string())
        }
        fn starts(&self, java: &Path) -> bool {
            fs::read(java).unwrap() != b"damaged"
        }
    }

    /// A runtime with its marker but missing files was used for every launch and never repaired.
    #[cfg(windows)]
    #[test]
    fn a_damaged_runtime_is_downloaded_again() {
        struct Offline;
        impl Net for Offline {
            fn download(&self, _: &str, _: &Path) -> Result<(), String> {
                Err("offline".into())
            }
        }
        let d = temp("damaged");
        let net = FakeNet { zip: zip_of(&[("jre/bin/java.exe", b"exe"), ("jre/lib/modules", b"m")]), calls: Mutex::new(vec![]) };
        let java = ensure_runtime(&net, 25, &d, "x64", &mut |_| {}).unwrap();
        fs::write(&java, b"damaged").unwrap();
        fs::remove_file(d.join("runtimes/temurin-25/jre/lib/modules")).unwrap();
        // The real check refuses it too, and a failed download removes nothing.
        assert!(!crate::javasel::starts(&java));
        assert!(ensure_runtime(&Offline, 25, &d, "x64", &mut |_| {}).is_err());
        assert!(java.exists());
        let mut lines = vec![];
        ensure_runtime(&net, 25, &d, "x64", &mut |l| lines.push(l)).unwrap();
        assert!(lines[0].contains("damaged"), "{lines:?}");
        assert!(d.join("runtimes/temurin-25/jre/lib/modules").exists());
        assert_eq!(fs::read(&java).unwrap(), b"exe");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_adoptium_answer_must_carry_a_link_and_a_sha256() {
        let good = json!([{ "binary": { "package": { "link": "https://x/y.zip", "checksum": "AB".repeat(32) } } }]).to_string();
        assert_eq!(adoptium_package(&good), Some(("https://x/y.zip".into(), "ab".repeat(32))));
        assert_eq!(adoptium_package(&json!([{ "binary": { "package": { "link": "https://x/y.zip", "checksum": "" } } }]).to_string()), None);
        assert_eq!(adoptium_package(&json!([{ "binary": { "package": { "link": "http://x/y.zip", "checksum": "ab".repeat(32) } } }]).to_string()), None);
        assert_eq!(adoptium_package("[]"), None);
        assert_eq!(adoptium_package("not json"), None);
    }

    /// With one vendor's API offline (Adoptium's, that day) no new player could start the game.
    #[cfg(windows)]
    #[test]
    fn adoptium_serves_the_runtime_when_azul_is_offline() {
        const TEMURIN: &str = "https://github.com/adoptium/jre.zip";
        struct Offline {
            zip: Vec<u8>,
            sha: String,
        }
        impl Net for Offline {
            fn download(&self, url: &str, target: &Path) -> Result<(), String> {
                let body = match url {
                    u if u.contains("azul.com") => return Err("Download failed for x (HTTP 403)".into()),
                    u if u.contains("/v3/assets/") => json!([{ "binary": { "package": { "link": TEMURIN, "checksum": self.sha } } }]).to_string().into_bytes(),
                    TEMURIN => self.zip.clone(),
                    other => panic!("unexpected {other}"),
                };
                fs::write(target, body).map_err(|e| e.to_string())
            }
        }
        let d = temp("backup");
        let zip = zip_of(&[("jdk-21-jre/bin/java.exe", b"exe")]);
        let bad = Offline { zip: zip.clone(), sha: "00".repeat(32) };
        assert!(ensure_runtime(&bad, 21, &d, "x64", &mut |_| {}).unwrap_err().contains("checksum"));
        assert!(!d.join("runtimes/temurin-21").exists());
        let good = Offline { sha: crate::cloakfiles::sha256_hex(&zip), zip };
        let java = ensure_runtime(&good, 21, &d, "x64", &mut |_| {}).unwrap();
        assert_eq!(java, d.join("runtimes/temurin-21/jdk-21-jre/bin/java.exe"));
        assert!(d.join("runtimes/temurin-21/.ready").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn a_download_that_does_not_match_its_checksum_is_not_installed() {
        struct Lying;
        impl Net for Lying {
            fn download(&self, url: &str, target: &Path) -> Result<(), String> {
                let body = if url.starts_with("https://api.azul.com/") {
                    json!([{ "download_url": PKG_LINK, "sha256_hash": "00".repeat(32) }]).to_string().into_bytes()
                } else {
                    b"tampered".to_vec()
                };
                fs::write(target, body).map_err(|e| e.to_string())
            }
        }
        let d = temp("lying");
        let err = ensure_runtime(&Lying, 17, &d, "x64", &mut |_| {}).unwrap_err();
        assert!(err.contains("checksum"), "{err}");
        assert!(find_java(&d.join("runtimes/temurin-17")).is_none());
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(vec![]);
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            for (name, bytes) in entries {
                z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(bytes).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sour-temurin-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[cfg(windows)]
    #[test]
    fn downloads_unpacks_marks_then_reuses() {
        let d = temp("ok");
        let net = FakeNet { zip: zip_of(&[("jdk8u492-b09-jre/bin/java.exe", b"exe"), ("jdk8u492-b09-jre/lib/rt.jar", b"rt")]), calls: Mutex::new(vec![]) };
        let mut lines = vec![];
        let java = ensure_runtime(&net, 8, &d, "x64", &mut |l| lines.push(l)).unwrap();
        assert_eq!(java, d.join("runtimes/temurin-8/jdk8u492-b09-jre/bin/java.exe"));
        assert_eq!(net.calls.lock().unwrap()[0], azul_url(8, "windows", "x64", "zip"));
        assert_eq!(net.calls.lock().unwrap()[1], PKG_LINK);
        assert_eq!(lines[0], "No Java 8 found \u{2014} downloading Azul Zulu 8 (windows/x64)...");
        assert_eq!(lines.last().unwrap(), &format!("Java 8 runtime ready: {}", java.display()));
        assert_eq!(fs::read_to_string(d.join("runtimes/temurin-8/.ready")).unwrap(), "temurin-8\n");
        assert!(!d.join("runtimes/temurin-8.zip").exists(), "the archive is removed");
        // Ready: reused with no network.
        assert_eq!(ensure_runtime(&net, 8, &d, "x64", &mut |_| {}).unwrap(), java);
        assert_eq!(net.calls.lock().unwrap().len(), 2);
        // A half-finished one (no marker) is wiped and fetched again.
        fs::remove_file(d.join("runtimes/temurin-8/.ready")).unwrap();
        fs::write(d.join("runtimes/temurin-8/leftover.txt"), b"x").unwrap();
        ensure_runtime(&net, 8, &d, "x64", &mut |_| {}).unwrap();
        assert_eq!(net.calls.lock().unwrap().len(), 4);
        assert!(!d.join("runtimes/temurin-8/leftover.txt").exists());
        let _ = fs::remove_dir_all(&d);
    }

    /// The Linux leg: Adoptium's tar.gz, unpacked by tar with the java binary still executable.
    #[cfg(not(windows))]
    fn tar_gz_of(entries: &[(&str, &[u8], u32)]) -> Vec<u8> {
        use std::os::unix::fs::PermissionsExt;
        let src = std::env::temp_dir().join(format!("sc-tar-src-{}-{}", std::process::id(), entries.len()));
        let _ = fs::remove_dir_all(&src);
        for (name, body, mode) in entries {
            let p = src.join(name);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, body).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(*mode)).unwrap();
        }
        let out = src.with_extension("tar.gz");
        let top: Vec<String> = fs::read_dir(&src).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        let ok = std::process::Command::new("tar").arg("-czf").arg(&out).arg("-C").arg(&src).args(&top).status().unwrap();
        assert!(ok.success());
        let bytes = fs::read(&out).unwrap();
        let _ = fs::remove_dir_all(&src);
        let _ = fs::remove_file(&out);
        bytes
    }

    #[cfg(not(windows))]
    #[test]
    fn linux_downloads_the_tar_gz_and_keeps_java_executable() {
        use std::os::unix::fs::PermissionsExt;
        let d = temp("linux");
        // Adoptium's Mac tarball nests the JRE in an app bundle layout; find_java has to walk into it.
        let (os, inner) = if cfg!(target_os = "macos") { ("mac", "jdk8u492-b09-jre/Contents/Home") } else { ("linux", "jdk8u492-b09-jre") };
        let (java_entry, rt_entry) = (format!("{inner}/bin/java"), format!("{inner}/lib/rt.jar"));
        let archive = tar_gz_of(&[(java_entry.as_str(), b"#!/bin/sh\n", 0o755), (rt_entry.as_str(), b"rt", 0o644)]);
        let net = FakeNet { zip: archive.clone(), calls: Mutex::new(vec![]) };
        let mut lines = vec![];
        // An Apple-chip build fetches its Java 8 from Azul with a pinned checksum (below), so the Temurin path is
        // exercised with Java 11 there.
        let m = if crate::armlwjgl::APPLE_CHIP { 11 } else { 8 };
        let java = ensure_runtime(&net, m, &d, "x64", &mut |l| lines.push(l)).unwrap();
        assert_eq!(java, d.join(format!("runtimes/temurin-{m}/{inner}/bin/java")));
        assert_eq!(net.calls.lock().unwrap()[0], azul_url(m, os, "x64", "tar.gz"));
        assert_eq!(net.calls.lock().unwrap()[1], PKG_LINK);
        assert_eq!(lines[0], format!("No Java {m} found \u{2014} downloading Azul Zulu {m} ({os}/x64)..."));
        assert!(fs::metadata(&java).unwrap().permissions().mode() & 0o111 != 0, "java must stay executable");
        assert!(!d.join(format!("runtimes/temurin-{m}.tar.gz")).exists(), "the archive is removed");
        assert_eq!(ensure_runtime(&net, m, &d, "x64", &mut |_| {}).unwrap(), java);
        if crate::armlwjgl::APPLE_CHIP {
            let zulu = FakeNet { zip: archive, calls: Mutex::new(vec![]) };
            let err = ensure_runtime(&zulu, 8, &d, "aarch64", &mut |_| {}).unwrap_err();
            assert!(err.contains("checksum"), "{err}");
            assert_eq!(zulu.calls.lock().unwrap()[0], ZULU8_ARM_URL);
            assert!(find_java(&d.join("runtimes/zulu-8-arm64")).is_none());
        }
        assert_eq!(net.calls.lock().unwrap().len(), 2);
        // Not a gzip at all: an error, and nothing half-made is left.
        let junk = FakeNet { zip: b"not an archive".to_vec(), calls: Mutex::new(vec![]) };
        assert!(ensure_runtime(&junk, 17, &d, "x64", &mut |_| {}).is_err());
        assert!(!d.join("runtimes/temurin-17").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn a_bad_archive_leaves_nothing_behind() {
        let d = temp("bad");
        let no_java = FakeNet { zip: zip_of(&[("jre/lib/rt.jar", b"rt")]), calls: Mutex::new(vec![]) };
        assert_eq!(ensure_runtime(&no_java, 17, &d, "x64", &mut |_| {}).unwrap_err(), "Downloaded Java 17 runtime did not contain a java executable.");
        assert!(!d.join("runtimes/temurin-17").exists());
        let slip = FakeNet { zip: zip_of(&[("../evil.exe", b"x"), ("jre/bin/java.exe", b"exe")]), calls: Mutex::new(vec![]) };
        assert!(ensure_runtime(&slip, 17, &d, "x64", &mut |_| {}).unwrap_err().starts_with("Refusing zip entry"));
        assert!(!d.join("runtimes/evil.exe").exists() && !d.join("runtimes/temurin-17").exists());
        let _ = fs::remove_dir_all(&d);
    }

    /// The real client with one vendor refused.
    struct Without(Client, &'static str);
    impl Net for Without {
        fn download(&self, url: &str, target: &Path) -> Result<(), String> {
            if url.contains(self.1) { Err("refused by the test".into()) } else { self.0.download_to(url, target) }
        }
    }

    /// Opt-in: SOUR_LIVE_AZUL=<major> takes that JRE from Azul for real and runs it.
    #[test]
    fn live_azul() {
        let Some(major) = std::env::var("SOUR_LIVE_AZUL").ok().and_then(|v| v.parse::<i64>().ok()) else { return };
        let d = temp(&format!("live-azul-{major}"));
        let java = ensure_runtime(&Without(Client::new().unwrap(), "adoptium"), major, &d, &arch(), &mut |l| println!("{l}")).unwrap();
        let out = std::process::Command::new(&java).arg("-version").output().unwrap();
        let text = String::from_utf8_lossy(&out.stderr);
        println!("{text}");
        assert!(out.status.success() && text.contains("Zulu") && text.contains("64-Bit"), "{text}");
        let _ = fs::remove_dir_all(&d);
    }

    /// Opt-in: SOUR_LIVE_TEMURIN=1 downloads a real Temurin 8 JRE (~40 MB) into a temp dir and runs `java -version`.
    #[test]
    fn live_temurin_8() {
        if std::env::var("SOUR_LIVE_TEMURIN").ok().as_deref() != Some("1") {
            return;
        }
        let d = temp("live");
        let started = std::time::Instant::now();
        let java = ensure_runtime(&Without(Client::new().unwrap(), "azul.com"), 8, &d, &arch(), &mut |l| println!("{l}")).unwrap();
        println!("ready in {} ms", started.elapsed().as_millis());
        let out = std::process::Command::new(&java).arg("-version").output().unwrap();
        let text = String::from_utf8_lossy(&out.stderr);
        println!("{text}");
        assert!(text.contains("1.8.0") && text.contains("Temurin"), "{text}");
        let _ = fs::remove_dir_all(&d);
    }
}
