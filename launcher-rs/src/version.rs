//! The version step of a launch: install the mod loader's version json, then fetch every json in the
//! `inheritsFrom` chain, so the merge that follows only reads files. Ask `{profile, dataDir}` (run.rs);
//! answers `{versionId}` or `{error}` (the launch fails with it); Err = declined (a malformed ask, or a Forge
//! version outside the table).
//!
//! The tables hold only the loader builds this launcher installs. Forge 1.8.9 is the legacy installer: its
//! `install_profile.json` `versionInfo` with `downloads.client` pointed at the universal jar, written with
//! `jjson::stringify` on every launch. Fabric 1.21.11 is the profile json shipped in the launcher, written only
//! when the file on disk differs.

use crate::http::{sha1_file, Client};
use crate::jjson::{self, J};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const VERSION_MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/";

struct ForgeBuild {
    mc: &'static str,
    /// `group:artifact:version` -> `net/minecraftforge/forge/<v>/forge-<v>-<classifier>.jar`.
    version: &'static str,
    installer_sha1: &'static str,
    universal_sha1: &'static str,
    fallback_id: &'static str,
}

const FORGE: [ForgeBuild; 1] = [ForgeBuild {
    mc: "1.8.9",
    version: "1.8.9-11.15.1.2318-1.8.9",
    installer_sha1: "ec0293ff0776b8831f2ed90511bab76e635dda0c",
    universal_sha1: "beda619c465af293e63952dd573c137c17c0a4cd",
    fallback_id: "1.8.9-forge1.8.9-11.15.1.2318",
}];

impl ForgeBuild {
    fn file(&self, classifier: &str) -> String {
        format!("forge-{}-{classifier}.jar", self.version)
    }
    fn url(&self, classifier: &str) -> String {
        format!("{FORGE_MAVEN}net/minecraftforge/forge/{}/{}", self.version, self.file(classifier))
    }
}

struct FabricBuild {
    mc: &'static str,
    loader: &'static str,
    json: &'static str,
    /// Offered to everyone: named in refusal texts and accepted by the modpack importer. A non-public row installs
    /// only for a profile already set to it, which only a dev machine can do (`profiles::fabric_versions`).
    public: bool,
}

const FABRIC: [FabricBuild; 2] = [
    FabricBuild {
        mc: "1.21.11",
        loader: "0.19.5",
        json: include_str!("../../src/main/resources/fabric/fabric-loader-0.19.5-1.21.11.json"),
        public: true,
    },
    // 26.3 (dev only until it is launch-proved through the launcher): Fabric meta's profile json.
    FabricBuild {
        mc: "26.3",
        loader: "0.20.1",
        json: include_str!("../../src/main/resources/fabric/fabric-loader-0.20.1-26.3.json"),
        public: false,
    },
];

fn public_fabric() -> impl Iterator<Item = &'static FabricBuild> {
    FABRIC.iter().filter(|b| b.public)
}

impl FabricBuild {
    fn id(&self) -> String {
        format!("fabric-loader-{}-{}", self.loader, self.mc)
    }
}

/// Whether this launcher can install `loader` (Forge / Fabric / Vanilla, any case) for Minecraft `mc`: the same
/// tables Play reads, so the modpack importer cannot drift from what actually launches.
pub(crate) fn supported(loader: &str, mc: &str) -> bool {
    match loader.to_lowercase().as_str() {
        "forge" => FORGE.iter().any(|b| b.mc == mc),
        "fabric" => public_fabric().any(|b| b.mc == mc),
        "vanilla" | "" => !mc.trim().is_empty(),
        _ => false,
    }
}

/// The Fabric loader version installed for `mc` (packs may name another).
pub(crate) fn fabric_loader(mc: &str) -> Option<&'static str> {
    public_fabric().find(|b| b.mc == mc).map(|b| b.loader)
}

