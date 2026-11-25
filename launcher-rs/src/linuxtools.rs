//! Linux: the system programs the game and launcher lean on, so a player never gets stuck on "install X".
//!
//! Two answers, in order of preference:
//!
//! 1. **Bundled** - what a game cannot START without ships inside the AppImage. Today that is `xrandr`: LWJGL 2
//!    (1.8.9) runs it to list screen modes and dies at start-up without it. `package-appimage.sh` puts it in
//!    `usr/lib/SourClient/linux-tools/` (the program in `libexec/`, its three small X libraries in `lib/`, and a
//!    `bin/xrandr` wrapper that points only that program at them). [`ensure`] copies the folder into the data
//!    directory - the AppImage's mount goes away when the launcher closes, and the game outlives it - and the game's
//!    PATH gets that `bin/` at the END, so a system `xrandr` still wins where there is one.
//! 2. **One-click install** - optional extras whose libraries vary between distros too much to bundle (FFmpeg for
//!    Clips, PulseAudio's `pactl`/`parec` for clip sound and the Spotify volume bar, a file picker, a clipboard
//!    tool). The page asks `linux.extras`; when something is missing it shows one toast with an Install button,
//!    at most once a week. `linux.installExtras` runs the distro's own package manager through `pkexec`, so the
//!    password goes into the desktop's own polkit window, never into ours. FFmpeg comes from the distro (often with
//!    VAAPI hardware encoding) rather than a third-party static build.
//!
//! Off Linux every answer is "nothing missing".

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// One extra: every inner list needs ONE of its programs on PATH.
pub struct Extra {
    pub key: &'static str,
    /// What it is for, in the player's words.
    pub why: &'static str,
    pub needs: &'static [&'static [&'static str]],
    pub apt: Option<&'static str>,
    pub dnf: Option<&'static str>,
    pub pacman: Option<&'static str>,
    pub zypper: Option<&'static str>,
}

pub const EXTRAS: &[Extra] = &[
    Extra {
        key: "ffmpeg",
        why: "Clips",
        needs: &[&["ffmpeg"]],
        apt: Some("ffmpeg"),
        // Fedora's own build; "ffmpeg" proper needs RPM Fusion enabled.
        dnf: Some("ffmpeg-free"),
        pacman: Some("ffmpeg"),
        // openSUSE names it by major version (ffmpeg-4 / ffmpeg-7) and that differs by release - left to the player.
        zypper: None,
    },
    Extra {
        key: "audio",
        why: "game sound in clips and the Spotify volume",
        needs: &[&["pactl"], &["parec"]],
        apt: Some("pulseaudio-utils"),
        dnf: Some("pulseaudio-utils"),
        pacman: Some("libpulse"),
        zypper: Some("pulseaudio-utils"),
    },
    Extra {
        key: "picker",
        why: "the file picker",
        needs: &[&["zenity", "kdialog"]],
        apt: Some("zenity"),
        dnf: Some("zenity"),
        pacman: Some("zenity"),
        zypper: Some("zenity"),
    },
    Extra {
        key: "clipboard",
        why: "copying pictures",
        needs: &[&["xclip", "wl-copy"]],
        apt: Some("xclip"),
        dnf: Some("xclip"),
        pacman: Some("xclip"),
        zypper: Some("xclip"),
    },
    // Only asked for when the bundled copy is missing (a dev or distro-packaged run).
    Extra {
        key: "xrandr",
        why: "starting Minecraft 1.8.9",
        needs: &[&["xrandr"]],
        apt: Some("x11-xserver-utils"),
        dnf: Some("xrandr"),
        pacman: Some("xorg-xrandr"),
        zypper: Some("xrandr"),
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pm {
    Apt,
    Dnf,
    Pacman,
    Zypper,
}

impl Pm {
    fn package(self, e: &Extra) -> Option<&'static str> {
        match self {
            Pm::Apt => e.apt,
            Pm::Dnf => e.dnf,
            Pm::Pacman => e.pacman,
            Pm::Zypper => e.zypper,
        }
    }

    /// The shell line `pkexec sh -c` runs. Package names come only from [`EXTRAS`] - nothing the page sends.
    pub fn script(self, packages: &[&str]) -> String {
        let list = packages.join(" ");
        match self {
            // update first: a fresh install may have no package lists yet.
            Pm::Apt => format!("apt-get update -q; DEBIAN_FRONTEND=noninteractive apt-get install -y -q {list}"),
            Pm::Dnf => format!("dnf install -y {list}"),
            Pm::Pacman => format!("pacman -S --needed --noconfirm {list}"),
            Pm::Zypper => format!("zypper --non-interactive install {list}"),
        }
    }

    /// What to tell a player to type when the one-click route cannot run.
    pub fn manual(self, packages: &[&str]) -> String {
        let list = packages.join(" ");
        match self {
            Pm::Apt => format!("sudo apt install {list}"),
            Pm::Dnf => format!("sudo dnf install {list}"),
            Pm::Pacman => format!("sudo pacman -S {list}"),
            Pm::Zypper => format!("sudo zypper install {list}"),
        }
    }
}

/// The package manager we can drive, or None: an image-based system (Fedora Silverblue / Kinoite via rpm-ostree,
/// SteamOS's read-only root) installs differently and is left to the player.
pub fn package_manager(on_path: &dyn Fn(&str) -> bool, os_release: &str, ostree: bool) -> Option<Pm> {
    let id = |k: &str| {
        os_release.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().trim_matches('"').to_lowercase()).unwrap_or_default()
    };
    if ostree || id("ID=") == "steamos" {
        return None;
    }
    [("apt-get", Pm::Apt), ("dnf", Pm::Dnf), ("pacman", Pm::Pacman), ("zypper", Pm::Zypper)]
        .into_iter()
        .find(|(cmd, _)| on_path(cmd))
        .map(|(_, pm)| pm)
}

/// The extras with something missing. `bundled_xrandr` = the AppImage's own copy is in place.
pub fn missing(on_path: &dyn Fn(&str) -> bool, bundled_xrandr: bool) -> Vec<&'static Extra> {
    EXTRAS
        .iter()
        .filter(|e| !(e.key == "xrandr" && bundled_xrandr))
        .filter(|e| !e.needs.iter().all(|any| any.iter().any(|p| on_path(p))))
        .collect()
}

