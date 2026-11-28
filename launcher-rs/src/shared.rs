//! The first thing a launch does to an instance: link its `shaderpacks`, `resourcepacks` and `saves` to the
//! shared `.minecraft` ones - the `game.prepare` step `"links"`.
//!
//! ⚠ **This moves the player's worlds.** Whatever sits in the instance's folder is moved INTO `.minecraft`
//! before the junction is made, and a world whose name is taken there is renamed `New World (from g)`, never
//! skipped and never overwritten. Every rule below is about not losing data:
//! - a link that does not resolve is UNLINKED (the reparse point only, re-checked right before), a plain file
//!   in the way is renamed aside, a real folder is never deleted - only `remove_dir`'d once it is empty;
//! - a throwaway probe link proves this machine can junction here BEFORE anything is moved;
//! - an instance folder that vanished mid-prep (a profile rename) is left alone;
//! - `.sour-local-saves` opts one instance's saves out entirely;
//! - ⚠ **the migration never runs on a folder that already IS the shared one**. An import can start more than
//!   one prep of the same new instance at once. One made the junction between the other's "is it a link?" check
//!   and its "is it a folder?" check - and that second check FOLLOWED links, so the loser "migrated"
//!   `.minecraft\resourcepacks` into itself: every pack is byte-identical to itself, so every `.zip` was deleted as
//!   "the same pack twice", and every pack folder / world was renamed `X (from <profile>)` in place. Now every
//!   check is no-follow, a folder that resolves to the shared one is refused before and during the loop, a
//!   "duplicate" that is the same physical file is never deleted, and preps in this process are serialised.
//!
//! The shared root travels in the ask (`sharedRoot`), so a test points it at a temp folder. The answer is the
//! `launch.log` lines; the caller writes them. If even the fallback cannot create a plain folder, this logs it
//! and carries on (the game then makes the folder itself).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const LOCAL_SAVES_MARKER: &str = ".sour-local-saves";

/// The three, in order: packs skip a byte-identical duplicate, worlds are renamed on a collision.
pub fn ensure_all(base: &Path, shared_root: &Path, now_ms: i64) -> Vec<String> {
    // Two preps of one instance at once is how the packs were lost; in this process they now take turns. The
    // checks in `link_or_migrate` are what make it safe against another PROCESS doing the same.
    static LINKS: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = LINKS.lock().unwrap_or_else(|e| e.into_inner());
    ensure_all_unlocked(base, shared_root, now_ms)
}

fn ensure_all_unlocked(base: &Path, shared_root: &Path, now_ms: i64) -> Vec<String> {
    let mut log = Vec::new();
    ensure_folder(base, "shaderpacks", false, shared_root, now_ms, &mut log);
    ensure_folder(base, "resourcepacks", false, shared_root, now_ms, &mut log);
    ensure_folder(base, "saves", true, shared_root, now_ms, &mut log);
    log
}

/// Something is at `p` (a link counts, whatever it points at).
fn exists_nofollow(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

/// A directory, following links.
fn is_dir(p: &Path) -> bool {
    fs::metadata(p).map(|m| m.is_dir()).unwrap_or(false)
}

/// A real directory, not a reparse point.
fn is_real_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).map(|m| m.is_dir() && !is_reparse(&m)).unwrap_or(false)
}

#[cfg(windows)]
fn is_reparse(m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT
}

#[cfg(not(windows))]
fn is_reparse(m: &fs::Metadata) -> bool {
    m.file_type().is_symlink()
}

/// A symlink, or any reparse point (a junction).
fn is_link(p: &Path) -> bool {
    fs::symlink_metadata(p).map(|m| m.file_type().is_symlink() || is_reparse(&m)).unwrap_or(false)
}