/// "1.8.9 (Forge) and 1.21.11 (Fabric)": what a pack must target, for the refusal message.
pub(crate) fn supported_text() -> String {
    let mut parts: Vec<String> = FORGE.iter().map(|b| format!("{} (Forge)", b.mc)).collect();
    parts.extend(public_fabric().map(|b| format!("{} (Fabric)", b.mc)));
    match parts.len() {
        0 => String::new(),
        1 => parts.remove(0),
        _ => {
            let last = parts.pop().unwrap_or_default();
            format!("{} and {last}", parts.join(", "))
        }
    }
}

fn forge_text() -> String {
    FORGE.iter().map(|b| b.mc).collect::<Vec<_>>().join(", ")
}

fn fabric_text() -> String {
    public_fabric().map(|b| b.mc).collect::<Vec<_>>().join(", ")
}

/// A loader name reduced to its family (`neoforge`, `quilt`, `fabric`, `forge`, `any`, else `vanilla`).
pub fn normalize_loader(value: &str) -> &'static str {
    let lower = value.to_lowercase();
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

/// What the step needs from the network (a trait, so tests run offline).
pub trait Net {
    fn text(&self, url: &str) -> Result<String, String>;
    fn download(&self, url: &str, temp: &Path) -> Result<(), String>;
}

impl Net for Client {
    fn text(&self, url: &str) -> Result<String, String> {
        self.get_text(url)
    }
    fn download(&self, url: &str, temp: &Path) -> Result<(), String> {
        self.download_to(url, temp)
    }
}

pub struct Profile<'a> {
    pub name: &'a str,
    pub game_version: &'a str,
    pub mod_loader: &'a str,
}

/// The ask: `{profile:{name, gameVersion, modLoader}, dataDir}` -> the answer fields (see the module doc).
pub fn handle_ask(ask: &Value, log: &mut dyn FnMut(String)) -> Result<Value, String> {
    let p = &ask["profile"];
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let (name, game, loader) = (s(&p["name"]), s(&p["gameVersion"]), s(&p["modLoader"]));
    let data_dir = PathBuf::from(s(&ask["dataDir"]));
    if data_dir.as_os_str().is_empty() {
        return Err("no dataDir".into());
    }
    if let Some(reason) = forge_outside_table(&game, &loader) {
        return Err(reason);
    }
    let client = Client::new()?;
    let profile = Profile { name: &name, game_version: &game, mod_loader: &loader };
    Ok(match run(&client, &data_dir, &profile, log) {
        Ok(id) => json!({ "versionId": id }),
        Err(e) => json!({ "error": e }),
    })
}

/// A Forge profile on anything but this table's versions (latest-* included) is DECLINED before anything is
/// fetched.
fn forge_outside_table(game: &str, loader: &str) -> Option<String> {
    (normalize_loader(loader) == "forge" && !FORGE.iter().any(|b| b.mc == game))
        .then(|| format!("Forge {game} is not supported (supported: {})", forge_text()))
}

/// Resolve the version id (installing the loader json) and make sure the whole chain is on disk.
pub fn run(net: &dyn Net, data_dir: &Path, profile: &Profile, log: &mut dyn FnMut(String)) -> Result<String, String> {
    let id = resolve(net, data_dir, profile, log)?;
    let game_root = data_dir.join("minecraft");
    let mut next = Some(id.clone());
    let mut seen = vec![];
    while let Some(v) = next.take() {
        if seen.contains(&v) {
            break; // A chain that names itself would loop forever, and is not a launchable version anyway.
        }
        let raw = raw_version(net, &game_root, &v, log)?;
        seen.push(v);
        next = raw.get("inheritsFrom").and_then(J::str).filter(|p| !jjson::java_blank(p)).map(str::to_string);
    }
    Ok(id)
}

