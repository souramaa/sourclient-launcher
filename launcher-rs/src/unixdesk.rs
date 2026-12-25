//! The Linux side of the desktop calls `shots::win` and `appearance::win` make on Windows: open a file or
//! folder, pick files, thumbnail a screenshot, copy a picture, move a file to the Trash.
//!
//! Same function names and shapes as the Windows modules, so the call sites stay one line
//! (`shots.rs` and `appearance.rs` alias this module as `win` off Windows).
//!
//! Pickers and the clipboard go through the desktop's own tools (zenity on GNOME-likes, kdialog on KDE,
//! wl-copy / xclip) rather than GTK from a worker thread: GTK dialogs must run on the GTK main thread,
//! which belongs to Tauri's event loop, and every caller here is a plain blocking thread.
//! The Trash is the freedesktop.org spec done by hand, so it needs no helper tool at all.
//!
//! On a Mac the same functions use the system's own pieces instead: `open`, AppleScript `choose file` /
//! `choose folder` through `osascript`, the clipboard through AppleScript, and `/usr/bin/trash` (macOS 15+)
//! or Finder for the Trash. Every one ships with macOS, so nothing has to be installed.

use crate::shots::{CopyError, RecycleError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn com_init() {}

/// A command for one of the DESKTOP's own programs (zenity, kdialog, xdg-open, a file manager, wl-copy, xclip).
///
/// Inside the AppImage, AppRun and its GTK hook point a dozen variables into the bundle - GTK_PATH,
/// GDK_PIXBUF_MODULE_FILE, GSETTINGS_SCHEMA_DIR, GIO_MODULE_DIR, XDG_DATA_DIRS, LD_LIBRARY_PATH... - and a child
/// inherits them. The host's zenity then loads the bundle's GTK modules against its own GTK and dies before a
/// window opens. So any variable
/// that mentions $APPDIR loses those entries, or goes entirely when nothing else is left in it.
fn host(program: &str) -> Command {
    let mut c = Command::new(program);
    if let Some(appdir) = std::env::var("APPDIR").ok().filter(|d| !d.is_empty()) {
        for (key, value) in std::env::vars() {
            if let Some(kept) = without_appdir(&value, &appdir) {
                if kept.is_empty() {
                    c.env_remove(&key);
                } else {
                    c.env(&key, kept);
                }
            }
        }
    }
    c
}

/// `value` with every `:`-separated entry inside `appdir` dropped; None when it never mentions `appdir`.
fn without_appdir(value: &str, appdir: &str) -> Option<String> {
    if !value.contains(appdir) {
        return None;
    }
    Some(value.split(':').filter(|p| !p.is_empty() && !p.starts_with(appdir)).collect::<Vec<_>>().join(":"))
}

/// The calling thread only (Linux applies setpriority(PRIO_PROCESS, tid) per thread), like
/// Windows' THREAD_PRIORITY_LOWEST: thumbnail and scan work must not compete with a running game.
#[cfg(not(target_os = "macos"))]
pub fn low_priority() {
    unsafe {
        let tid = libc::syscall(libc::SYS_gettid) as libc::id_t;
        let _ = libc::setpriority(libc::PRIO_PROCESS, tid, 15);
    }
}

/// macOS: the calling thread into the background band (low CPU and I/O priority), which is per-thread there.
#[cfg(target_os = "macos")]
pub fn low_priority() {
    unsafe {
        let _ = libc::setpriority(libc::PRIO_DARWIN_THREAD, 0, libc::PRIO_DARWIN_BG);
    }
}

#[cfg(target_os = "macos")]
const OPENER: &str = "open";
#[cfg(not(target_os = "macos"))]
const OPENER: &str = "xdg-open";

/// `xdg-open` (`open` on a Mac), detached. Whatever the desktop maps the file or folder to.
pub fn open(path: &str) -> Result<(), String> {
    host(OPENER)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{OPENER}: {e}"))
}

/// A FOLDER in the file manager. Linux: `xdg-open` on a directory follows
/// the desktop's `inode/directory` default, and on some setups that is the BROWSER - "Open folder" showed a
/// file:// listing in a web page. So ask the file manager itself first: the freedesktop FileManager1.ShowFolders
/// call (Nautilus, Dolphin, Nemo, Thunar, Caja), then a known file manager on PATH, and only then xdg-open.
#[cfg(not(target_os = "macos"))]
pub fn open_folder(path: &str) -> Result<(), String> {
    let uri = crate::shots::file_uri(path);
    let shown = host("dbus-send")
        .args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "--type=method_call", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowFolders"])
        .arg(format!("array:string:{uri}"))
        .arg("string:")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if shown {
        return Ok(());
    }
    for fm in ["nautilus", "dolphin", "nemo", "thunar", "caja", "pcmanfm", "pcmanfm-qt", "spacefm", "konqueror"] {
        if has(fm) {
            let started = host(fm).arg(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            if started.is_ok() {
                return Ok(());
            }
        }
    }
    open(path)
}

/// A Mac's `open` on a folder is always Finder.
#[cfg(target_os = "macos")]
pub fn open_folder(path: &str) -> Result<(), String> {
    open(path)
}

// ---------------------------------------------------------------------------------------------
// Pickers

enum Tool {
    Zenity,
    Kdialog,
}

fn has(tool: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(tool).is_file()))
        .unwrap_or(false)
}

