//! Home Branding: the stories, the Gold ad and the default background, served to every launcher by the backend
//! (`GET /branding`). The cache is `<data>/branding/shared.json` + `shared-background.png|jpg`, which home.rs
//! reads, so Home looks the same offline and the background downloads once per change.
//! Rules: offline or an older backend keeps whatever is cached; a blank `background` deletes the cached image;
//! the image is fetched again only when its path changed or the file is missing; only paths under `/branding/`
//! are fetched.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub fn enabled() -> bool {
    std::env::var("SOUR_RUST_BRANDING").as_deref() == Ok("1")
}

fn data_dir(app: &AppHandle) -> PathBuf {
    let hub = app.state::<crate::state::StateHub>();
    PathBuf::from(hub.get(&["settings", "dataDirectory"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())
}

fn background_file(dir: &Path) -> Option<PathBuf> {
    ["png", "jpg"].iter().map(|ext| dir.join(format!("shared-background.{ext}"))).find(|f| f.is_file())
}

fn clear_background(dir: &Path) {
    for ext in ["png", "jpg"] {
        let _ = std::fs::remove_file(dir.join(format!("shared-background.{ext}")));
    }
}

/// The image's extension: PNG when the first byte is 0x89, else JPEG.
pub fn image_ext(bytes: &[u8]) -> &'static str {
    if bytes.len() > 3 && bytes[0] == 0x89 { "png" } else { "jpg" }
}

/// Whether the background must be fetched: the path changed, or the file is not there.
pub fn needs_fetch(new_path: &str, previous: &Value, have_file: bool) -> bool {
    previous["background"].as_str() != Some(new_path) || !have_file
}

/// `GET /branding` -> the cache -> `{type: branding, branding, hero}`. On its own thread; never blocks the caller.
pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    std::thread::Builder::new()
        .name("sour-branding".into())
        .spawn(move || {
            let base = crate::cloak::base_url(&app).trim_end_matches('/').to_string();
            if base.is_empty() {
                return;
            }
            let Ok(client) = crate::http::Client::new() else { return };
            let fresh = match client.exchange("GET", &format!("{base}/branding"), None, None) {
                Ok((200, body)) => match serde_json::from_str::<Value>(&body) {
                    Ok(v @ Value::Object(_)) => v,
                    _ => return,
                },
                _ => return, // offline or an older backend: keep whatever is cached
            };
            let data = data_dir(&app);
            let dir = data.join("branding");
            let previous = crate::home::branding(&data);
            let bg_path = fresh["background"].as_str().unwrap_or("").to_string();
            let written = (|| -> std::io::Result<()> {
                std::fs::create_dir_all(&dir)?;
                if bg_path.trim().is_empty() {
                    clear_background(&dir);
                } else if needs_fetch(&bg_path, &previous, background_file(&dir).is_some()) && bg_path.starts_with("/branding/") {
                    if let Ok((200, _, bytes)) = client.exchange_full("GET", &format!("{base}{bg_path}"), None, None, Default::default()) {
                        if !bytes.is_empty() {
                            clear_background(&dir);
                            std::fs::write(dir.join(format!("shared-background.{}", image_ext(&bytes))), &bytes)?;
                        }
                    }
                }
                std::fs::write(dir.join("shared.json"), serde_json::to_string(&fresh).unwrap_or_default())
            })();
            if let Err(e) = written {
                crate::slog!("[branding] cache write failed: {e}");
            }
            let gold = tauri::async_runtime::block_on(crate::meinfo::facts(&app))["gold"].as_bool().unwrap_or(false);
            let state = app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null);
            let branding = crate::home::branding(&data);
            let mut payload = Map::new();
            payload.insert("type".into(), json!("branding"));
            payload.insert("branding".into(), crate::home::branding_view(&data, &branding));
            payload.insert("hero".into(), crate::home::hero(&state, &data, gold, &branding));
            app.state::<crate::PushQueue>().push(&app, Value::Object(payload));
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_background_is_fetched_only_when_it_changed_or_is_missing() {
        let prev = json!({ "background": "/branding/a.png" });
        assert!(!needs_fetch("/branding/a.png", &prev, true));
        assert!(needs_fetch("/branding/a.png", &prev, false));
        assert!(needs_fetch("/branding/b.png", &prev, true));
        assert!(needs_fetch("/branding/a.png", &json!({ "set": false }), true));
    }

    #[test]
    fn image_kind_follows_java() {
        assert_eq!(image_ext(&[0x89, b'P', b'N', b'G']), "png");
        assert_eq!(image_ext(&[0xff, 0xd8, 0xff, 0xe0]), "jpg");
        assert_eq!(image_ext(&[0x89]), "jpg", "too short to tell = jpg, as Java's");
    }
}
