//! Where this launcher lives and whose home it uses.
//!
//! The REAL home (`%USERPROFILE%`, so `~\.sourclient\state.json` with real tokens) is used only by a plain installed
//! launcher: an exe named `SourClient.exe` that is not inside a repo checkout - and by a dev launcher in the
//! repository root (`SourClient.exe` directly in a checkout's root). Anything else - a dev
//! `sourclient-launcher.exe` from `target\`, or any run with `SOUR_HELPER_HOME` set - gets a scratch home, so a dev
//! build can never touch `~/.sourclient`. `SOUR_HELPER_HOME` keeps its old name on purpose: the test scripts set it.

use std::path::{Path, PathBuf};

#[cfg(windows)]
fn default_home() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| std::env::temp_dir().display().to_string());
    PathBuf::from(base).join("SourClient-rs-dev").join("home")
}

/// Off Windows the scratch home sits under XDG_DATA_HOME (~/.local/share), never the real ~.
#[cfg(not(windows))]
fn default_home() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("SourClient-rs-dev").join("home")
}

/// The shipped binary's file name: `SourClient.exe` on Windows (any case, like the file system), `SourClient`
/// on Linux (exact - the AppImage's `usr/bin/SourClient`; cargo's `sourclient-launcher` never matches).
fn is_shipped_name(exe: &Path) -> bool {
    let Some(name) = exe.file_name().map(|n| n.to_string_lossy().into_owned()) else { return false };
    if cfg!(windows) {
        name.eq_ignore_ascii_case("SourClient.exe")
    } else {
        name == "SourClient"
    }
}

/// `exe` is the shipped launcher: the shipped name and not under a checkout.
fn is_installed_exe(exe: &Path) -> bool {
    is_shipped_name(exe) && crate::devbuild::repo_root_from(exe).is_none()
}

/// The user's home folder: `%USERPROFILE%` on Windows, `$HOME` elsewhere.
pub fn user_home() -> PathBuf {
    PathBuf::from(std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default())
}

/// The user's Downloads folder: `%USERPROFILE%\Downloads` on Windows; on Linux the desktop's own
/// XDG_DOWNLOAD_DIR from ~/.config/user-dirs.dirs (a translated "Téléchargements" included), else ~/Downloads.
pub fn downloads_dir() -> PathBuf {
    let home = user_home();
    #[cfg(not(windows))]
    {
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
        if let Ok(text) = std::fs::read_to_string(config.join("user-dirs.dirs")) {
            for line in text.lines() {
                if let Some(value) = line.trim().strip_prefix("XDG_DOWNLOAD_DIR=") {
                    let value = value.trim().trim_matches('"');
                    let path = match value.strip_prefix("$HOME") {
                        Some(rest) => PathBuf::from(format!("{}{rest}", home.display())),
                        None => PathBuf::from(value),
                    };
                    if path.is_absolute() && path != home {
                        return path;
                    }
                }
            }
        }
    }
    home.join("Downloads")
}

/// Per-user cache space: `%LOCALAPPDATA%` on Windows, `$XDG_CACHE_HOME` (~/.cache) on Linux.
pub fn cache_base() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")));
    base.unwrap_or_else(std::env::temp_dir)
}

/// The vanilla launcher's game folder (`sharedMinecraftDir`): `%APPDATA%\.minecraft` (else the home's) on
/// Windows, `~/.minecraft` on Linux.
pub fn vanilla_minecraft_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var("APPDATA").ok().filter(|s| !s.trim().is_empty()).map(PathBuf::from).unwrap_or_else(user_home);
    #[cfg(target_os = "macos")]
    {
        // The vanilla launcher's folder on a Mac: no dot, under Application Support.
        let home = user_home();
        let home = if home.as_os_str().is_empty() { PathBuf::from(".") } else { home };
        return home.join("Library").join("Application Support").join("minecraft");
    }
    #[cfg(not(windows))]
    let base = user_home();
    let base = if base.as_os_str().is_empty() { PathBuf::from(".") } else { base };
    base.join(".minecraft")
}

/// The install folder, when this process is the installed launcher.
pub fn install_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    is_installed_exe(&exe).then(|| exe.parent().map(Path::to_path_buf)).flatten()
}

/// `exe` is a dev launcher in the repository root: `SourClient.exe` directly in the root of a checkout whose `.git`
/// is a directory. It uses the real home, like an installed launcher. A copy in a WORKTREE root (`.git` is a file),
/// cargo's `sourclient-launcher.exe` and anything under `target\` stay on the scratch home, so a test build still
/// never touches `~/.sourclient`.
fn is_main_checkout_exe(exe: &Path) -> bool {
    let Some(dir) = exe.parent() else { return false };
    is_shipped_name(exe)
        && crate::devbuild::repo_root_from(exe).is_some_and(|root| root == dir)
        && dir.join(".git").is_dir()
}

