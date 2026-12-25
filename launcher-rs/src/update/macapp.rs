//! The Mac half of `apply.rs`: a verified `SourClient-<version>.dmg` takes the place of the `.app` this launcher
//! runs from.
//!
//! The manifest's signature and the dmg's hash are already checked when this starts. What is checked here is what is
//! IN the dmg: one `SourClient.app` with our bundle id, the version the file name says, a whole code signature, and -
//! once releases are signed with an Apple Developer ID - the same team as the app being replaced.
//!
//! The new app is copied to a hidden folder beside the old one, and the two trade places in ONE step
//! (`renamex_np` with `RENAME_SWAP`): killed at any moment, the launcher in /Applications is whole, old or new.
//! The old one is removed, and the new one opened, by a small waiter once this process is gone.

use super::apply::Spawn;
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// tauri.conf.json's `identifier`.
const BUNDLE_ID: &str = "com.sourclient.launcher";
const APP_NAME: &str = "SourClient.app";

/// The `.app` an exe sits in (`X.app/Contents/MacOS/SourClient`), else None: a cargo build is not an install.
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let named = |p: &Path, n: &str| p.file_name().is_some_and(|f| f == n);
    (named(macos, "MacOS") && named(contents, "Contents") && app.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))
        .then(|| app.to_path_buf())
}

/// Why this copy cannot be replaced where it is, or None when it can.
pub fn blocked(bundle: &Path) -> Option<&'static str> {
    // Opened straight from Downloads, macOS runs a quarantined app from a random read-only folder instead.
    if bundle.components().any(|c| c.as_os_str() == "AppTranslocation") || !writable(bundle) {
        return Some("Move Sour Client into the Applications folder to get updates.");
    }
    match bundle.parent() {
        Some(dir) if writable(dir) => None,
        _ => Some("This account may not change the folder Sour Client is in, so it cannot update itself."),
    }
}

fn writable(p: &Path) -> bool {
    CString::new(p.as_os_str().as_bytes()).is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0)
}

/// The app this launcher runs from.
pub fn running() -> Option<PathBuf> {
    bundle_of(&std::env::current_exe().ok()?)
}

