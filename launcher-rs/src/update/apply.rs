//! Hand the verified installer over and stand down (`shell.applyUpdate`).
//!
//! First the Sour Client updater window (`sour-updater.ps1`, WPF): it waits for THIS
//! process to exit, runs the MSI behind one elevation prompt and reopens the launcher. That needs the running
//! exe to be the installed `SourClient.exe` and an MSI (the staged delta's, or the one inside a full `.exe`
//! installer). Else the plain waiter script, then the interactive installer. Last, the installer started
//! directly. Never silent: the person pressed Restart, and Windows' own prompt names what is installed.
//!
//! The waiter is the guard that matters. A running install holds its own files open, and an installer that wins
//! the race against the closing launcher leaves a broken install - a launcher that dies before it starts. So
//! whatever runs waits on this pid first.
//!
//! The process to wait on and the exe to reopen are this shell's own (`std::process::id`, `current_exe`).

use std::fs;
use std::path::{Path, PathBuf};

/// `/updater/sour-updater.ps1`, compiled in from the shared resources folder so there is one copy.
const UPDATER_SCRIPT: &[u8] = include_bytes!("../../../src/main/resources/updater/sour-updater.ps1");
/// `/brand/mark.png`.
const MARK_PNG: &[u8] = include_bytes!("../../../src/main/resources/brand/mark.png");

/// The plain waiter: wait (up to two minutes) for the launcher to exit, then start the installer.
pub const WAITER_SCRIPT: &str = "param(
    [Parameter(Mandatory=$true)][int]$LauncherPid,
    [Parameter(Mandatory=$true)][string]$Installer
)
$deadline = (Get-Date).AddSeconds(120)
while ((Get-Date) -lt $deadline) {
    if (-not (Get-Process -Id $LauncherPid -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 500
}
Start-Sleep -Seconds 2
Start-Process -FilePath $Installer
";

/// What `apply` started, for the log and the test.
#[derive(Debug, PartialEq)]
pub enum Started {
    Updater,
    Waiter,
    Direct,
}

/// Starting a process, so a test can watch what would run.
pub trait Spawn {
    fn spawn(&self, program: &str, args: &[String]) -> Result<(), String>;
}

pub struct Os;

impl Spawn for Os {
    fn spawn(&self, program: &str, args: &[String]) -> Result<(), String> {
        let mut command = std::process::Command::new(program);
        command.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // No console window of its own; the updater's WPF window still shows. A plain child outlives us.
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        command.spawn().map(|_| ()).map_err(|e| format!("{program}: {e}"))
    }
}

/// The ask: `installer` (the verified file), `current` (this build's version).
pub fn handle_ask(ask: &serde_json::Value) -> Result<serde_json::Value, String> {
    let installer = PathBuf::from(ask["installer"].as_str().unwrap_or("").trim());
    let current = ask["current"].as_str().unwrap_or("").trim().to_string();
    if installer.as_os_str().is_empty() {
        return Err("update.apply needs installer".into());
    }
    // The hash it had when the check verified it. Checked again HERE, immediately before anything starts: the
    // download sat in a user-writable folder since, and what runs next gets an admin prompt.
    let expected = ask["sha256"].as_str().unwrap_or("").trim().to_string();
    if expected.is_empty() {
        return Err("update.apply needs the installer's sha256".into());
    }
    match super::sha256_file(&installer) {
        Ok(h) if h.eq_ignore_ascii_case(&expected) => {}
        Ok(h) => {
            slog!("[update] REFUSING {}: sha256 {h} is not the verified {expected} - the file changed after it was checked", installer.display());
            let _ = fs::remove_file(&installer);
            return Ok(serde_json::json!({ "started": false }));
        }
        Err(e) => return Err(format!("{}: {e}", installer.display())),
    }
    #[cfg(target_os = "macos")]
    {
        let _ = current;
        let Some(bundle) = super::macapp::running() else { return Ok(serde_json::json!({ "started": false })) };
        let started = super::macapp::replace(&installer, &bundle, std::process::id(), &Os);
        match &started {
            Ok(()) => slog!("[update] {} replaced; reopening it once this process is gone", bundle.display()),
            Err(e) => slog!("[update] could not replace {}: {e}", bundle.display()),
        }
        return Ok(serde_json::json!({ "started": started.is_ok() }));
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = current;
        let Some(image) = appimage() else { return Ok(serde_json::json!({ "started": false })) };
        let started = replace_appimage(&installer, &image, std::process::id(), &Os);
        if let Err(e) = &started {
            slog!("[update] could not replace {}: {e}", image.display());
        }
        return Ok(serde_json::json!({ "started": started.is_ok() }));
    }
    #[cfg(windows)]
    {
        let app_exe = std::env::current_exe().ok().filter(|p| is_packaged_exe(p));
        let started = apply(&installer, std::process::id(), app_exe.as_deref(), &current, &Os);
        slog!("[update] apply {}: {started:?}", installer.display());
        Ok(serde_json::json!({ "started": started.is_some() }))
    }
}

/// The AppImage this launcher runs from (`$APPIMAGE`, set by the AppImage runtime), when it is a real file.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file())
}

/// Linux: the verified AppImage takes the old one's place, then a waiter reopens it once this process is gone
/// (the single-instance guard would otherwise hand the new launcher straight back to this one).
/// Copy to a hidden sibling first, so the swap is one rename on one file system: a launcher killed half-way
/// leaves the old AppImage whole, never a half-written one.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn replace_appimage(verified: &Path, image: &Path, pid: u32, os: &dyn Spawn) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    if !verified.extension().is_some_and(|e| e.eq_ignore_ascii_case("AppImage")) {
        return Err(format!("{} is not an AppImage", verified.display()));
    }
    let dir = image.parent().ok_or("the AppImage has no folder")?;
    let name = image.file_name().ok_or("the AppImage has no name")?.to_string_lossy().into_owned();
    let staged = dir.join(format!(".{name}.update"));
    let _ = fs::remove_file(&staged);
    fs::copy(verified, &staged).map_err(|e| format!("{}: {e}", staged.display()))?;
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    if let Err(e) = fs::rename(&staged, image) {
        let _ = fs::remove_file(&staged);
        return Err(format!("{}: {e}", image.display()));
    }
    // "$0" is the AppImage and "$1" the pid: no path is ever pasted into the script text.
    let waiter = "for i in $(seq 1 240); do kill -0 \"$1\" 2>/dev/null || break; sleep 0.5; done; sleep 1; exec \"$0\"";
    os.spawn("setsid", &["sh".into(), "-c".into(), waiter.into(), image.to_string_lossy().into_owned(), pid.to_string()])
}