/// The checkout's root, when this process is a dev launcher in the repository root.
pub fn main_checkout_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    is_main_checkout_exe(&exe).then(|| exe.parent().map(Path::to_path_buf)).flatten()
}

/// The home this launcher uses - also where the shell writes its own log.
pub fn home() -> PathBuf {
    if let Some(home) = std::env::var_os("SOUR_HELPER_HOME").filter(|h| !h.is_empty()) {
        return PathBuf::from(home);
    }
    if install_dir().is_some() || main_checkout_dir().is_some() {
        return user_home();
    }
    default_home()
}

/// What `bundled-mods` is resolved against (working directory, then code base): the install folder for an
/// installed launcher - so wherever the shortcut started us from can never supply a different core mod (a stale
/// bundled-mods under another working directory would ship an old jar) - else the working directory, then the
/// checkout this dev exe was built from.
pub fn bundled_layout() -> (String, String) {
    // The AppImage keeps its resources where Tauri's bundler puts them, usr/lib/SourClient beside usr/bin.
    #[cfg(not(windows))]
    if let Some(bin) = install_dir() {
        // A Mac .app keeps them in Contents/Resources beside Contents/MacOS.
        let lib = bin.parent().and_then(|up| {
            [up.join("lib").join("SourClient"), up.join("Resources")].into_iter().find(|l| l.join("bundled-mods").is_dir())
        });
        if let Some(lib) = lib {
            let d = lib.display().to_string();
            return (d.clone(), d);
        }
    }
    // A dev launcher in the repository root takes the checkout's own bundled-mods, whatever the cwd.
    if let Some(dir) = install_dir().or_else(main_checkout_dir) {
        let d = dir.display().to_string();
        return (d.clone(), d);
    }
    let user_dir = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("target");
    (user_dir, repo.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn only_the_shipped_linux_binary_gets_the_real_home() {
        assert!(is_installed_exe(Path::new("/tmp/.mount_SourCl/usr/bin/SourClient")));
        assert!(!is_installed_exe(Path::new("/home/a/sc/target/debug/sourclient-launcher")));
        assert!(!is_installed_exe(Path::new("/usr/bin/sourclient")));
        let checkout = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("SourClient");
        assert!(!is_installed_exe(&checkout));
    }

    #[cfg(windows)]
    #[test]
    fn only_a_shipped_exe_gets_the_real_home() {
        assert!(is_installed_exe(Path::new(r"C:\Program Files\SourClient\SourClient.exe")));
        assert!(is_installed_exe(Path::new(r"C:\Program Files\SourClient\sourclient.EXE")));
        assert!(!is_installed_exe(Path::new(r"C:\x\target\debug\sourclient-launcher.exe")));
        // A packaged copy sitting inside a checkout is a dev run.
        let checkout = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("SourClient.exe");
        assert!(!is_installed_exe(&checkout));
    }

    #[test]
    fn only_the_main_checkout_root_exe_is_the_dev_launcher() {
        const SHIPPED: &str = if cfg!(windows) { "SourClient.exe" } else { "SourClient" };
        let root = std::env::temp_dir().join(format!("sc-main-co-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join("target").join("release")).unwrap();
        std::fs::write(root.join("release.ps1"), "").unwrap();
        std::fs::create_dir_all(root.join("launcher-rs")).unwrap();
        std::fs::write(root.join("launcher-rs").join("Cargo.toml"), "").unwrap();
        assert!(is_main_checkout_exe(&root.join(SHIPPED)));
        assert!(!is_main_checkout_exe(&root.join("sourclient-launcher.exe")));
        assert!(!is_main_checkout_exe(&root.join("target").join("release").join(SHIPPED)));
        // A worktree root: `.git` is a FILE, so a packaged copy there stays a scratch-home test run.
        let wt = root.join("wt");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join(".git"), "gitdir: x").unwrap();
        std::fs::write(wt.join("release.ps1"), "").unwrap();
        std::fs::create_dir_all(wt.join("launcher-rs")).unwrap();
        std::fs::write(wt.join("launcher-rs").join("Cargo.toml"), "").unwrap();
        assert!(!is_main_checkout_exe(&wt.join(SHIPPED)));
        let _ = std::fs::remove_dir_all(&root);
    }
}