fn run(program: &str, args: &[&std::ffi::OsStr]) -> Result<String, String> {
    let out = Command::new(program).args(args).stdin(std::process::Stdio::null()).output().map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program} {}: {}", out.status, String::from_utf8_lossy(&out.stderr).trim()));
    }
    // codesign -d reports on stderr
    Ok(format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn plist(app: &Path, key: &str) -> Result<String, String> {
    let info = app.join("Contents").join("Info.plist");
    run("/usr/bin/plutil", &["-extract".as_ref(), key.as_ref(), "raw".as_ref(), "-o".as_ref(), "-".as_ref(), info.as_os_str()]).map(|s| s.trim().to_string())
}

/// The Developer ID team an app is signed by; None = ad-hoc.
fn team(app: &Path) -> Option<String> {
    let said = run("/usr/bin/codesign", &["-dv".as_ref(), app.as_os_str()]).ok()?;
    said.lines().find_map(|l| l.strip_prefix("TeamIdentifier=")).map(str::trim).filter(|t| !t.is_empty() && *t != "not set").map(str::to_string)
}

/// A mounted dmg, let go of on every way out.
struct Mounted(PathBuf);

impl Drop for Mounted {
    fn drop(&mut self) {
        let _ = run("/usr/bin/hdiutil", &["detach".as_ref(), "-quiet".as_ref(), "-force".as_ref(), self.0.as_os_str()]);
        let _ = fs::remove_dir(&self.0); // only ever an empty folder: a mount that is still there stays
    }
}

fn mount(dmg: &Path) -> Result<Mounted, String> {
    let at = std::env::temp_dir().join(format!("sour-update-{}-{}", std::process::id(), dmg.file_stem().unwrap_or_default().to_string_lossy()));
    fs::create_dir_all(&at).map_err(|e| format!("{}: {e}", at.display()))?;
    let m = Mounted(at);
    run("/usr/bin/hdiutil", &["attach".as_ref(), "-quiet".as_ref(), "-nobrowse".as_ref(), "-noautoopen".as_ref(), "-readonly".as_ref(),
        "-mountpoint".as_ref(), m.0.as_os_str(), dmg.as_os_str()])?;
    Ok(m)
}

/// Everything about the new app that must hold before it may take the old one's place.
fn check(app: &Path, version: &str, old: &Path) -> Result<(), String> {
    let id = plist(app, "CFBundleIdentifier")?;
    if id != BUNDLE_ID {
        return Err(format!("the app in the download is {id}, not Sour Client"));
    }
    // A dmg holding another version than it was offered as would be offered again after every restart.
    let got = plist(app, "CFBundleShortVersionString")?;
    if got != version {
        return Err(format!("the app in the download is version {got}, not {version}"));
    }
    run("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), app.as_os_str()])?;
    if let Some(ours) = team(old) {
        if team(app).as_deref() != Some(ours.as_str()) {
            return Err("the app in the download is not signed by the same developer".into());
        }
    }
    Ok(())
}

fn swap(a: &Path, b: &Path) -> Result<(), String> {
    let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(|e| e.to_string());
    let (ca, cb) = (c(a)?, c(b)?);
    if unsafe { libc::renamex_np(ca.as_ptr(), cb.as_ptr(), libc::RENAME_SWAP) } == 0 {
        return Ok(());
    }
    Err(format!("{}: {}", b.display(), std::io::Error::last_os_error()))
}

/// Puts the app inside `dmg` (already verified) where `bundle` is, and starts the waiter that reopens it.
pub fn replace(dmg: &Path, bundle: &Path, pid: u32, os: &dyn Spawn) -> Result<(), String> {
    if let Some(why) = blocked(bundle) {
        return Err(why.into());
    }
    let version = super::apply::version_of(&dmg.file_stem().unwrap_or_default().to_string_lossy());
    let dir = bundle.parent().ok_or("the app has no folder")?;
    let name = bundle.file_name().ok_or("the app has no name")?.to_string_lossy().into_owned();
    let staged = dir.join(format!(".{name}.update")); // a leftover of an update that was cut short goes first
    if staged.exists() {
        fs::remove_dir_all(&staged).map_err(|e| format!("{}: {e}", staged.display()))?;
    }
    let copied = (|| {
        let mounted = mount(dmg)?;
        let new = mounted.0.join(APP_NAME);
        if !new.is_dir() {
            return Err(format!("no {APP_NAME} in the download"));
        }
        run("/usr/bin/ditto", &[new.as_os_str(), staged.as_os_str()])?;
        // the copy is what will run, so the copy is what is checked
        check(&staged, &version, bundle)?;
        swap(&staged, bundle)
    })();
    if let Err(e) = copied {
        let _ = fs::remove_dir_all(&staged);
        return Err(e);
    }
    // $0 = the app, $1 = the pid to wait for, $2 = the old app: no path is ever pasted into the script text.
    let waiter = "for i in $(seq 1 240); do kill -0 \"$1\" 2>/dev/null || break; sleep 0.5; done; sleep 1; rm -rf \"$2\"; exec /usr/bin/open \"$0\"";
    let s = |p: &Path| p.to_string_lossy().into_owned();
    os.spawn("/bin/sh", &["-c".into(), waiter.into(), s(bundle), pid.to_string(), s(&staged)]).or_else(|e| {
        // Nothing would reopen it: put the old app back, so "could not be started" is the truth.
        let back = swap(&staged, bundle);
        let _ = fs::remove_dir_all(&staged);
        back.and(Err(e))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Watch {
        calls: RefCell<Vec<(String, Vec<String>)>>,
        refuse: bool,
    }

    impl Spawn for Watch {
        fn spawn(&self, program: &str, args: &[String]) -> Result<(), String> {
            self.calls.borrow_mut().push((program.into(), args.to_vec()));
            if self.refuse { Err("refused".into()) } else { Ok(()) }
        }
    }

    struct Dir(PathBuf);

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn dir(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("sour-macapp-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    /// A real, ad-hoc signed .app whose exe is a copy of /usr/bin/true.
    fn app(at: &Path, id: &str, version: &str) {
        fs::create_dir_all(at.join("Contents/MacOS")).unwrap();
        fs::copy("/usr/bin/true", at.join("Contents/MacOS/SourClient")).unwrap();
        fs::write(
            at.join("Contents/Info.plist"),
            format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleShortVersionString</key><string>{version}</string><key>CFBundleExecutable</key><string>SourClient</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>"),
        )
        .unwrap();
        run("/usr/bin/codesign", &["--force".as_ref(), "--sign".as_ref(), "-".as_ref(), at.as_os_str()]).unwrap();
    }

    /// `d/SourClient-<named>.dmg` holding one app.
    fn dmg(d: &Path, named: &str, id: &str, version: &str, after: impl Fn(&Path)) -> PathBuf {
        let src = d.join(format!("src-{named}"));
        app(&src.join(APP_NAME), id, version);
        after(&src.join(APP_NAME));
        let out = d.join(format!("SourClient-{named}.dmg"));
        run("/usr/bin/hdiutil", &["create".as_ref(), "-quiet".as_ref(), "-srcfolder".as_ref(), src.as_os_str(), "-format".as_ref(), "UDZO".as_ref(), out.as_os_str()]).unwrap();
        out
    }

    fn left_over(d: &Path) -> Vec<String> {
        fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with('.')).collect()
    }

    #[test]
    fn the_new_app_takes_the_old_ones_place_and_a_waiter_reopens_it() {
        let d = dir("swap");
        let apps = d.0.join("My Apps");
        let installed = apps.join(APP_NAME);
        app(&installed, BUNDLE_ID, "1.2.13");
        app(&apps.join(".SourClient.app.update"), BUNDLE_ID, "0.0.1"); // an update cut short earlier
        let new = dmg(&d.0, "1.3.0", BUNDLE_ID, "1.3.0", |_| {});
        let os = Watch::default();
        replace(&new, &installed, 4242, &os).unwrap();
        assert_eq!(plist(&installed, "CFBundleShortVersionString").unwrap(), "1.3.0");
        let old = apps.join(".SourClient.app.update");
        assert_eq!(plist(&old, "CFBundleShortVersionString").unwrap(), "1.2.13", "the old app stays until the launcher is gone");
        let calls = os.calls.borrow();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "/bin/sh");
        assert_eq!(&calls[0].1[2..], &[installed.to_string_lossy().into_owned(), "4242".to_string(), old.to_string_lossy().into_owned()], "paths go as arguments, not script text");
    }

    #[test]
    fn anything_wrong_with_the_download_leaves_the_old_app_alone() {
        let d = dir("refuse");
        let apps = d.0.join("Applications");
        let installed = apps.join(APP_NAME);
        app(&installed, BUNDLE_ID, "1.2.13");
        let tampered = |a: &Path| {
            use std::io::Write;
            fs::OpenOptions::new().append(true).open(a.join("Contents/Info.plist")).unwrap().write_all(b"<!-- changed after signing -->").unwrap();
        };
        let garbage = d.0.join("SourClient-9.9.9.dmg");
        fs::write(&garbage, b"not a disk image").unwrap();
        for (bad, why) in [
            (dmg(&d.0, "1.3.1", "com.example.other", "1.3.1", |_| {}), "not Sour Client"),
            (dmg(&d.0, "1.3.2", BUNDLE_ID, "1.2.0", |_| {}), "version 1.2.0"),
            (dmg(&d.0, "1.3.3", BUNDLE_ID, "1.3.3", tampered), "codesign"),
            (garbage, "hdiutil"),
        ] {
            let os = Watch::default();
            let e = replace(&bad, &installed, 1, &os).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
            assert!(os.calls.borrow().is_empty());
            assert_eq!(plist(&installed, "CFBundleShortVersionString").unwrap(), "1.2.13");
            assert_eq!(left_over(&apps), Vec::<String>::new());
        }
    }

    #[test]
    fn when_nothing_can_reopen_it_the_old_app_comes_back() {
        let d = dir("back");
        let apps = d.0.join("Applications");
        let installed = apps.join(APP_NAME);
        app(&installed, BUNDLE_ID, "1.2.13");
        let new = dmg(&d.0, "1.3.0", BUNDLE_ID, "1.3.0", |_| {});
        assert!(replace(&new, &installed, 1, &Watch { refuse: true, ..Default::default() }).is_err());
        assert_eq!(plist(&installed, "CFBundleShortVersionString").unwrap(), "1.2.13");
        assert_eq!(left_over(&apps), Vec::<String>::new());
    }

    #[test]
    fn only_an_app_in_a_folder_we_may_change_is_an_install() {
        assert_eq!(bundle_of(Path::new("/Applications/SourClient.app/Contents/MacOS/SourClient")), Some(PathBuf::from("/Applications/SourClient.app")));
        assert_eq!(bundle_of(Path::new("/repo/launcher-rs/target/release/sourclient-launcher")), None);
        assert!(blocked(Path::new("/private/var/folders/x/T/AppTranslocation/1-2/d/SourClient.app")).is_some());
        assert!(blocked(Path::new("/System/Applications/Calculator.app")).is_some());
        let d = dir("ok");
        app(&d.0.join(APP_NAME), BUNDLE_ID, "1.0.0");
        assert_eq!(blocked(&d.0.join(APP_NAME)), None);
    }

    #[test]
    fn the_bundle_id_is_the_one_this_launcher_is_built_with() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"].as_str(), Some(BUNDLE_ID));
    }
}
