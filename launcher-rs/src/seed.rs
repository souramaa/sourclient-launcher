//! Game files from another install on this machine, before the network.
//!
//! On Linux a player who dual-boots usually already has every big game file on the Windows partition:
//! `C:\Users\<name>\SourClientData\minecraft` (ours) and `...\AppData\Roaming\.minecraft` (Mojang's). The
//! assets, libraries and game jars are the same bytes on both systems, so a download the launcher is
//! about to make is first looked for there, by the same relative path, and copied when it is found and its
//! SHA-1 matches. Only what the other install lacks (the Linux natives, a Linux Java) still comes off the
//! network, which matters to a player on a small data allowance.
//!
//! The other install is only ever READ: an NTFS partition is often mounted read-only (Windows fast
//! startup), and writing into a Windows install from Linux would be a surprise anyway.
//!
//! Where the roots come from, first hit wins:
//! - `SOUR_SEED_DIRS` (':'-separated); `off` disables the feature.
//! - `<home>/SourClientData/settings/windows-game-files.txt`, one folder per line (`#` comments); a line
//!   `off` disables it. A folder may be a `SourClientData`, a `.minecraft`, or a `Users/<name>` folder.
//! - Linux only: every `Users/*/SourClientData` and `Users/*/AppData/Roaming/.minecraft` under a mounted
//!   drive in `/mnt`, `/media`, `/media/<user>`, `/run/media/<user>`.
//!
//! On Windows nothing is detected (a Windows install IS the source); the file and env var still work.

use crate::http::sha1_file;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

/// One other install: the folder that holds `assets/`, `libraries/`, `versions/` (a game root), and, for a
/// SourClientData, the data dir itself (`cache/forge/...`).
#[derive(Clone, Debug, PartialEq)]
pub struct Root {
    pub game: PathBuf,
    pub data: Option<PathBuf>,
}

static ROOTS: OnceLock<Vec<Root>> = OnceLock::new();

/// The roots, found once per run (a mount appearing mid-run is picked up next start).
pub fn roots() -> &'static [Root] {
    ROOTS.get_or_init(|| {
        let found = discover();
        for r in &found {
            crate::log::line(&format!("[seed] game files source: {}", r.game.display()));
        }
        found
    })
}

fn discover() -> Vec<Root> {
    // Unit tests run beside real installs (WSL sees C:\ at /mnt/c): they must never pick one up.
    if cfg!(test) {
        return vec![];
    }
    if let Ok(env) = std::env::var("SOUR_SEED_DIRS") {
        if env.trim().eq_ignore_ascii_case("off") {
            return vec![];
        }
        let list: Vec<Root> = env.split(':').filter(|s| !s.trim().is_empty()).flat_map(|s| expand(Path::new(s.trim()))).collect();
        if !list.is_empty() {
            return list;
        }
    }
    let file = crate::install::home().join("SourClientData").join("settings").join("windows-game-files.txt");
    if let Ok(text) = fs::read_to_string(&file) {
        let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        if lines.iter().any(|l| l.eq_ignore_ascii_case("off")) {
            return vec![];
        }
        let list: Vec<Root> = lines.iter().flat_map(|l| expand(Path::new(l))).collect();
        if !list.is_empty() {
            return list;
        }
    }
    if cfg!(windows) {
        return vec![];
    }
    let user = std::env::var("USER").unwrap_or_default();
    let mut bases = vec![PathBuf::from("/mnt"), PathBuf::from("/media")];
    if !user.is_empty() {
        bases.push(Path::new("/media").join(&user));
        bases.push(Path::new("/run/media").join(&user));
    }
    let mut mounts: Vec<PathBuf> = bases.iter().flat_map(|b| children(b)).collect();
    let parts = ntfs_partitions();
    mounts.extend(parts.iter().filter_map(|p| p.mount.clone()));
    let mut out = roots_on(&mounts);
    if out.is_empty() {
        // Nothing mounted holds a Windows install: mount the NTFS partitions that are not mounted yet,
        // read-only, through udisks (what clicking the drive in a file manager does; the desktop may ask
        // for the password once). Never unmounted again by us: the player's file manager owns it now.
        let fresh: Vec<PathBuf> = parts.iter().filter(|p| p.mount.is_none()).filter_map(|p| udisks_mount(&p.dev)).collect();
        out = roots_on(&fresh);
    }
    out
}

fn roots_on(mounts: &[PathBuf]) -> Vec<Root> {
    let own = crate::install::home();
    let mut out = vec![];
    for mount in mounts {
        for root in users_of(mount) {
            if !own.starts_with(&root.game) && !out.contains(&root) {
                out.push(root);
            }
        }
    }
    out
}

struct Part {
    dev: String,
    mount: Option<PathBuf>,
}