/// Only the installed `SourClient.exe` is something an MSI updates; a dev run is anything else.
pub fn is_packaged_exe(path: &Path) -> bool {
    cfg!(windows) && path.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("SourClient.exe"))
}

/// Start the update for `installer`, waiting on `pid`: None = nothing could be started.
pub fn apply(installer: &Path, pid: u32, app_exe: Option<&Path>, current: &str, os: &dyn Spawn) -> Option<Started> {
    if !installer.is_file() {
        return None;
    }
    let installer = std::path::absolute(installer).unwrap_or_else(|_| installer.to_path_buf());
    let dir = installer.parent().map(Path::to_path_buf).unwrap_or_default();
    if let Some(app) = app_exe {
        match start_updater(&installer, &dir, pid, app, current, os) {
            Ok(true) => return Some(Started::Updater),
            Ok(false) => {}
            Err(e) => slog!("[update] custom updater unavailable, falling back: {e}"),
        }
    }
    let waiter = dir.join("apply-update.ps1");
    let started = fs::create_dir_all(&dir)
        .and_then(|_| fs::write(&waiter, WAITER_SCRIPT))
        .map_err(|e| e.to_string())
        .and_then(|_| os.spawn("powershell", &waiter_command(&waiter, &installer, pid)));
    if started.is_ok() {
        return Some(Started::Waiter);
    }
    // A missing or blocked PowerShell must not mean "no update at all".
    os.spawn(&installer.to_string_lossy(), &[]).ok().map(|_| Started::Direct)
}