/// KDE first on a KDE desktop (its own dialog looks native there), zenity everywhere else.
fn tool() -> Option<Tool> {
    let kde = std::env::var("XDG_CURRENT_DESKTOP").map(|d| d.to_ascii_uppercase().contains("KDE")).unwrap_or(false);
    match (kde, has("kdialog"), has("zenity")) {
        (true, true, _) => Some(Tool::Kdialog),
        (_, _, true) => Some(Tool::Zenity),
        (_, true, false) => Some(Tool::Kdialog),
        _ => None,
    }
}

const NO_PICKER: &str = "no file picker found - install zenity or kdialog";

/// Patterns as globs ("*.png"), whatever form the caller used: "*.png;*.jpg" or bare extensions.
fn globs(patterns: &[String]) -> Vec<String> {
    patterns
        .iter()
        .flat_map(|p| p.split(';'))
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| if p.starts_with('*') { p.to_string() } else { format!("*.{}", p.trim_start_matches('.')) })
        .collect()
}

/// A string literal for AppleScript: backslash and quote escaped.
#[cfg(target_os = "macos")]
fn applescript_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Run `osascript -e <script>`; Ok(Some(stdout)) on success, Ok(None) when the user cancelled (error -128).
#[cfg(target_os = "macos")]
fn osascript(script: &str) -> Result<Option<String>, String> {
    let out = Command::new("osascript").arg("-e").arg(script).stdin(Stdio::null()).output().map_err(|e| format!("osascript: {e}"))?;
    if out.status.success() {
        return Ok(Some(String::from_utf8_lossy(&out.stdout).into_owned()));
    }
    let err = String::from_utf8_lossy(&out.stderr);
    if err.contains("-128") {
        Ok(None)
    } else {
        Err(format!("osascript: {}", err.trim()))
    }
}

/// The Mac picker: AppleScript's `choose file` / `choose folder`, one POSIX path per line. AppleScript filters
/// by extension (`of type {"png", "jpg"}`); a glob it cannot express is dropped, which only widens the filter.
#[cfg(target_os = "macos")]
fn run_picker(title: &str, start: Option<&str>, _label: &str, patterns: &[String], many: bool, folder: bool) -> Result<Vec<String>, String> {
    let exts: Vec<String> = globs(patterns)
        .iter()
        .filter_map(|g| g.strip_prefix("*.").filter(|e| !e.is_empty() && !e.contains(['*', '?'])).map(applescript_str))
        .collect();
    let mut chooser = format!("{} with prompt {}", if folder { "choose folder" } else { "choose file" }, applescript_str(title));
    if !folder && !exts.is_empty() {
        chooser.push_str(&format!(" of type {{{}}}", exts.join(", ")));
    }
    if let Some(dir) = start.filter(|d| Path::new(d).is_dir()) {
        chooser.push_str(&format!(" default location (POSIX file {})", applescript_str(dir)));
    }
    if many {
        chooser.push_str(" with multiple selections allowed");
    }
    // Always a list, so one loop prints both shapes.
    let script = format!(
        "set picked to ({chooser})\nif class of picked is not list then set picked to {{picked}}\nset out to \"\"\nrepeat with f in picked\nset out to out & POSIX path of f & linefeed\nend repeat\nreturn out"
    );
    Ok(osascript(&script)?
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect())
        .unwrap_or_default())
}