/// NTFS partitions from `lsblk` (raw output: spaces in a mount point come back as ` `).
fn ntfs_partitions() -> Vec<Part> {
    let Ok(out) = std::process::Command::new("lsblk").args(["-rno", "PATH,FSTYPE,MOUNTPOINT"]).output() else {
        return vec![];
    };
    parse_lsblk(&String::from_utf8_lossy(&out.stdout))
}

fn parse_lsblk(text: &str) -> Vec<Part> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.splitn(3, ' ');
            let dev = f.next()?.to_string();
            let fs = f.next().unwrap_or("");
            if !matches!(fs, "ntfs" | "ntfs3") {
                return None;
            }
            let mount = f.next().map(str::trim).filter(|m| !m.is_empty()).map(|m| PathBuf::from(unescape_lsblk(m)));
            Some(Part { dev, mount })
        })
        .collect()
}

fn unescape_lsblk(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("\\x") {
        out.push_str(&rest[..i]);
        let hex = rest.get(i + 2..i + 4).and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(b) => {
                out.push(b as char);
                rest = &rest[i + 4..];
            }
            None => {
                out.push('\\');
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// `udisksctl mount -b <dev> -o ro` -> "Mounted /dev/sda3 at /media/user/Windows" (the `.` some versions end
/// on is dropped).
fn udisks_mount(dev: &str) -> Option<PathBuf> {
    let out = std::process::Command::new("udisksctl").args(["mount", "-b", dev, "-o", "ro"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let at = text.find(" at ")?;
    let path = text[at + 4..].trim().trim_end_matches('.');
    crate::log::line(&format!("[seed] mounted {dev} read-only at {path}"));
    Some(PathBuf::from(path))
}

/// A folder the player named: a SourClientData, a .minecraft / game root, a Users/<name>, or a drive.
fn expand(p: &Path) -> Vec<Root> {
    if is_game_root(&p.join("minecraft")) {
        return vec![Root { game: p.join("minecraft"), data: Some(p.to_path_buf()) }];
    }
    if is_game_root(p) {
        let data = p.parent().filter(|d| p.file_name().is_some_and(|n| n == "minecraft") && d.join("instances").is_dir());
        return vec![Root { game: p.to_path_buf(), data: data.map(Path::to_path_buf) }];
    }
    let mine = of_user(p);
    if !mine.is_empty() {
        return mine;
    }
    users_of(p)
}

fn is_game_root(p: &Path) -> bool {
    p.join("versions").is_dir() || p.join("assets").join("objects").is_dir() || p.join("libraries").is_dir()
}

/// `<drive>/Users/*`, the folder matched in any case (an NTFS mount may or may not fold case).
fn users_of(drive: &Path) -> Vec<Root> {
    let mut out = vec![];
    let users = children(drive).into_iter().filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("users")));
    for dir in users {
        for user in children(&dir) {
            out.extend(of_user(&user));
        }
    }
    out
}

fn of_user(user: &Path) -> Vec<Root> {
    let mut out = vec![];
    let ours = user.join("SourClientData");
    if is_game_root(&ours.join("minecraft")) {
        out.push(Root { game: ours.join("minecraft"), data: Some(ours) });
    }
    let mojang = user.join("AppData").join("Roaming").join(".minecraft");
    if is_game_root(&mojang) {
        out.push(Root { game: mojang, data: None });
    }
    out
}

fn children(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else { return vec![] };
    let mut v: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}

/// Where `target` would sit inside a root, from the part of its path the two installs share:
/// `.../minecraft/{assets|libraries|versions}/...` maps onto the game root, `.../cache/forge/...` and
/// `.../optifine-cache/...` onto the data dir.
pub fn candidates(target: &Path, roots: &[Root]) -> Vec<PathBuf> {
    let parts: Vec<String> = target
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let mut out = vec![];
    let game_at = (0..parts.len().saturating_sub(1))
        .rev()
        .find(|&i| parts[i] == "minecraft" && matches!(parts[i + 1].as_str(), "assets" | "libraries" | "versions"));
    if let Some(i) = game_at {
        for r in roots {
            out.push(join_parts(&r.game, &parts[i + 1..]));
        }
    }
    // Data-dir caches whose files are pinned by hash: the Forge installer and OptiFine.
    let cache_at = (0..parts.len().saturating_sub(2))
        .rev()
        .find(|&i| (parts[i + 1] == "cache" && parts[i + 2] == "forge") || parts[i + 1] == "optifine-cache");
    if let Some(i) = cache_at {
        for r in roots {
            if let Some(d) = &r.data {
                out.push(join_parts(d, &parts[i + 1..]));
            }
        }
    }
    out
}

fn join_parts(base: &Path, parts: &[String]) -> PathBuf {
    let mut p = base.to_path_buf();
    for s in parts {
        p.push(s);
    }
    p
}

/// Copy `target` in from another install when one has it with this SHA-1 (`sha1` blank = any non-empty
/// file, as the download it replaces would not have checked either). True = `target` is now in place.
pub fn try_copy(target: &Path, sha1: &str, log: &mut dyn FnMut(String)) -> bool {
    try_copy_from(target, sha1, roots(), log)
}

pub fn try_copy_from(target: &Path, sha1: &str, roots: &[Root], log: &mut dyn FnMut(String)) -> bool {
    if roots.is_empty() {
        return false;
    }
    for src in candidates(target, roots) {
        let Ok(meta) = fs::metadata(&src) else { continue };
        if !meta.is_file() || meta.len() == 0 {
            continue;
        }
        if !sha1.trim().is_empty() && !sha1_file(&src).is_ok_and(|h| h.eq_ignore_ascii_case(sha1.trim())) {
            continue;
        }
        let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(parent) = target.parent() {
            if fs::create_dir_all(parent).is_err() {
                return false;
            }
        }
        let temp = target.with_file_name(format!("{name}.seed"));
        if fs::copy(&src, &temp).is_err() {
            let _ = fs::remove_file(&temp);
            continue;
        }
        // The copy is re-hashed: a flaky NTFS read must not land a corrupt jar.
        if !sha1.trim().is_empty() && !sha1_file(&temp).is_ok_and(|h| h.eq_ignore_ascii_case(sha1.trim())) {
            let _ = fs::remove_file(&temp);
            continue;
        }
        if fs::rename(&temp, target).is_err() {
            let _ = fs::remove_file(&temp);
            return false;
        }
        log(format!("Copied {name} from {}", src.parent().map(|p| p.display().to_string()).unwrap_or_default()));
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sour-seed-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn maps_game_and_cache_paths() {
        let roots = vec![Root { game: PathBuf::from("/w/SCD/minecraft"), data: Some(PathBuf::from("/w/SCD")) }];
        let c = candidates(Path::new("/home/a/SourClientData/minecraft/assets/objects/ab/abcd"), &roots);
        assert_eq!(c, vec![PathBuf::from("/w/SCD/minecraft/assets/objects/ab/abcd")]);
        let c = candidates(Path::new("/home/a/SourClientData/cache/forge/x.jar"), &roots);
        assert_eq!(c, vec![PathBuf::from("/w/SCD/cache/forge/x.jar")]);
        let c = candidates(Path::new("/home/a/SourClientData/optifine-cache/1.8.9/OptiFine.jar"), &roots);
        assert_eq!(c, vec![PathBuf::from("/w/SCD/optifine-cache/1.8.9/OptiFine.jar")]);
        assert!(candidates(Path::new("/home/a/SourClientData/instances/g/mods/x.jar"), &roots).is_empty());
    }

    #[test]
    fn copies_only_a_matching_hash_and_never_writes_the_source() {
        let d = tmp("copy");
        let win = d.join("win").join("SourClientData");
        let lib = win.join("minecraft").join("libraries").join("a").join("b.jar");
        fs::create_dir_all(lib.parent().unwrap()).unwrap();
        fs::write(&lib, b"hello").unwrap();
        let roots = expand(&win);
        assert_eq!(roots.len(), 1);
        let target = d.join("linux").join("minecraft").join("libraries").join("a").join("b.jar");
        let mut lines = vec![];
        assert!(!try_copy_from(&target, "0000000000000000000000000000000000000000", &roots, &mut |l| lines.push(l)));
        assert!(!target.exists());
        let good = "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d"; // sha1("hello")
        assert!(try_copy_from(&target, good, &roots, &mut |l| lines.push(l)));
        assert_eq!(fs::read(&target).unwrap(), b"hello");
        assert_eq!(fs::read(&lib).unwrap(), b"hello");
        assert_eq!(lines.len(), 1);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn reads_lsblk() {
        let p = parse_lsblk("/dev/sda1 vfat /boot/efi\n/dev/sda3 ntfs \n/dev/sdb1 ntfs3 /media/al/My\\x20Disk\n/dev/sda2 ext4 /\n");
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].dev, "/dev/sda3");
        assert!(p[0].mount.is_none());
        assert_eq!(p[1].mount.as_deref(), Some(Path::new("/media/al/My Disk")));
    }

    #[test]
    fn finds_users_on_a_drive() {
        let d = tmp("drive");
        fs::create_dir_all(d.join("Users").join("Al").join("SourClientData").join("minecraft").join("versions")).unwrap();
        fs::create_dir_all(d.join("Users").join("Al").join("AppData").join("Roaming").join(".minecraft").join("assets").join("objects")).unwrap();
        let r = users_of(&d);
        assert_eq!(r.len(), 2);
        assert!(r[0].data.is_some() && r[1].data.is_none());
        assert_eq!(expand(&d), r);
        let _ = fs::remove_dir_all(&d);
    }
}