/// The custom updater window. Ok(false) = no MSI to run (a portable copy's installer): the interactive one is used.
fn start_updater(installer: &Path, dir: &Path, pid: u32, app_exe: &Path, current: &str, os: &dyn Spawn) -> Result<bool, String> {
    let name = installer.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = name.rfind('.').map(|i| name[..i].to_string()).unwrap_or_else(|| name.clone());
    let msi = if name.to_lowercase().ends_with(".msi") {
        installer.to_path_buf()
    } else {
        match extract(installer, &dir.join(format!("{stem}.msi"))).map_err(|e| e.to_string())? {
            Some(m) => m,
            None => {
                slog!("[update] no MSI inside {name}; using the interactive installer");
                return Ok(false);
            }
        }
    };
    let script = dir.join("sour-updater.ps1");
    let mark = dir.join("sour-mark.png");
    fs::write(&script, UPDATER_SCRIPT).map_err(|e| format!("{}: {e}", script.display()))?;
    fs::write(&mark, MARK_PNG).map_err(|e| format!("{}: {e}", mark.display()))?;
    // The updater window hashes the MSI again just before msiexec, against this.
    let msi_sha = super::sha256_file(&msi).map_err(|e| format!("{}: {e}", msi.display()))?;
    let mut cmd = updater_command(&script, &msi, installer, app_exe, pid, current, &version_of(&stem), Some(&mark));
    cmd.extend(["-MsiSha256".into(), msi_sha]);
    os.spawn("powershell", &cmd)?;
    Ok(true)
}