fn resolve(net: &dyn Net, data_dir: &Path, profile: &Profile, log: &mut dyn FnMut(String)) -> Result<String, String> {
    let base = match profile.game_version {
        "latest-release" => latest(net, "release", log)?,
        "latest-snapshot" => latest(net, "snapshot", log)?,
        other => other.to_string(),
    };
    let (forge, fabric) = (forge_text(), fabric_text());
    match normalize_loader(profile.mod_loader) {
        "vanilla" => Ok(base),
        "forge" => match FORGE.iter().find(|b| b.mc == base) {
            Some(b) => forge_install(net, data_dir, b, log),
            None => Err(format!(
                "This launcher can only install Forge for {forge}, and \"{}\" is set to {base}. Set its loader to Vanilla to play {base}, or its version to {forge} to play with SourClient (Fabric runs on {fabric}).",
                profile.name
            )),
        },
        "fabric" => match FABRIC.iter().find(|b| b.mc == base) {
            Some(b) => fabric_install(data_dir, b, log),
            None => Err(format!(
                "This launcher can only install Fabric for {fabric}, and \"{}\" is set to {base}. Set its loader to Vanilla to play {base}, or its version to {fabric} to play with SourClient.",
                profile.name
            )),
        },
        _ => Err(format!(
            "\"{}\" is set to the {} loader, which this launcher does not install. Use Forge on {forge}, Fabric on {fabric}, or Vanilla on any version.",
            profile.name, profile.mod_loader
        )),
    }
}

fn manifest(net: &dyn Net) -> Result<J, String> {
    jjson::parse(&net.text(VERSION_MANIFEST_URL)?)
}

fn latest(net: &dyn Net, kind: &str, log: &mut dyn FnMut(String)) -> Result<String, String> {
    let root = manifest(net)?;
    let value = root.get("latest").and_then(|l| l.get(kind)).and_then(J::str).unwrap_or("").to_string();
    if jjson::java_blank(&value) {
        return Err(format!("Couldn't resolve latest {kind} version."));
    }
    log(format!("Latest {kind} is {value}."));
    Ok(value)
}

/// One version json: the local file, else the manifest's url for it, fetched and written as it came.
fn raw_version(net: &dyn Net, game_root: &Path, id: &str, log: &mut dyn FnMut(String)) -> Result<J, String> {
    let local = game_root.join("versions").join(id).join(format!("{id}.json"));
    if !local.exists() {
        crate::seed::try_copy(&local, "", log);
    }
    if local.exists() {
        let text = fs::read_to_string(&local).map_err(|e| format!("{}: {e}", local.display()))?;
        return jjson::parse(&text);
    }
    let root = manifest(net)?;
    let url = root
        .get("versions")
        .and_then(|v| match v {
            J::List(items) => items.iter().find(|e| e.get("id").and_then(J::str) == Some(id)),
            _ => None,
        })
        .and_then(|e| e.get("url"))
        .and_then(J::str)
        .unwrap_or("")
        .to_string();
    if jjson::java_blank(&url) {
        return Err(format!("Version metadata URL not found for {id}."));
    }
    log(format!("Fetching version metadata for {id}..."));
    let text = net.text(&url)?;
    if let Some(dir) = local.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(&local, &text).map_err(|e| format!("{}: {e}", local.display()))?;
    jjson::parse(&text)
}

/// Download to `target` unless a present file already has the right SHA-1.
fn download_file(net: &dyn Net, url: &str, target: &Path, sha1: &str, log: &mut dyn FnMut(String)) -> Result<(), String> {
    if target.exists() && sha1_file(target).is_ok_and(|h| h.eq_ignore_ascii_case(sha1)) {
        return Ok(());
    }
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if crate::seed::try_copy(target, sha1, log) {
        return Ok(());
    }
    let name = target.file_name().unwrap_or_default().to_string_lossy().into_owned();
    log(format!("Downloading {name}..."));
    let temp = target.with_file_name(format!("{name}.part"));
    net.download(url, &temp)?;
    let actual = sha1_file(&temp)?;
    if !actual.eq_ignore_ascii_case(sha1) {
        let _ = fs::remove_file(&temp);
        return Err(format!("SHA-1 mismatch for {name}. expected={sha1} actual={actual}"));
    }
    fs::rename(&temp, target).map_err(|e| format!("{}: {e}", target.display()))
}