/// Do `a` and `b` resolve (through any links, at any depth) to the same file or folder? False when either cannot
/// be resolved. This is what tells an instance folder apart from the shared folder it would be migrated into.
fn same_location(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        #[cfg(windows)]
        (Ok(x), Ok(y)) => x.to_string_lossy().to_lowercase() == y.to_string_lossy().to_lowercase(),
        #[cfg(not(windows))]
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

fn refuse_self(link: &Path, shared: &Path) -> io::Error {
    io::Error::other(format!(
        "{} resolves to {} itself (another prep linked it, or the instance is reached through a link) - nothing was moved or deleted",
        link.display(),
        shared.display()
    ))
}

/// Resolves to a directory whose listing opens.
fn readable_dir(p: &Path) -> bool {
    is_dir(p) && fs::read_dir(p).is_ok()
}

fn instance_gone(base: &Path) -> bool {
    !is_real_dir(base)
}

/// Remove the LINK only, re-checked immediately before; a real directory is refused.
fn unlink_only(link: &Path) -> io::Result<()> {
    if !is_link(link) {
        return Err(io::Error::other(format!("refusing to delete {}: it is not a link", link.display())));
    }
    // A junction (or directory symlink) is removed with RemoveDirectory, which never touches its target.
    fs::remove_dir(link).or_else(|_| fs::remove_file(link))
}

fn is_local_by_marker(base: &Path, name: &str) -> bool {
    name == "saves" && fs::metadata(base.join(LOCAL_SAVES_MARKER)).map(|m| m.is_file()).unwrap_or(false)
}

fn ensure_folder(base: &Path, name: &str, rename_on_collision: bool, shared_root: &Path, now_ms: i64, log: &mut Vec<String>) {
    let link = base.join(name);
    if instance_gone(base) {
        return;
    }
    heal(base, name, &link, now_ms, log);
    if is_local_by_marker(base, name) {
        if !exists_nofollow(&link) {
            let _ = fs::create_dir_all(&link);
        }
        return;
    }
    if let Err(e) = link_or_migrate(base, name, rename_on_collision, shared_root, &link) {
        if instance_gone(base) {
            log.push(format!("[shared-folder] {name}: {} was moved away mid-prep (profile renamed) - left to the renamed folder's own scan", base.display()));
            return;
        }
        log.push(format!("[shared-folder] {name} could not be linked to .minecraft for {} - staying instance-local: {}", base.display(), java_text(&e)));
        heal(base, name, &link, now_ms, log);
        if !exists_nofollow(&link) {
            if let Err(e) = fs::create_dir_all(&link) {
                log.push(format!("[shared-folder] {name}: could not create {} either: {e}", link.display()));
            }
        }
    }
    if !readable_dir(&link) {
        log.push(format!(
            "[shared-folder] WARNING {} is still not a readable folder after repair - the game will not be able to use it (for saves: singleplayer says 'Unable to read or access folder where game worlds are saved')",
            link.display()
        ));
    }
}

/// An error's text for launch.log: the errors this file raises itself read `java.io.IOException: <message>`,
/// the wording existing logs already use; an OS error keeps Rust's wording.
fn java_text(e: &io::Error) -> String {
    if e.raw_os_error().is_none() && e.kind() == io::ErrorKind::Other {
        format!("java.io.IOException: {e}")
    } else {
        e.to_string()
    }
}

fn link_or_migrate(base: &Path, name: &str, rename_on_collision: bool, shared_root: &Path, link: &Path) -> io::Result<()> {
    let shared = shared_root.join(name);
    fs::create_dir_all(&shared)?;
    if is_link(link) {
        return Ok(()); // heal() proved it resolves
    }
    // Every test from here is NO-FOLLOW (`is_real_dir`, not `is_dir`): a link that appeared since the line above
    // must never read as a folder whose contents are ours to move.
    if exists_nofollow(link) && same_location(link, &shared) {
        return Err(refuse_self(link, &shared));
    }
    if !exists_nofollow(link) || is_real_dir(link) {
        probe(base, name, &shared)?;
    }
    if is_real_dir(link) {
        for entry in fs::read_dir(link)? {
            let entry = entry?.path();
            // Re-asked for EVERY entry: another prep may empty and junction this folder while we walk it, and from
            // then on `link\X` is `.minecraft\...\X`.
            if !is_real_dir(link) || same_location(link, &shared) {
                return Err(refuse_self(link, &shared));
            }
            let file_name = entry.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let mut target = shared.join(&file_name);
            if target.exists() {
                if same_location(&entry, &target) {
                    return Err(refuse_self(&entry, &target)); // one file under two names: never "a duplicate"
                }
                if !rename_on_collision && same_file(&entry, &target) {
                    fs::remove_file(&entry)?;
                    continue;
                }
                let is_file = fs::metadata(&entry).map(|m| m.is_file()).unwrap_or(false);
                target = uncontested_name(&shared, &file_name, &instance_label(base), is_file);
            }
            move_entry(&entry, &target)?;
        }
        fs::remove_dir(link)?; // only an emptied folder goes - otherwise stay instance-local
    }
    if !exists_nofollow(link) {
        make_link(link, &shared)?;
        if !readable_dir(link) {
            unlink_only(link)?;
            return Err(io::Error::other(format!("the new link to {} does not resolve to a readable folder - removed it again", shared.display())));
        }
    }
    Ok(())
}

/// A rename, or for a FILE on another drive a copy then delete (a directory on another drive fails, and the
/// instance stays local).
fn move_entry(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(17) && fs::symlink_metadata(from).map(|m| m.is_file()).unwrap_or(false) => {
            fs::copy(from, to)?;
            fs::remove_file(from)
        }
        Err(e) => Err(e),
    }
}