/// Run the picker. Ok(empty) when cancelled (both tools exit 1 for that).
#[cfg(not(target_os = "macos"))]
fn run_picker(title: &str, start: Option<&str>, label: &str, patterns: &[String], many: bool, folder: bool) -> Result<Vec<String>, String> {
    let globs = globs(patterns);
    let mut command = match tool().ok_or(NO_PICKER)? {
        Tool::Zenity => {
            let mut c = host("zenity");
            c.arg("--file-selection").arg(format!("--title={title}"));
            if folder {
                c.arg("--directory");
            }
            if many {
                c.arg("--multiple").arg("--separator=\n");
            }
            if let Some(dir) = start {
                // A trailing slash makes zenity open INSIDE the folder rather than select it.
                c.arg(format!("--filename={}/", dir.trim_end_matches('/')));
            }
            if !globs.is_empty() {
                c.arg(format!("--file-filter={label} | {}", globs.join(" ")));
            }
            c
        }
        Tool::Kdialog => {
            let mut c = host("kdialog");
            c.arg("--title").arg(title);
            if folder {
                c.arg("--getexistingdirectory").arg(start.unwrap_or("."));
            } else {
                c.arg("--getopenfilename").arg(start.unwrap_or("."));
                if !globs.is_empty() {
                    c.arg(format!("{}|{label}", globs.join(" ")));
                }
                if many {
                    c.arg("--multiple").arg("--separate-output");
                }
            }
            c
        }
    };
    // stderr is kept: it used to go to /dev/null, so a picker that died on start left no trace anywhere.
    let out = command.stdin(Stdio::null()).output().map_err(|e| format!("file picker: {e}"))?;
    let err = String::from_utf8_lossy(&out.stderr);
    let err = err.trim();
    if !err.is_empty() {
        eprintln!("[picker] {}", err.lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" | "));
    }
    match out.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&out.stdout).lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()),
        Some(1) => Ok(Vec::new()),
        other => Err(match err.lines().last() {
            Some(last) => format!("The file picker could not open ({}): {last}", other.map_or("crashed".to_string(), |c| format!("exit {c}"))),
            None => format!("The file picker could not open ({})", other.map_or("crashed".to_string(), |c| format!("exit {c}"))),
        }),
    }
}

/// `shots::win::pick_file`. Empty `exts` = any file (a Linux `java` binary has no extension).
pub fn pick_file(_owner: isize, title: &str, start_in: Option<&str>, exts: &[&str]) -> Result<Option<String>, String> {
    let patterns: Vec<String> = exts.iter().map(|e| e.to_string()).collect();
    Ok(run_picker(title, start_in, &exts.join(", "), &patterns, false, false)?.into_iter().next())
}

pub fn pick_folder(_owner: isize) -> Result<Option<String>, String> {
    Ok(run_picker("Add a screenshots folder", None, "", &[], false, true)?.into_iter().next())
}

pub fn pick_folder_titled(_owner: isize, title: &str) -> Result<Option<String>, String> {
    Ok(run_picker(title, None, "", &[], false, true)?.into_iter().next())
}

/// Several files at once: the clipboard's file-list form is Windows-only here, so off Windows the first
/// picture is copied and the page is told.
pub fn copy_files(files: &[String]) -> Result<(), CopyError> {
    match files.first() {
        Some(f) => copy_image(f),
        None => Err(CopyError::Unreadable),
    }
}

/// `appearance::win::pick_many`: `spec` is Windows' "*.png;*.jpg" form.
pub fn pick_many(_owner: isize, title: &str, filter_name: &str, spec: &str) -> Result<Vec<String>, String> {
    run_picker(title, None, filter_name, &[spec.to_string()], true, false)
}

pub fn pick_image(_owner: isize, start: Option<&str>) -> Result<Option<String>, String> {
    let spec = vec!["*.png;*.jpg;*.jpeg;*.gif;*.webp".to_string()];
    Ok(run_picker("Select background media", start, "Images (png, jpg, gif, webp)", &spec, false, false)?.into_iter().next())
}

// ---------------------------------------------------------------------------------------------
// Thumbnail and clipboard