/// Install Forge from a legacy installer (its `versionInfo`).
fn forge_install(net: &dyn Net, data_dir: &Path, b: &ForgeBuild, log: &mut dyn FnMut(String)) -> Result<String, String> {
    let jar = data_dir.join("cache").join("forge").join(b.file("installer"));
    download_file(net, &b.url("installer"), &jar, b.installer_sha1, log)?;
    let profile = read_entry(&jar, "install_profile.json")?;
    let mut info = match profile.get("versionInfo") {
        Some(v @ J::Map(m)) if !m.is_empty() => v.clone(),
        _ => return Err("Forge installer did not contain a legacy versionInfo block.".into()),
    };
    let mut id = info.get("id").and_then(J::str).unwrap_or("").to_string();
    if jjson::java_blank(&id) {
        id = b.fallback_id.to_string();
        info.put("id", J::Str(id.clone()));
    }
    let mut downloads = match info.get("downloads") {
        Some(m @ J::Map(_)) => m.clone(),
        _ => J::Map(vec![]),
    };
    let mut client = match downloads.get("client") {
        Some(m @ J::Map(_)) => m.clone(),
        _ => J::Map(vec![]),
    };
    client.put("url", J::Str(b.url("universal")));
    client.put("sha1", J::Str(b.universal_sha1.into()));
    downloads.put("client", client);
    info.put("downloads", downloads);
    let dir = data_dir.join("minecraft").join("versions").join(&id);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(format!("{id}.json"));
    fs::write(&file, jjson::stringify(&info)).map_err(|e| format!("{}: {e}", file.display()))?;
    log(format!("Forge {} metadata installed as {id}.", b.mc));
    Ok(id)
}

/// One json entry out of a jar; an absent entry is an empty map.
fn read_entry(jar: &Path, entry: &str) -> Result<J, String> {
    let f = fs::File::open(jar).map_err(|e| format!("{}: {e}", jar.display()))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("{}: {e}", jar.display()))?;
    let Ok(mut e) = zip.by_name(entry) else { return Ok(J::Map(vec![])) };
    let mut bytes = vec![];
    std::io::Read::read_to_end(&mut e, &mut bytes).map_err(|e| format!("{entry}: {e}"))?;
    jjson::parse(&String::from_utf8_lossy(&bytes))
}