/// Whatever sits at `link` becomes something the game can read, without removing data.
fn heal(base: &Path, name: &str, link: &Path, now_ms: i64, log: &mut Vec<String>) {
    if is_link(link) {
        if readable_dir(link) {
            return;
        }
        let why = if is_dir(link) { "its target exists but cannot be listed" } else { "its target is missing or unreachable" };
        match unlink_only(link) {
            Ok(()) => log.push(format!(
                "[shared-folder] {name} at {} was a link that does not resolve ({why}) - removed the LINK only; nothing behind it was touched. It will be relinked or recreated as a real folder.",
                link.display()
            )),
            Err(e) => log.push(format!("[shared-folder] could not heal {}: {e}", link.display())),
        }
        return;
    }
    if exists_nofollow(link) && !is_real_dir(link) {
        let aside = link.with_file_name(format!("{name} (not a folder, moved aside {now_ms})"));
        match fs::rename(link, &aside) {
            Ok(()) => log.push(format!(
                "[shared-folder] {name} at {} was a FILE, not a folder - renamed it to {} (kept, not deleted)",
                link.display(),
                aside.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            )),
            Err(e) => log.push(format!("[shared-folder] could not heal {}: {e}", link.display())),
        }
        return;
    }
    if is_real_dir(link) && !readable_dir(link) {
        log.push(format!("[shared-folder] WARNING {} is a real folder that cannot be listed (permissions?) - left untouched", link.display()));
    }
    let _ = base;
}

/// A throwaway link beside `name`, checked and removed, before anything is moved.
fn probe(base: &Path, name: &str, shared: &Path) -> io::Result<()> {
    let probe = base.join(format!(".{name}.sour-link-probe"));
    if is_link(&probe) {
        unlink_only(&probe)?;
    } else if exists_nofollow(&probe) {
        return Err(io::Error::other(format!("probe path {} is occupied by a real entry", probe.display())));
    }
    let result = make_link(&probe, shared).and_then(|()| {
        if readable_dir(&probe) {
            Ok(())
        } else {
            Err(io::Error::other(format!("a link to {} does not resolve to a readable folder here", shared.display())))
        }
    });
    if is_link(&probe) {
        unlink_only(&probe)?;
    }
    result
}