/// "Clips, the file picker and copying pictures".
fn sentence(parts: &[&str]) -> String {
    match parts {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

pub fn on_path(program: &str) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::env::var_os("PATH").is_some_and(|path| {
            std::env::split_paths(&path).any(|dir| {
                std::fs::metadata(dir.join(program)).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
        })
    }
    #[cfg(not(unix))]
    {
        let _ = program;
        false
    }
}

/// `usr/lib/SourClient/linux-tools` inside the AppImage, when this build carries one.
pub fn bundled() -> Option<PathBuf> {
    let (dir, _) = crate::install::bundled_layout();
    let tools = Path::new(&dir).join("linux-tools");
    tools.join("bin").is_dir().then_some(tools)
}

/// Copies the bundled tools to `<data>/runtimes/linux-tools` (only files whose bytes differ) and returns its
/// `bin/`, or None when this build has none or the copy failed. A copy because the game keeps running after the
/// launcher - and with it the AppImage's mount - is gone.
pub fn ensure(data_dir: &Path) -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let from = bundled()?;
    let to = data_dir.join("runtimes").join("linux-tools");
    match copy_tree(&from, &to) {
        Ok(()) => Some(to.join("bin")),
        Err(e) => {
            crate::slog!("[linuxtools] could not place the bundled tools in {}: {e}", to.display());
            None
        }
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&src, &dst)?;
            continue;
        }
        let bytes = std::fs::read(&src)?;
        if std::fs::read(&dst).ok().as_deref() != Some(bytes.as_slice()) {
            // Write beside, then rename: a game starting at this moment never runs half a file.
            let part = dst.with_extension("part");
            std::fs::write(&part, &bytes)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                // 755 for everything: the bundler is not trusted to keep an exec bit, and a library is fine with one.
                std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755))?;
            }
            std::fs::rename(&part, &dst)?;
        }
    }
    Ok(())
}