/// `SourClient-1.0.21` -> `1.0.21`; the file name is ours (`safe_file_name`).
pub fn version_of(stem: &str) -> String {
    stem.strip_prefix("SourClient-").unwrap_or("").to_string()
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// The updater window's command line: every path its own argument, nothing pre-quoted.
#[allow(clippy::too_many_arguments)]
pub fn updater_command(script: &Path, msi: &Path, installer: &Path, app_exe: &Path, pid: u32, from: &str, to: &str, mark: Option<&Path>) -> Vec<String> {
    let mut c: Vec<String> = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-Sta", "-WindowStyle", "Hidden", "-File"].iter().map(|a| a.to_string()).collect();
    c.extend([s(script), "-LauncherPid".into(), pid.to_string(), "-Msi".into(), s(msi), "-Installer".into(), s(installer), "-AppExe".into(), s(app_exe)]);
    if !from.trim().is_empty() {
        c.extend(["-FromVersion".into(), from.to_string()]);
    }
    if !to.trim().is_empty() {
        c.extend(["-ToVersion".into(), to.to_string()]);
    }
    if let Some(m) = mark {
        c.extend(["-Mark".into(), s(m)]);
    }
    c
}

/// The plain waiter's command line.
pub fn waiter_command(script: &Path, installer: &Path, pid: u32) -> Vec<String> {
    ["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"]
        .iter()
        .map(|a| a.to_string())
        .chain([s(script), "-LauncherPid".into(), pid.to_string(), "-Installer".into(), s(installer)])
        .collect()
}

/* ------------------------------------------------------------------ EmbeddedMsi */

const RT_RCDATA: u32 = 10;
const NAME: &str = "MSI";
/// An OLE compound file's first eight bytes - what every MSI starts with.
const OLE_MAGIC: u64 = 0xE11A_B1A1_E011_CFD0;

/// (offset, size) of the RT_RCDATA "MSI" resource the jpackage exe carries, or None for
/// anything that is not that shape. Reads the PE header and the resource directory, never the whole file.
pub fn locate(exe: &Path) -> std::io::Result<Option<(u64, u64)>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = fs::File::open(exe)?;
    let len = f.metadata()?.len();
    let mut read_at = |at: u64, n: usize| -> std::io::Result<Vec<u8>> {
        f.seek(SeekFrom::Start(at))?;
        let mut buf = Vec::with_capacity(n);
        (&mut f).take(n as u64).read_to_end(&mut buf)?;
        Ok(buf)
    };
    let head = read_at(0, len.min(4096) as usize)?;
    let u16_at = |b: &[u8], i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u32);
    let u32_at = |b: &[u8], i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let parse = || -> Option<(Vec<(u64, u64, u64)>, u64, u64)> {
        if head.len() < 64 || u16_at(&head, 0)? != 0x5A4D {
            return None;
        }
        let pe = u32_at(&head, 0x3C)? as i32;
        if pe < 0 || pe as usize + 24 > head.len() || u32_at(&head, pe as usize)? != 0x0000_4550 {
            return None;
        }
        let pe = pe as usize;
        let sections = u16_at(&head, pe + 6)? as usize;
        let opt_size = u16_at(&head, pe + 20)? as usize;
        let opt = pe + 24;
        let magic = u16_at(&head, opt)?;
        let data_dirs = opt + if magic == 0x20B { 112 } else { 96 };
        let res_rva = u32_at(&head, data_dirs + 16)? as u64;
        let res_size = u32_at(&head, data_dirs + 20)? as u64;
        if res_rva == 0 || res_size == 0 {
            return None;
        }
        let mut table = Vec::with_capacity(sections);
        for i in 0..sections {
            let s = opt + opt_size + i * 40;
            if s + 40 > head.len() {
                return None;
            }
            let virtual_size = u32_at(&head, s + 8)? as u64;
            let va = u32_at(&head, s + 12)? as u64;
            let raw_size = u32_at(&head, s + 16)? as u64;
            let raw_ptr = u32_at(&head, s + 20)? as u64;
            table.push((va, virtual_size.max(raw_size), raw_ptr));
        }
        Some((table, res_rva, res_size))
    };
    let Some((table, res_rva, res_size)) = parse() else {
        return Ok(None);
    };
    let to_file = |rva: u64| table.iter().find(|(va, size, _)| rva >= *va && rva < va + size).map(|(va, _, raw)| rva - va + raw);
    let Some(res_offset) = to_file(res_rva) else {
        return Ok(None);
    };
    let res = read_at(res_offset, res_size.min(1 << 20) as usize)?;
    let name_at = |at: usize| -> Option<String> {
        let n = u16_at(&res, at)? as usize;
        let units: Vec<u16> = (0..n).map(|i| u16_at(&res, at + 2 + i * 2).map(|u| u as u16)).collect::<Option<_>>()?;
        Some(String::from_utf16_lossy(&units))
    };
    let child = |dir: usize, id: Option<u32>, name: Option<&str>| -> Option<usize> {
        let count = u16_at(&res, dir + 12)? + u16_at(&res, dir + 14)?;
        for i in 0..count as usize {
            let e = dir + 16 + i * 8;
            let key = u32_at(&res, e)?;
            let target = u32_at(&res, e + 4)?;
            let hit = if key & 0x8000_0000 != 0 {
                name.is_some() && name_at((key & 0x7FFF_FFFF) as usize).as_deref() == name
            } else {
                name.is_none() && Some(key) == id
            };
            if hit {
                return Some((target & 0x7FFF_FFFF) as usize);
            }
        }
        None
    };
    let first_child = |dir: usize| -> Option<usize> {
        if u16_at(&res, dir + 12)? + u16_at(&res, dir + 14)? == 0 {
            return None;
        }
        let target = u32_at(&res, dir + 20)?;
        (target & 0x8000_0000 == 0).then_some(target as usize)
    };
    let found = (|| {
        let type_dir = child(0, Some(RT_RCDATA), None)?;
        let name_dir = child(type_dir, None, Some(NAME))?;
        let data = first_child(name_dir)?;
        Some((u32_at(&res, data)? as u64, u32_at(&res, data + 4)? as u64))
    })();
    let Some((data_rva, data_size)) = found else {
        return Ok(None);
    };
    let Some(data_offset) = to_file(data_rva) else {
        return Ok(None);
    };
    if data_size < 8 || data_offset + data_size > len {
        return Ok(None);
    }
    let sig = read_at(data_offset, 8)?;
    if sig.len() != 8 || u64::from_le_bytes(sig.try_into().unwrap()) != OLE_MAGIC {
        return Ok(None);
    }
    Ok(Some((data_offset, data_size)))
}