/// Byte-identical regular files.
fn same_file(a: &Path, b: &Path) -> bool {
    let (Ok(ma), Ok(mb)) = (fs::metadata(a), fs::metadata(b)) else { return false };
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return false;
    }
    match (fs::read(a), fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// A free name: "New World (from g)", then " 2" .. " 200", then a timestamp. A pack file keeps its
/// extension last ("Pack (from g).zip").
fn uncontested_name(shared: &Path, original: &str, label: &str, is_file: bool) -> PathBuf {
    let suffix = if label.is_empty() { String::new() } else { format!(" (from {label})") };
    // A dot after the first character starts the extension.
    let dot = if is_file { original.rfind('.').filter(|&i| i > 0) } else { None };
    let (stem, ext) = match dot {
        Some(i) => (&original[..i], &original[i..]),
        None => (original, ""),
    };
    let candidate = shared.join(format!("{stem}{suffix}{ext}"));
    if !candidate.exists() {
        return candidate;
    }
    for i in 2..=200 {
        let candidate = shared.join(format!("{stem}{suffix} {i}{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    shared.join(format!("{stem}{suffix} {now}{ext}"))
}

fn instance_label(base: &Path) -> String {
    base.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A junction (no admin rights or developer mode needed). Made IN-PROCESS first (`junction_native`), then with
/// `cmd /c mklink /J` if that fails. No child process is needed (an antivirus that holds a freshly installed exe's
/// children, or a stripped PATH, cannot stop it), and if BOTH ways fail the log line carries both reasons.
#[cfg(windows)]
fn make_link(link: &Path, target: &Path) -> io::Result<()> {
    let abs = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let (link_abs, target_abs) = (abs(link), abs(target));
    let native = match junction_native(&link_abs, &target_abs) {
        Ok(()) if is_dir(link) => return Ok(()),
        Ok(()) => {
            let _ = unlink_only(link);
            "made, but it does not resolve".to_string()
        }
        Err(e) => e.to_string(),
    };
    mklink(&link_abs, &target_abs).map_err(|e| io::Error::other(format!("{e}; in-process junction: {native}")))
}

#[cfg(windows)]
fn mklink(link: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdin(std::process::Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()?;
    if !out.status.success() || !is_dir(link) {
        let said = format!("{} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
        return Err(io::Error::other(format!("mklink /J failed for {} (exit {:?}: {})", link.display(), out.status.code(), said)));
    }
    Ok(())
}

/// A directory junction made with FSCTL_SET_REPARSE_POINT on a new empty folder - what `mklink /J` does inside
/// cmd. `link` must not exist; on any failure the folder it made is removed again (only that empty folder).
#[cfg(windows)]
fn junction_native(link: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_MODE, OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    const FSCTL_SET_REPARSE_POINT: u32 = 0x0009_00A4;
    const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;

    // The NT path ("\??\C:\x") is what the reparse point stores; the print name is the plain one. A \\?\ prefix
    // from `absolute` is folded into the same form.
    let plain = target.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let wide = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let subst = wide(&format!(r"\??\{plain}"));
    let print = wide(&plain);
    let (sb, pb) = (subst.len() * 2, print.len() * 2);
    // PathBuffer = substitute name + NUL + print name + NUL; the header after ReparseDataLength is 8 bytes.
    let path_bytes = sb + 2 + pb + 2;
    let data_len = 8 + path_bytes;
    if data_len > u16::MAX as usize {
        return Err(io::Error::other("junction target path is too long"));
    }
    let mut buf: Vec<u8> = Vec::with_capacity(8 + data_len);
    buf.extend_from_slice(&IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
    buf.extend_from_slice(&(data_len as u16).to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes()); // Reserved
    buf.extend_from_slice(&0u16.to_le_bytes()); // SubstituteNameOffset
    buf.extend_from_slice(&(sb as u16).to_le_bytes());
    buf.extend_from_slice(&((sb + 2) as u16).to_le_bytes()); // PrintNameOffset
    buf.extend_from_slice(&(pb as u16).to_le_bytes());
    for u in subst.iter().chain([0u16].iter()).chain(print.iter()).chain([0u16].iter()) {
        buf.extend_from_slice(&u.to_le_bytes());
    }

    fs::create_dir(link)?;
    let made = (|| -> io::Result<()> {
        let name: Vec<u16> = link.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let handle = unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                GENERIC_WRITE.0,
                FILE_SHARE_MODE(0),
                None,
                OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
                None,
            )
        }
        .map_err(|e| io::Error::other(format!("open {}: {e}", link.display())))?;
        let mut returned = 0u32;
        let set = unsafe {
            DeviceIoControl(handle, FSCTL_SET_REPARSE_POINT, Some(buf.as_ptr() as *const _), buf.len() as u32, None, 0, Some(&mut returned), None)
        };
        unsafe {
            let _ = CloseHandle(handle);
        }
        set.map_err(|e| io::Error::other(format!("set junction {}: {e}", link.display())))
    })();
    if made.is_err() {
        let _ = fs::remove_dir(link); // the empty folder made above, never anything with contents
    }
    made
}

#[cfg(not(windows))]
fn make_link(link: &Path, target: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sour-shared-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A Windows account name with spaces puts spaces in every path. A junction there must work.
    #[test]
    fn links_work_under_a_folder_with_spaces() {
        let base = tmp("with spaces").join("First Last").join("inst x");
        let shared = base.parent().unwrap().join(".minecraft dir").join("resourcepacks");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(&shared).unwrap();
        fs::write(shared.join("Pack A.zip"), b"p").unwrap();
        make_link(&base.join("resourcepacks"), &shared).unwrap();
        assert!(is_link(&base.join("resourcepacks")) && base.join("resourcepacks").join("Pack A.zip").is_file());
        unlink_only(&base.join("resourcepacks")).unwrap();
        probe(&base, "resourcepacks", &shared).unwrap();
        assert!(shared.join("Pack A.zip").is_file(), "unlinking never touches the target");
    }

    /// The in-process junction alone: a real reparse point that lists the target, removed as a link only.
    #[cfg(windows)]
    #[test]
    fn the_in_process_junction_is_a_real_junction() {
        let base = tmp("native j");
        let target = base.join("the target");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("x.zip"), b"x").unwrap();
        let link = std::path::absolute(base.join("my link")).unwrap();
        junction_native(&link, &std::path::absolute(&target).unwrap()).unwrap();
        assert!(is_link(&link) && readable_dir(&link) && link.join("x.zip").is_file());
        assert!(same_location(&link, &target));
        unlink_only(&link).unwrap();
        assert!(target.join("x.zip").is_file());
        // An existing entry is never turned into a link.
        fs::create_dir_all(&link).unwrap();
        assert!(junction_native(&link, &target).is_err());
        assert!(link.is_dir() && !is_link(&link), "the existing folder is left as it was");
    }

    #[test]
    fn worlds_move_and_collisions_are_renamed() {
        let root = tmp("move");
        let mc = root.join("mc");
        let base = root.join("data").join("instances").join("g");
        fs::create_dir_all(base.join("saves").join("New World")).unwrap();
        fs::write(base.join("saves").join("New World").join("level.dat"), b"mine").unwrap();
        fs::create_dir_all(mc.join("saves").join("New World")).unwrap();
        fs::create_dir_all(base.join("resourcepacks")).unwrap();
        fs::write(base.join("resourcepacks").join("Same.zip"), b"zz").unwrap();
        fs::write(base.join("resourcepacks").join("Diff.zip"), b"mine").unwrap();
        fs::create_dir_all(mc.join("resourcepacks")).unwrap();
        fs::write(mc.join("resourcepacks").join("Same.zip"), b"zz").unwrap();
        fs::write(mc.join("resourcepacks").join("Diff.zip"), b"theirs").unwrap();
        let log = ensure_all(&base, &mc, 1);
        assert!(log.is_empty(), "{log:?}");
        for n in ["shaderpacks", "resourcepacks", "saves"] {
            assert!(is_link(&base.join(n)), "{n}");
        }
        assert_eq!(fs::read(mc.join("saves").join("New World (from g)").join("level.dat")).unwrap(), b"mine");
        assert_eq!(fs::read(mc.join("resourcepacks").join("Diff (from g).zip")).unwrap(), b"mine");
        assert!(!mc.join("resourcepacks").join("Same (from g).zip").exists());
        // Idempotent: a second pass changes nothing.
        assert!(ensure_all(&base, &mc, 2).is_empty());
        for n in ["shaderpacks", "resourcepacks", "saves"] {
            unlink_only(&base.join(n)).unwrap();
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_dangling_link_is_unlinked_and_a_file_is_moved_aside() {
        let root = tmp("heal");
        let mc = root.join("mc");
        let base = root.join("g");
        fs::create_dir_all(&base).unwrap();
        let gone = root.join("gone");
        fs::create_dir_all(&gone).unwrap();
        make_link(&base.join("shaderpacks"), &gone).unwrap();
        fs::remove_dir(&gone).unwrap();
        fs::write(base.join("resourcepacks"), b"x").unwrap();
        fs::write(base.join(LOCAL_SAVES_MARKER), b"").unwrap();
        let log = ensure_all(&base, &mc, 42);
        assert!(log[0].contains("was a link that does not resolve (its target is missing or unreachable)"), "{log:?}");
        assert!(log[1].ends_with("renamed it to resourcepacks (not a folder, moved aside 42) (kept, not deleted)"), "{log:?}");
        assert!(is_link(&base.join("shaderpacks")) && is_link(&base.join("resourcepacks")));
        assert!(is_real_dir(&base.join("saves")), "the marker keeps saves local");
        assert!(!mc.join("saves").exists());
        unlink_only(&base.join("shaderpacks")).unwrap();
        unlink_only(&base.join("resourcepacks")).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    /// The shared root IS the instance (the folder is already `.minecraft\resourcepacks` under another name):
    /// the old code deleted every pack as "the same pack twice" and renamed every world in place.
    #[test]
    fn a_folder_that_is_already_the_shared_one_is_never_migrated() {
        let root = tmp("self");
        let base = root.join("g");
        fs::create_dir_all(base.join("resourcepacks").join("Folder Pack")).unwrap();
        fs::write(base.join("resourcepacks").join("Pack.zip"), b"pack").unwrap();
        fs::write(base.join("resourcepacks").join("Folder Pack").join("pack.mcmeta"), b"{}").unwrap();
        fs::create_dir_all(base.join("saves").join("New World")).unwrap();
        let _ = ensure_all(&base, &base, 7);
        assert_eq!(fs::read(base.join("resourcepacks").join("Pack.zip")).unwrap(), b"pack");
        assert!(base.join("resourcepacks").join("Folder Pack").join("pack.mcmeta").is_file());
        assert!(base.join("saves").join("New World").is_dir(), "a world must not be renamed into itself");
        assert_eq!(fs::read_dir(base.join("resourcepacks")).unwrap().count(), 2, "nothing renamed or added");
        fs::remove_dir_all(&root).unwrap();
    }

    /// The instance is reached THROUGH a junction into `.minecraft` (the shape a link made between two checks
    /// produces): `instance\resourcepacks` is a real folder by its own attributes and is `.minecraft\resourcepacks`.
    #[test]
    fn a_folder_reached_through_a_junction_is_never_migrated() {
        let root = tmp("thru");
        let mc = root.join("mc");
        fs::create_dir_all(mc.join("resourcepacks").join("Folder Pack")).unwrap();
        fs::write(mc.join("resourcepacks").join("Pack.zip"), b"pack").unwrap();
        let base = root.join("g");
        make_link(&base, &mc).unwrap();
        let link = base.join("resourcepacks");
        assert!(is_real_dir(&link), "precondition: no-follow sees a plain folder here");
        assert!(link_or_migrate(&base, "resourcepacks", false, &mc, &link).is_err());
        assert_eq!(fs::read(mc.join("resourcepacks").join("Pack.zip")).unwrap(), b"pack");
        assert!(mc.join("resourcepacks").join("Folder Pack").is_dir());
        assert_eq!(fs::read_dir(mc.join("resourcepacks")).unwrap().count(), 2);
        unlink_only(&base).unwrap();
        assert!(mc.join("resourcepacks").join("Pack.zip").is_file(), "unlinking leaves the target");
        fs::remove_dir_all(&root).unwrap();
    }

    /// An import's two preps of one brand-new instance, at once (how the packs were lost). Run unlocked, so the checks have to
    /// hold on their own, then locked; the shared packs must come out byte-for-byte as they went in.
    #[test]
    fn concurrent_preps_of_one_instance_never_touch_the_shared_packs() {
        for locked in [false, true] {
            let root = tmp(if locked { "race-l" } else { "race-u" });
            let mc = root.join("mc");
            fs::create_dir_all(mc.join("resourcepacks").join("Folder Pack")).unwrap();
            for i in 0..20 {
                fs::write(mc.join("resourcepacks").join(format!("P{i}.zip")), format!("pack{i}")).unwrap();
            }
            fs::create_dir_all(mc.join("saves").join("World")).unwrap();
            let base = root.join("data").join("instances").join("Imported_Lunar_Profile_1");
            fs::create_dir_all(&base).unwrap();
            let threads: Vec<_> = (0..4)
                .map(|_| {
                    let (b, m) = (base.clone(), mc.clone());
                    std::thread::spawn(move || if locked { ensure_all(&b, &m, 1) } else { ensure_all_unlocked(&b, &m, 1) })
                })
                .collect();
            for t in threads {
                t.join().unwrap();
            }
            for i in 0..20 {
                assert_eq!(fs::read(mc.join("resourcepacks").join(format!("P{i}.zip"))).unwrap(), format!("pack{i}").as_bytes());
            }
            assert_eq!(fs::read_dir(mc.join("resourcepacks")).unwrap().count(), 21, "locked={locked}: nothing renamed");
            assert_eq!(fs::read_dir(mc.join("saves")).unwrap().count(), 1, "locked={locked}: no world renamed");
            for n in ["shaderpacks", "resourcepacks", "saves"] {
                if is_link(&base.join(n)) {
                    unlink_only(&base.join(n)).unwrap();
                }
            }
            fs::remove_dir_all(&root).unwrap();
        }
    }

    /// `unlink_only` removes a junction and leaves every file behind it; a real folder is refused outright.
    #[test]
    fn unlinking_never_follows_the_junction() {
        let root = tmp("unlink");
        let real = root.join("real");
        fs::create_dir_all(real.join("sub")).unwrap();
        fs::write(real.join("sub").join("Pack.zip"), b"pack").unwrap();
        let link = root.join("link");
        make_link(&link, &real).unwrap();
        assert!(unlink_only(&real).is_err(), "a real folder is not a link");
        unlink_only(&link).unwrap();
        assert!(!exists_nofollow(&link));
        assert_eq!(fs::read(real.join("sub").join("Pack.zip")).unwrap(), b"pack");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn names_keep_the_extension_last() {
        let root = tmp("names");
        fs::write(root.join("Pack (from g).zip"), b"").unwrap();
        assert_eq!(uncontested_name(&root, "Pack.zip", "g", true), root.join("Pack (from g) 2.zip"));
        assert_eq!(uncontested_name(&root, "New.World", "g", false), root.join("New.World (from g)"));
        assert_eq!(uncontested_name(&root, ".hidden", "", true), root.join(".hidden"));
        fs::remove_dir_all(&root).unwrap();
    }

    /// SOUR_PARITY_LINKS = a json list of `{base, sharedRoot, out}`; each case's lines
    /// go to `out`, one per line. Does nothing without the variable.
    #[test]
    fn parity_links() {
        let Ok(file) = std::env::var("SOUR_PARITY_LINKS") else { return };
        let cases: serde_json::Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        for c in cases.as_array().unwrap() {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
            let lines = ensure_all(Path::new(c["base"].as_str().unwrap()), Path::new(c["sharedRoot"].as_str().unwrap()), now);
            fs::write(c["out"].as_str().unwrap(), lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        }
        println!("PARITY ok");
    }

    #[test]
    fn a_vanished_instance_is_left_alone() {
        let root = tmp("gone");
        let base = root.join("renamed-away");
        assert!(ensure_all(&base, &root.join("mc"), 0).is_empty());
        assert!(!base.exists() && !root.join("mc").exists());
        fs::remove_dir_all(&root).unwrap();
    }
}
