//! Which folders the page may load pictures from through the asset protocol.
//!
//! The static scope in `tauri.conf.json` used to be `$HOME/**` and `$TEMP/**`, which let the page read
//! ANY file in the user's folder. Nothing in the launcher needed that. The page only ever shows files the
//! Rust side handed it as `file:///` URLs (bridge.js turns those into asset URLs), so the scope is now
//! empty and every folder one of those URLs points into is opened here, the moment it leaves Rust:
//! from a bridge answer (main.rs `bridge_call`) or a push (`PushQueue::push`). The folders that already
//! opened themselves (appearance, cloak art, screenshots) keep doing so.
//!
//! Folders, not files, and never recursive: a screenshot list is thousands of files, and Tauri checks
//! every allowed pattern on every image load. One entry per folder keeps that check short.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

static GRANTED: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

/// Opens the folder of every `file:///` URL in `text` (a JSON answer or push) to the asset protocol.
pub fn grant_from(app: &AppHandle, text: &str) {
    if !text.contains("file:///") {
        return;
    }
    let dirs = folders_in(text);
    if dirs.is_empty() {
        return;
    }
    let mut granted = GRANTED.lock().unwrap();
    let granted = granted.get_or_insert_with(HashSet::new);
    let scope = app.asset_protocol_scope();
    for dir in dirs {
        if granted.insert(dir.clone()) {
            let _ = scope.allow_directory(&dir, false);
        }
    }
}

/// The folders behind the `file:///` URLs in `text`, read the way bridge.js reads them: the URL runs to the
/// first quote, whitespace, `)` or backslash; a query or fragment (`?v=` cache busters) is not part of the path.
pub fn folders_in(text: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("file:///") {
        let tail = &rest[at + "file:///".len()..];
        let end = tail.find(|c: char| c == '"' || c == '\'' || c == ')' || c == '\\' || c.is_whitespace()).unwrap_or(tail.len());
        let raw = &tail[..end];
        rest = &tail[end..];
        let raw = raw.split(['?', '#']).next().unwrap_or("");
        let Some(decoded) = percent_decode(raw) else { continue };
        if decoded.is_empty() {
            continue;
        }
        #[cfg(not(windows))]
        let decoded = format!("/{decoded}");
        let dir = if decoded.ends_with('/') { PathBuf::from(decoded.trim_end_matches('/')) } else { Path::new(&decoded).parent().map(Path::to_path_buf).unwrap_or_default() };
        // A drive or filesystem root is never a picture folder; refusing it keeps "C:/" out of the scope.
        if dir.as_os_str().is_empty() || dir.parent().is_none() || dir.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
            continue;
        }
        if !out.contains(&dir) {
            out.push(dir);
        }
    }
    out
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn reads_the_folders_bridge_js_would_load_from() {
        let text = r#"{"url":"file:///C:/Users/a/SourClientData/screenshots/x%20y.png","thumb":"file:///C:/Users/a/cache/t.png?v=3","bg":"file:///D:/Pics/bg.jpg"}"#;
        assert_eq!(
            folders_in(text),
            vec![PathBuf::from("C:/Users/a/SourClientData/screenshots"), PathBuf::from("C:/Users/a/cache"), PathBuf::from("D:/Pics")]
        );
    }

    #[cfg(windows)]
    #[test]
    fn never_opens_a_drive_root_or_a_climb() {
        assert!(folders_in(r#""file:///C:/x.png""#).is_empty());
        assert!(folders_in(r#""file:///C:/a/../b/x.png""#).is_empty());
        assert!(folders_in(r#""file:///C:/a/%ZZ.png""#).is_empty());
        assert!(folders_in("no urls here").is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_url_opens_that_folder() {
        assert_eq!(folders_in(r#""file:///C:/Users/a/backgrounds/""#), vec![PathBuf::from("C:/Users/a/backgrounds")]);
    }

    #[cfg(windows)]
    #[test]
    fn matches_what_file_uri_writes() {
        let path = r"C:\Users\a b\SourClientData\shots\Ünïcode #1.png";
        let url = crate::shots::file_uri(path);
        assert_eq!(folders_in(&format!("\"{url}\"")), vec![PathBuf::from("C:/Users/a b/SourClientData/shots")]);
    }
}