/// The MSI out of the installer into `out`, or None when there is none. Always written fresh from the
/// (just re-verified) installer: an MSI already there is never reused on its size alone, because a same-size
/// file swapped in would otherwise go to msiexec unchecked.
pub fn extract(exe: &Path, out: &Path) -> std::io::Result<Option<PathBuf>> {
    use std::io::{Read, Seek, SeekFrom};
    let Some((offset, size)) = locate(exe)? else {
        return Ok(None);
    };
    let mut name = out.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".part");
    let tmp = out.with_file_name(name);
    {
        let mut input = fs::File::open(exe)?;
        input.seek(SeekFrom::Start(offset))?;
        let mut dst = fs::File::create(&tmp)?;
        let copied = std::io::copy(&mut input.take(size), &mut dst)?;
        if copied != size {
            let _ = fs::remove_file(&tmp);
            return Err(std::io::Error::other("short copy while extracting the MSI"));
        }
    }
    fs::rename(&tmp, out)?;
    Ok(Some(out.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Watch {
        calls: RefCell<Vec<(String, Vec<String>)>>,
        refuse: Vec<&'static str>,
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn linux_swaps_the_appimage_in_one_rename_and_waits_to_reopen_it() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("sc-appimage-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("cache")).unwrap();
        let image = dir.join("SourClient-x86_64.AppImage");
        fs::write(&image, b"old").unwrap();
        let verified = dir.join("cache").join("SourClient-1.3.0.AppImage");
        fs::write(&verified, b"new").unwrap();
        let os = Watch::default();
        let exe = dir.join("cache").join("SourClient-1.3.0.exe");
        fs::write(&exe, b"MZ").unwrap();
        assert!(replace_appimage(&exe, &image, 4242, &os).is_err(), "a Windows installer never takes the AppImage's place");
        assert_eq!(fs::read(&image).unwrap(), b"old");
        replace_appimage(&verified, &image, 4242, &os).unwrap();
        assert_eq!(fs::read(&image).unwrap(), b"new");
        assert!(fs::metadata(&image).unwrap().permissions().mode() & 0o111 != 0, "the new AppImage must be runnable");
        assert!(!dir.join(".SourClient-x86_64.AppImage.update").exists(), "no staged copy left behind");
        let calls = os.calls.borrow();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "setsid");
        assert_eq!(&calls[0].1[3..], &[image.to_string_lossy().into_owned(), "4242".to_string()], "paths go as arguments, not script text");
        let _ = fs::remove_dir_all(&dir);
    }

    impl Spawn for Watch {
        fn spawn(&self, program: &str, args: &[String]) -> Result<(), String> {
            self.calls.borrow_mut().push((program.into(), args.to_vec()));
            if self.refuse.iter().any(|r| program.contains(r)) {
                return Err(format!("{program} refused"));
            }
            Ok(())
        }
    }

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sour-apply-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A minimal PE32+ whose resource section holds RT_RCDATA / "MSI" / lang 0 -> `payload`.
    fn pe_with_msi(payload: &[u8]) -> Vec<u8> {
        let mut f = vec![0u8; 0x400];
        f[0..2].copy_from_slice(b"MZ");
        f[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        f[0x80..0x84].copy_from_slice(b"PE\0\0");
        f[0x86..0x88].copy_from_slice(&1u16.to_le_bytes()); // one section
        f[0x94..0x96].copy_from_slice(&240u16.to_le_bytes()); // optional header size (PE32+)
        let opt = 0x98;
        f[opt..opt + 2].copy_from_slice(&0x20Bu16.to_le_bytes());
        let res_rva: u32 = 0x1000;
        let dirs = opt + 112;
        // Resource section: dirs at 0, name string at 0x60, data entry at 0x70, payload at 0x80.
        let mut res = vec![0u8; 0x80];
        let entry = |res: &mut Vec<u8>, dir: usize, key: u32, target: u32| {
            res[dir + 14..dir + 16].copy_from_slice(&1u16.to_le_bytes()); // one id entry...
            res[dir + 16..dir + 20].copy_from_slice(&key.to_le_bytes());
            res[dir + 20..dir + 24].copy_from_slice(&target.to_le_bytes());
        };
        entry(&mut res, 0, RT_RCDATA, 0x8000_0018); // type dir -> name dir at 0x18
        // name dir: a NAMED entry ("MSI" at 0x60) -> lang dir at 0x30
        res[0x18 + 12..0x18 + 14].copy_from_slice(&1u16.to_le_bytes());
        res[0x18 + 16..0x18 + 20].copy_from_slice(&(0x8000_0060u32).to_le_bytes());
        res[0x18 + 20..0x18 + 24].copy_from_slice(&(0x8000_0030u32).to_le_bytes());
        entry(&mut res, 0x30, 0, 0x70); // lang dir -> data entry at 0x70
        res[0x60..0x62].copy_from_slice(&3u16.to_le_bytes());
        for (i, u) in "MSI".encode_utf16().enumerate() {
            res[0x62 + i * 2..0x64 + i * 2].copy_from_slice(&u.to_le_bytes());
        }
        res[0x70..0x74].copy_from_slice(&(res_rva + 0x80).to_le_bytes());
        res[0x74..0x78].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        res.extend_from_slice(payload);
        f[dirs + 16..dirs + 20].copy_from_slice(&res_rva.to_le_bytes());
        f[dirs + 20..dirs + 24].copy_from_slice(&(res.len() as u32).to_le_bytes());
        let sec = opt + 240;
        f[sec..sec + 5].copy_from_slice(b".rsrc");
        f[sec + 8..sec + 12].copy_from_slice(&(res.len() as u32).to_le_bytes());
        f[sec + 12..sec + 16].copy_from_slice(&res_rva.to_le_bytes());
        f[sec + 16..sec + 20].copy_from_slice(&(res.len() as u32).to_le_bytes());
        f[sec + 20..sec + 24].copy_from_slice(&0x400u32.to_le_bytes());
        f.extend_from_slice(&res);
        f
    }

    fn msi_bytes() -> Vec<u8> {
        let mut m = OLE_MAGIC.to_le_bytes().to_vec();
        m.extend_from_slice(b"the installer database");
        m
    }

    #[test]
    fn the_msi_comes_out_of_an_installer_exe() {
        let dir = temp("extract");
        let exe = dir.join("SourClient-1.2.0.exe");
        fs::write(&exe, pe_with_msi(&msi_bytes())).unwrap();
        let out = dir.join("SourClient-1.2.0.msi");
        assert_eq!(extract(&exe, &out).unwrap(), Some(out.clone()));
        assert_eq!(fs::read(&out).unwrap(), msi_bytes());
        // Not an MSI inside (no OLE magic), not a PE, too short: None, nothing written.
        fs::write(&exe, pe_with_msi(b"plain resource bytes")).unwrap();
        assert_eq!(locate(&exe).unwrap(), None);
        fs::write(&exe, b"MZ but nothing else").unwrap();
        assert_eq!(locate(&exe).unwrap(), None);
        fs::write(&exe, vec![0u8; 5000]).unwrap();
        assert_eq!(locate(&exe).unwrap(), None);
    }

    #[test]
    fn a_staged_msi_goes_to_the_updater_window_with_this_process_to_wait_on() {
        let dir = temp("updater");
        let msi = dir.join("delta-1.2.0").join("SourClient-1.2.0.msi");
        fs::create_dir_all(msi.parent().unwrap()).unwrap();
        fs::write(&msi, msi_bytes()).unwrap();
        let app = PathBuf::from(r"C:\Program Files\SourClient\SourClient.exe");
        let watch = Watch::default();
        assert_eq!(apply(&msi, 4242, Some(&app), "1.1.13", &watch), Some(Started::Updater));
        let calls = watch.calls.borrow();
        assert_eq!(calls.len(), 1);
        let (program, args) = &calls[0];
        assert_eq!(program, "powershell");
        let d = msi.parent().unwrap();
        let mut want = updater_command(&d.join("sour-updater.ps1"), &msi, &msi, &app, 4242, "1.1.13", "1.2.0", Some(&d.join("sour-mark.png")));
        want.extend(["-MsiSha256".into(), super::super::sha256_file(&msi).unwrap()]);
        assert_eq!(args, &want);
        assert_eq!(&args[..7], ["-NoProfile", "-ExecutionPolicy", "Bypass", "-Sta", "-WindowStyle", "Hidden", "-File"]);
        assert!(args.windows(2).any(|w| w[0] == "-LauncherPid" && w[1] == "4242"));
        assert_eq!(fs::read(d.join("sour-updater.ps1")).unwrap(), UPDATER_SCRIPT);
        assert!(fs::metadata(d.join("sour-mark.png")).unwrap().len() > 0);
    }

    #[test]
    fn without_an_msi_or_a_packaged_exe_the_waiter_runs_the_installer() {
        let dir = temp("waiter");
        let exe = dir.join("SourClient-1.2.0.exe");
        fs::write(&exe, b"MZ, but a portable copy's installer with no MSI in it").unwrap();
        let app = PathBuf::from(r"C:\Program Files\SourClient\SourClient.exe");
        for app_exe in [Some(app.as_path()), None] {
            let watch = Watch::default();
            assert_eq!(apply(&exe, 7, app_exe, "1.1.13", &watch), Some(Started::Waiter));
            let calls = watch.calls.borrow();
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].1, waiter_command(&dir.join("apply-update.ps1"), &exe, 7));
            assert_eq!(fs::read_to_string(dir.join("apply-update.ps1")).unwrap(), WAITER_SCRIPT);
        }
        // No PowerShell: the installer itself, as shipped up to 1.0.8.
        let watch = Watch { refuse: vec!["powershell"], ..Default::default() };
        assert_eq!(apply(&exe, 7, None, "", &watch), Some(Started::Direct));
        assert_eq!(watch.calls.borrow().last().unwrap().0, exe.to_string_lossy());
        // Nothing there to run.
        assert_eq!(apply(&dir.join("gone.exe"), 7, None, "", &Watch::default()), None);
    }

    #[test]
    fn names_and_versions_read_as_java_reads_them() {
        assert_eq!(version_of("SourClient-1.0.21"), "1.0.21");
        assert_eq!(version_of("installer"), "");
        assert!(is_packaged_exe(Path::new(r"C:\Program Files\SourClient\sourclient.EXE")) == cfg!(windows));
        assert!(!is_packaged_exe(Path::new(r"C:\x\sourclient-launcher.exe")));
        assert!(!is_packaged_exe(Path::new(r"C:\jdk\bin\java.exe")));
        let cmd = updater_command(Path::new("s.ps1"), Path::new("m.msi"), Path::new("i.exe"), Path::new("a.exe"), 1, "", " ", None);
        assert!(!cmd.iter().any(|a| a == "-FromVersion" || a == "-ToVersion" || a == "-Mark"));
    }

    /// The reader against a real jpackage installer: the MSI it pulls out must match the expected hash.
    /// `SOUR_EMBEDDED_MSI_LIVE=<installer.exe>;<expected msi sha256>`
    #[test]
    #[ignore]
    fn live_installer_parity() {
        let Ok(spec) = std::env::var("SOUR_EMBEDDED_MSI_LIVE") else {
            return;
        };
        let (exe, want) = spec.split_once(';').unwrap();
        let out = std::env::temp_dir().join(format!("sour-apply-live-{}.msi", std::process::id()));
        let _ = fs::remove_file(&out);
        let got = extract(Path::new(exe), &out).unwrap().expect("an MSI inside");
        let sha = super::super::sha256_file(&got).unwrap();
        eprintln!("rust extract: {} bytes, {sha}", fs::metadata(&got).unwrap().len());
        let _ = fs::remove_file(&out);
        assert_eq!(sha, want.to_lowercase());
    }
}