/// Same output as the WIC path: fit inside `max` on the longest side (never upscaled), JPEG quality 84.
pub fn thumbnail(path: &str, out: &str, max: u32) -> Result<(), String> {
    let img = image::open(path).map_err(|e| e.to_string())?;
    let (w, h) = (img.width(), img.height());
    let k = (max as f64 / w.max(h) as f64).min(1.0);
    let (tw, th) = (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1));
    let img = if (tw, th) != (w, h) { img.resize_exact(tw, th, image::imageops::FilterType::Triangle) } else { img };
    let file = std::fs::File::create(out).map_err(|e| e.to_string())?;
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 84);
    encoder.encode_image(&img.to_rgb8()).map_err(|e| e.to_string())
}

/// macOS: AppleScript reads the file as PNG or JPEG data straight onto the clipboard. GIF/WebP are re-encoded
/// to a temporary PNG first, since AppleScript has no clipboard class for them.
#[cfg(target_os = "macos")]
pub fn copy_image(path: &str) -> Result<(), CopyError> {
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    let (file, class, temp) = match ext.as_deref() {
        Some("png") => (PathBuf::from(path), "PNGf", None),
        Some("jpg") | Some("jpeg") => (PathBuf::from(path), "JPEG", None),
        _ => {
            let img = image::open(path).map_err(|_| CopyError::Unreadable)?;
            let tmp = std::env::temp_dir().join(format!("sourclient-copy-{}.png", std::process::id()));
            img.save_with_format(&tmp, image::ImageFormat::Png).map_err(|e| CopyError::Failed(e.to_string()))?;
            (tmp.clone(), "PNGf", Some(tmp))
        }
    };
    if !file.is_file() {
        return Err(CopyError::Unreadable);
    }
    let script = format!("set the clipboard to (read (POSIX file {}) as \u{ab}class {class}\u{bb})", applescript_str(&file.to_string_lossy()));
    let result = osascript(&script);
    if let Some(t) = temp {
        let _ = std::fs::remove_file(t);
    }
    result.map(|_| ()).map_err(CopyError::Failed)
}

/// The file's own bytes onto the clipboard with its own image type, via wl-copy (Wayland) or xclip (X11).
#[cfg(not(target_os = "macos"))]
pub fn copy_image(path: &str) -> Result<(), CopyError> {
    let bytes = std::fs::read(path).map_err(|_| CopyError::Unreadable)?;
    let mime = match Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => "image/png",
    };
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let mut command = if wayland && has("wl-copy") {
        let mut c = host("wl-copy");
        c.arg("--type").arg(mime);
        c
    } else if has("xclip") {
        let mut c = host("xclip");
        c.args(["-selection", "clipboard", "-t", mime, "-i"]);
        c
    } else {
        return Err(CopyError::Failed("no clipboard tool found - install wl-clipboard or xclip".into()));
    };
    use std::io::Write;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| CopyError::Failed(e.to_string()))?;
    child.stdin.take().map(|mut s| s.write_all(&bytes)).transpose().map_err(|e| CopyError::Failed(e.to_string()))?;
    // Both tools fork a server that keeps the selection alive and let the parent exit.
    match child.wait() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(CopyError::Failed(format!("clipboard tool exited with {s}"))),
        Err(e) => Err(CopyError::Failed(e.to_string())),
    }
}

// ---------------------------------------------------------------------------------------------
// Trash

/// macOS: `/usr/bin/trash` (macOS 15 and later), else Finder's `delete`, which asks once for permission to
/// control Finder. Both are the real Trash, so Put Back works.
#[cfg(target_os = "macos")]
pub fn recycle(path: &str) -> Result<(), RecycleError> {
    let source = std::fs::canonicalize(path).map_err(|_| RecycleError::Refused)?;
    if Path::new("/usr/bin/trash").is_file() {
        let status = Command::new("/usr/bin/trash").arg(&source).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        if status.is_ok_and(|s| s.success()) && !source.exists() {
            return Ok(());
        }
    }
    let script = format!("tell application \"Finder\" to delete (POSIX file {} as alias)", applescript_str(&source.to_string_lossy()));
    match osascript(&script) {
        Ok(_) if !source.exists() => Ok(()),
        _ => Err(RecycleError::Refused),
    }
}

// freedesktop.org Trash spec, home trash only (Linux).

#[cfg(not(target_os = "macos"))]
fn trash_dir() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(data.join("Trash"))
}