/// The PATH the game starts with: ours, with the tools at the END.
pub fn game_path(tools_bin: &Path) -> std::ffi::OsString {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if !dirs.iter().any(|d| d == tools_bin) {
        dirs.push(tools_bin.to_path_buf());
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

fn os_release() -> String {
    std::fs::read_to_string("/etc/os-release").unwrap_or_default()
}

fn bundled_xrandr(app: &AppHandle) -> bool {
    let data = app.state::<crate::state::StateHub>().get(&["settings", "dataDirectory"]).and_then(|v| v.as_str().map(str::to_string));
    bundled().is_some_and(|b| b.join("bin").join("xrandr").is_file())
        || data.is_some_and(|d| Path::new(&d).join("runtimes/linux-tools/bin/xrandr").is_file())
}

const ASK_EVERY_MS: i64 = 7 * 24 * 3600 * 1000;

/// `linux.extras` / `linux.installExtras`.
pub async fn handle(app: &AppHandle, action: &str, _request: &Value) -> Option<Result<String, String>> {
    if !cfg!(target_os = "linux") {
        return Some(Ok(json!({ "missing": [], "ask": false }).to_string()));
    }
    let gone = missing(&on_path, bundled_xrandr(app));
    let pm = package_manager(&on_path, &os_release(), Path::new("/run/ostree-booted").exists());
    let packages: Vec<&str> = pm.map(|pm| gone.iter().filter_map(|e| pm.package(e)).collect()).unwrap_or_default();
    let whys: Vec<&str> = gone.iter().map(|e| e.why).collect();
    match action {
        "linux.extras" => {
            let hub = app.state::<crate::state::StateHub>();
            let asked = hub.get(&["settings", "linuxExtrasAskedAt"]).and_then(|v| v.as_i64()).unwrap_or(0);
            let now = chrono::Utc::now().timestamp_millis();
            // The game leaves this when Clips found no FFmpeg (SourFfmpeg.askLauncherToOffer): ask on this start
            // even inside the quiet week, since the in-game message sent the player here.
            let data = hub.get(&["settings", "dataDirectory"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
            let wanted = Path::new(&data).join("tools").join("linux-extras-wanted");
            let game_asked = !data.is_empty() && wanted.is_file();
            let ask = !gone.is_empty() && (game_asked || now - asked >= ASK_EVERY_MS);
            if game_asked {
                let _ = std::fs::remove_file(&wanted);
            }
            if ask {
                let _ = crate::actions::set(app, &["settings", "linuxExtrasAskedAt"], json!(now)).await;
            }
            let message = format!("Install a few small system tools for {}?", sentence(&whys));
            Some(Ok(json!({
                "missing": gone.iter().map(|e| e.key).collect::<Vec<_>>(),
                "ask": ask,
                "message": message,
                "oneClick": pm.is_some() && !packages.is_empty() && on_path("pkexec"),
                "manual": pm.map(|pm| pm.manual(&packages)).unwrap_or_default(),
            })
            .to_string()))
        }
        "linux.installExtras" => {
            let Some(pm) = pm.filter(|_| !packages.is_empty()) else {
                return Some(Ok(json!({ "ok": false, "error": "Nothing this launcher can install here." }).to_string()));
            };
            let script = pm.script(&packages);
            let manual = pm.manual(&packages);
            let app = app.clone();
            std::thread::Builder::new()
                .name("sour-linux-extras".into())
                .spawn(move || install(&app, &script, &manual))
                .ok()?;
            Some(Ok(json!({ "ok": true }).to_string()))
        }
        _ => None,
    }
}

/// Runs the install under pkexec and says how it went. pkexec exits 126 when the password window was closed and
/// 127 when no polkit agent could ask at all.
fn install(app: &AppHandle, script: &str, manual: &str) {
    crate::slog!("[linuxtools] pkexec sh -c {script:?}");
    let status = std::process::Command::new("pkexec").args(["sh", "-c", script]).status();
    let message = match status.map(|s| s.code()) {
        Ok(Some(0)) => {
            let left = missing(&on_path, bundled_xrandr(app));
            if left.is_empty() {
                "System tools installed. Turn Clips off and on in game to pick FFmpeg up.".to_string()
            } else {
                format!("Some tools are still missing. Install them yourself with: {manual}")
            }
        }
        Ok(Some(126)) => "Install cancelled.".to_string(),
        Ok(code) => {
            crate::slog!("[linuxtools] install exited {code:?}");
            format!("Could not install automatically. Install them yourself with: {manual}")
        }
        Err(e) => {
            crate::slog!("[linuxtools] pkexec did not start: {e}");
            format!("Could not install automatically. Install them yourself with: {manual}")
        }
    };
    app.state::<crate::PushQueue>().push(app, json!({ "type": "toast", "message": message }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(list: &'static [&'static str]) -> impl Fn(&str) -> bool {
        move |p| list.contains(&p)
    }

    #[test]
    fn a_full_desktop_misses_nothing_and_a_bare_one_misses_everything() {
        let full = has(&["ffmpeg", "pactl", "parec", "kdialog", "wl-copy", "xrandr"]);
        assert!(missing(&full, false).is_empty());
        let keys: Vec<&str> = missing(&has(&[]), false).iter().map(|e| e.key).collect();
        assert_eq!(keys, ["ffmpeg", "audio", "picker", "clipboard", "xrandr"]);
        // The bundled xrandr covers the one hard need.
        assert!(!missing(&has(&[]), true).iter().any(|e| e.key == "xrandr"));
        // pactl alone is not enough: clip sound records with parec.
        assert!(missing(&has(&["pactl"]), true).iter().any(|e| e.key == "audio"));
    }

    #[test]
    fn the_package_manager_and_its_lines() {
        let apt = has(&["apt-get", "pkexec"]);
        assert_eq!(package_manager(&apt, "ID=ubuntu\n", false), Some(Pm::Apt));
        assert_eq!(package_manager(&has(&["pacman"]), "ID=steamos\n", false), None, "read-only root");
        assert_eq!(package_manager(&has(&["dnf"]), "ID=fedora\n", true), None, "rpm-ostree");
        assert_eq!(package_manager(&has(&["dnf"]), "ID=\"fedora\"\n", false), Some(Pm::Dnf));
        assert_eq!(package_manager(&has(&[]), "", false), None);
        let pkgs = ["ffmpeg", "pulseaudio-utils"];
        assert_eq!(Pm::Apt.script(&pkgs), "apt-get update -q; DEBIAN_FRONTEND=noninteractive apt-get install -y -q ffmpeg pulseaudio-utils");
        assert_eq!(Pm::Pacman.manual(&["ffmpeg"]), "sudo pacman -S ffmpeg");
        let ffmpeg = &EXTRAS[0];
        assert_eq!((Pm::Dnf.package(ffmpeg), Pm::Zypper.package(ffmpeg)), (Some("ffmpeg-free"), None));
    }

    #[test]
    fn sentences_read_like_english() {
        assert_eq!(sentence(&["Clips"]), "Clips");
        assert_eq!(sentence(&["Clips", "the file picker"]), "Clips and the file picker");
        assert_eq!(sentence(&["a", "b", "c"]), "a, b and c");
    }

    #[test]
    fn the_tools_go_last_on_the_game_path_and_only_once() {
        let bin = Path::new("/data/runtimes/linux-tools/bin");
        let p = game_path(bin);
        let dirs: Vec<PathBuf> = std::env::split_paths(&p).collect();
        assert_eq!(dirs.last().map(PathBuf::as_path), Some(bin));
        assert_eq!(dirs.iter().filter(|d| d.as_path() == bin).count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn copying_the_tools_replaces_only_what_changed() {
        let root = std::env::temp_dir().join(format!("sour-linuxtools-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (from, to) = (root.join("from"), root.join("to"));
        std::fs::create_dir_all(from.join("bin")).unwrap();
        std::fs::write(from.join("bin/xrandr"), b"#!/bin/sh\n").unwrap();
        copy_tree(&from, &to).unwrap();
        assert_eq!(std::fs::read(to.join("bin/xrandr")).unwrap(), b"#!/bin/sh\n");
        std::fs::write(from.join("bin/xrandr"), b"#!/bin/sh\necho new\n").unwrap();
        copy_tree(&from, &to).unwrap();
        assert_eq!(std::fs::read(to.join("bin/xrandr")).unwrap(), b"#!/bin/sh\necho new\n");
        assert!(!to.join("bin/xrandr.part").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