/// Install Fabric from the shipped profile (the json is compiled in, so no Fabric meta fetch is needed).
fn fabric_install(data_dir: &Path, b: &FabricBuild, log: &mut dyn FnMut(String)) -> Result<String, String> {
    let id = b.id();
    let profile = jjson::parse(b.json).map_err(|e| format!("The Fabric profile for {} is not valid json: {e}", b.mc))?;
    let field = |k: &str| profile.get(k).and_then(J::str).unwrap_or("").to_string();
    let (pid, parent, main) = (field("id"), field("inheritsFrom"), field("mainClass"));
    if pid != id || parent != b.mc || !main.to_lowercase().contains("knot") {
        return Err(format!("The Fabric profile for {} is not what was asked for (id \"{pid}\", inheritsFrom \"{parent}\", mainClass \"{main}\").", b.mc));
    }
    let dir = data_dir.join("minecraft").join("versions").join(&id);
    let file = dir.join(format!("{id}.json"));
    let same = fs::read_to_string(&file).is_ok_and(|t| t == b.json);
    if !same {
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        fs::write(&file, b.json).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    log(if same {
        format!("Fabric Loader {} for {} already installed.", b.loader, b.mc)
    } else {
        format!("Fabric Loader {} for {} installed as {id}.", b.loader, b.mc)
    });
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    struct FakeNet {
        texts: HashMap<String, String>,
        files: HashMap<String, Vec<u8>>,
        calls: Mutex<Vec<String>>,
    }

    impl Net for FakeNet {
        fn text(&self, url: &str) -> Result<String, String> {
            self.calls.lock().unwrap().push(url.into());
            self.texts.get(url).cloned().ok_or_else(|| format!("404 {url}"))
        }
        fn download(&self, url: &str, temp: &Path) -> Result<(), String> {
            self.calls.lock().unwrap().push(format!("DL {url}"));
            fs::write(temp, self.files.get(url).ok_or("404")?).map_err(|e| e.to_string())
        }
    }

    fn net() -> FakeNet {
        let manifest = r#"{"latest":{"release":"1.21.11","snapshot":"25w99a"},"versions":[{"id":"1.21.11","url":"https://m/1.21.11.json"},{"id":"1.8.9","url":"https://m/1.8.9.json"}]}"#;
        let mut texts = HashMap::new();
        texts.insert(VERSION_MANIFEST_URL.to_string(), manifest.to_string());
        texts.insert("https://m/1.21.11.json".into(), "{\"id\":\"1.21.11\",\"mainClass\":\"x\"}\n".into());
        texts.insert("https://m/1.8.9.json".into(), "{\"id\":\"1.8.9\"}".into());
        FakeNet { texts, files: HashMap::new(), calls: Mutex::new(vec![]) }
    }

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sour-version-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn go(n: &FakeNet, d: &Path, game: &str, loader: &str) -> (Result<String, String>, Vec<String>) {
        let mut lines = vec![];
        let r = run(n, d, &Profile { name: "P", game_version: game, mod_loader: loader }, &mut |l| lines.push(l));
        (r, lines)
    }

    #[test]
    fn vanilla_latest_and_the_chain_is_fetched_once() {
        let d = temp("vanilla");
        let n = net();
        let (r, lines) = go(&n, &d, "latest-release", "Vanilla");
        assert_eq!(r.unwrap(), "1.21.11");
        assert_eq!(lines, vec!["Latest release is 1.21.11.", "Fetching version metadata for 1.21.11..."]);
        // Written as it came, byte for byte.
        assert_eq!(fs::read_to_string(d.join("minecraft/versions/1.21.11/1.21.11.json")).unwrap(), "{\"id\":\"1.21.11\",\"mainClass\":\"x\"}\n");
        let (_, lines) = go(&n, &d, "1.21.11", "vanilla");
        assert!(lines.is_empty(), "on disk now: {lines:?}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn fabric_writes_the_shipped_profile_then_fetches_its_parent() {
        let d = temp("fabric");
        let n = net();
        let (r, lines) = go(&n, &d, "1.21.11", "Fabric");
        assert_eq!(r.unwrap(), "fabric-loader-0.19.5-1.21.11");
        assert_eq!(lines, vec!["Fabric Loader 0.19.5 for 1.21.11 installed as fabric-loader-0.19.5-1.21.11.", "Fetching version metadata for 1.21.11..."]);
        assert_eq!(fs::read_to_string(d.join("minecraft/versions/fabric-loader-0.19.5-1.21.11/fabric-loader-0.19.5-1.21.11.json")).unwrap(), FABRIC[0].json);
        let (_, lines) = go(&n, &d, "1.21.11", "fabric");
        assert_eq!(lines, vec!["Fabric Loader 0.19.5 for 1.21.11 already installed."]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn fabric_263_installs_but_is_not_offered_to_packs_or_named_in_refusals() {
        let d = temp("fabric263");
        let b = FABRIC.iter().find(|b| b.mc == "26.3").unwrap();
        let mut lines = vec![];
        assert_eq!(fabric_install(&d, b, &mut |l| lines.push(l)).unwrap(), "fabric-loader-0.20.1-26.3");
        assert_eq!(lines, vec!["Fabric Loader 0.20.1 for 26.3 installed as fabric-loader-0.20.1-26.3."]);
        assert!(!supported("fabric", "26.3") && supported("fabric", "1.21.11"));
        assert_eq!(fabric_loader("26.3"), None);
        assert_eq!(fabric_text(), "1.21.11");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn forge_versions_outside_the_table_are_refused_before_any_download() {
        let ask = |game: &str, loader: &str| handle_ask(&json!({"profile": {"name": "P", "gameVersion": game, "modLoader": loader}, "dataDir": "C:/nonexistent-sc-rs-decline"}), &mut |_| {});
        for game in ["1.12.2", "1.20.1", "latest-release"] {
            let declined = ask(game, "Forge").unwrap_err();
            assert!(declined.contains("is not supported"), "{game}: {declined}");
        }
        assert!(forge_outside_table("1.8.9", "forge").is_none());
        assert!(forge_outside_table("1.20.1", "fabric").is_none(), "Fabric's refusal stays Rust's (same table as Java's)");
    }

    #[test]
    fn unsupported_loaders_say_what_java_says() {
        let d = temp("refuse");
        let n = net();
        assert_eq!(go(&n, &d, "1.12.2", "Forge").0.unwrap_err(), "This launcher can only install Forge for 1.8.9, and \"P\" is set to 1.12.2. Set its loader to Vanilla to play 1.12.2, or its version to 1.8.9 to play with SourClient (Fabric runs on 1.21.11).");
        assert_eq!(go(&n, &d, "1.20.1", "fabric").0.unwrap_err(), "This launcher can only install Fabric for 1.21.11, and \"P\" is set to 1.20.1. Set its loader to Vanilla to play 1.20.1, or its version to 1.21.11 to play with SourClient.");
        assert_eq!(go(&n, &d, "1.20.1", "NeoForge").0.unwrap_err(), "\"P\" is set to the NeoForge loader, which this launcher does not install. Use Forge on 1.8.9, Fabric on 1.21.11, or Vanilla on any version.");
        assert_eq!(go(&n, &d, "9.9", "vanilla").0.unwrap_err(), "Version metadata URL not found for 9.9.");
        let _ = fs::remove_dir_all(&d);
    }

    /// Byte-identical output: the scratch data dir holds the Forge installer jar and a version json written by
    /// an earlier 1.8.9 launch (its id comes from the installer's versionInfo).
    /// Skipped unless SOUR_TEST_JAVA_DATA names that data dir and the installer is in it.
    #[test]
    fn forge_189_json_is_byte_identical_to_javas() {
        const ID: &str = "1.8.9-forge1.8.9-11.15.1.2318-1.8.9";
        // The Java launcher's data folder, from SOUR_TEST_JAVA_DATA; skipped when unset.
        let Some(java_dir) = std::env::var_os("SOUR_TEST_JAVA_DATA") else { return };
        let java_dir = Path::new(&java_dir);
        let b = &FORGE[0];
        let Ok(bytes) = fs::read(java_dir.join("cache/forge").join(b.file("installer"))) else { return };
        let want = fs::read_to_string(java_dir.join("minecraft/versions").join(ID).join(format!("{ID}.json"))).expect("Java's 1.8.9 Forge json next to its installer");
        let d = temp("forge");
        let mut n = net();
        n.files.insert(b.url("installer"), bytes);
        let (r, lines) = go(&n, &d, "1.8.9", "Forge");
        assert_eq!(r.unwrap(), ID);
        assert_eq!(lines[0], format!("Downloading {}...", b.file("installer")));
        assert_eq!(lines[1], format!("Forge 1.8.9 metadata installed as {ID}."));
        let ours = fs::read_to_string(d.join("minecraft/versions").join(ID).join(format!("{ID}.json"))).unwrap();
        assert_eq!(ours.len(), want.len());
        assert!(ours == want, "Rust's Forge json differs from Java's");
        // Second time: the cached installer passes its SHA-1, nothing is downloaded.
        let dl = |n: &FakeNet| n.calls.lock().unwrap().iter().filter(|c| c.starts_with("DL ")).count();
        let before = dl(&n);
        go(&n, &d, "1.8.9", "forge").0.unwrap();
        assert_eq!(dl(&n), before);
        let _ = fs::remove_dir_all(&d);
    }
}