/// RFC 2396 escaping of the absolute path, as the spec asks for `Path=`.
#[cfg(not(target_os = "macos"))]
fn escape(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The Trash or nothing, like Windows' Recycle Bin rule. A file on another filesystem than the home
/// Trash cannot be renamed into it, and is refused rather than copied-then-deleted.
#[cfg(not(target_os = "macos"))]
pub fn recycle(path: &str) -> Result<(), RecycleError> {
    let source = std::fs::canonicalize(path).map_err(|_| RecycleError::Refused)?;
    let trash = trash_dir().ok_or(RecycleError::NoBin)?;
    let (files, info) = (trash.join("files"), trash.join("info"));
    std::fs::create_dir_all(&files).and_then(|_| std::fs::create_dir_all(&info)).map_err(|_| RecycleError::NoBin)?;
    let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or(RecycleError::Refused)?;
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
        _ => (name.clone(), String::new()),
    };
    let date = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S");
    for n in 0..1000 {
        let candidate = if n == 0 { name.clone() } else { format!("{stem}.{n}{ext}") };
        let info_file = info.join(format!("{candidate}.trashinfo"));
        // create_new claims the name atomically, as the spec requires, before the move.
        let claimed = std::fs::OpenOptions::new().write(true).create_new(true).open(&info_file);
        let Ok(mut f) = claimed else { continue };
        use std::io::Write;
        let body = format!("[Trash Info]\nPath={}\nDeletionDate={date}\n", escape(&source.to_string_lossy()));
        if f.write_all(body.as_bytes()).is_err() {
            let _ = std::fs::remove_file(&info_file);
            return Err(RecycleError::Refused);
        }
        return match std::fs::rename(&source, files.join(&candidate)) {
            Ok(()) => Ok(()),
            Err(e) => {
                let _ = std::fs::remove_file(&info_file);
                // EXDEV: another filesystem, so this Trash is not one we can use for it.
                if e.raw_os_error() == Some(libc::EXDEV) {
                    Err(RecycleError::NoBin)
                } else {
                    Err(RecycleError::Refused)
                }
            }
        };
    }
    Err(RecycleError::Refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appimage_entries_leave_host_programs_alone() {
        let app = "/tmp/.mount_SourClXYZ";
        assert_eq!(without_appdir("/usr/share:/usr/local/share", app), None);
        assert_eq!(without_appdir(&format!("{app}/usr/share:/usr/share"), app).as_deref(), Some("/usr/share"));
        assert_eq!(without_appdir(&format!("{app}/usr/lib/gtk-3.0"), app).as_deref(), Some(""));
        assert_eq!(without_appdir(&format!("/usr/bin:{app}/usr/bin::/bin"), app).as_deref(), Some("/usr/bin:/bin"));
    }

    #[test]
    fn globs_take_every_form() {
        let g = |s: &[&str]| globs(&s.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!(g(&["*.png;*.jpg"]), vec!["*.png", "*.jpg"]);
        assert_eq!(g(&["png", ".jar"]), vec!["*.png", "*.jar"]);
        assert!(g(&[]).is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn applescript_strings_are_escaped() {
        assert_eq!(applescript_str(r#"a "b" \c"#), r#""a \"b\" \\c""#);
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn trash_path_is_escaped() {
        assert_eq!(escape("/home/a b/shot #1.png"), "/home/a%20b/shot%20%231.png");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn recycle_moves_into_trash_with_info() {
        let root = std::env::temp_dir().join(format!("sc-trash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::env::set_var("XDG_DATA_HOME", root.join("data"));
        let victim = root.join("shot.png");
        std::fs::write(&victim, b"x").unwrap();
        recycle(&victim.to_string_lossy()).ok().expect("recycled");
        assert!(!victim.exists());
        assert!(root.join("data/Trash/files/shot.png").is_file());
        let info = std::fs::read_to_string(root.join("data/Trash/info/shot.png.trashinfo")).unwrap();
        assert!(info.contains("Path=") && info.contains("shot.png"));
        // A second file of the same name gets a numbered slot instead of overwriting.
        std::fs::write(&victim, b"y").unwrap();
        recycle(&victim.to_string_lossy()).ok().expect("recycled twice");
        assert!(root.join("data/Trash/files/shot.1.png").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }
}
