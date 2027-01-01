//! Settings > Appearance: the look (theme, accent, background), the Gold-only options, and the accent
//! palette (palette resolve + the hover / readable derivations).
//!
//! Answered here: `appearance.data`, `.set`, `.selectBackground`, `.deleteBackground`, `.reset`,
//! `.browse`, and `.saveBackground` (the wallpaper into every instance, through
//! `exports::menu_background_many`).
//!
//! Gold comes from the backend's cached `/me` (meinfo.rs); an account that cannot be checked reads as
//! "not Gold" (fail closed).
//!
//! Every value is read and written in the exact form state.json already holds on existing installs (the
//! same load rules, defaults and number spellings), so saving a look never rewrites a value it did not change.
//!
//! `deleteBackground` only deletes a file that is IN the backgrounds folder; the page only ever sends
//! gallery paths.

use crate::state::StateHub;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Manager};

const ACCENTS: [&str; 7] = ["Zest", "Mint", "Blue", "Violet", "Amber", "Rose", "Custom"];
const UI_SCALES: [&str; 5] = ["90%", "100%", "110%", "125%", "140%"];
/// What the background picker accepts (GIF included - animated backgrounds are supported).
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

// ---------------------------------------------------------------------------------------------
// Actions

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    match action {
        "appearance.browse" => {
            let app = app.clone();
            // Set when the picture is for one profile: it joins the gallery and Home's background stays as it is.
            let profile = request.get("profile").and_then(Value::as_str).map(str::to_string);
            std::thread::Builder::new()
                .name("sour-background-picker".into())
                .spawn(move || browse(&app, profile))
                .ok()?;
            Some(Ok(json!({ "ok": true }).to_string()))
        }
        "appearance.data" | "appearance.set" | "appearance.selectBackground" | "appearance.deleteBackground"
        | "appearance.reset" => {
            let gold = gold(app).await;
            let mut look = Look::read(&state(app), &crate::install::home().to_string_lossy());
            let before = look.saved();
            let outcome = run(&mut look, gold, action, request)?;
            let changes = changed(&before, &look.saved());
            if !changes.is_empty() {
                if let Err(e) = crate::actions::set_many(app, changes).await {
                    return Some(Err(e));
                }
            }
            allow_assets(app, &look);
            for payload in outcome.pushes {
                push(app, payload);
            }
            Some(Ok(outcome.reply.to_string()))
        }
        "appearance.saveBackground" => {
            // AppearanceActions.saveBackgroundAsync: answer at once, report through a toast, and refuse
            // a second run while one is in flight.
            if SAVING_BACKGROUND.swap(true, std::sync::atomic::Ordering::SeqCst) {
                toast(app, "Still saving the last one\u{2026}");
                return Some(Ok(json!({ "ok": true }).to_string()));
            }
            let gold = gold(app).await;
            let state = state(app);
            let data_dir = Look::read(&state, &crate::install::home().to_string_lossy()).data_dir;
            let app = app.clone();
            let started = std::thread::Builder::new().name("sour-save-background".into()).spawn(move || {
                let message = save_background(&state, &data_dir, gold);
                SAVING_BACKGROUND.store(false, std::sync::atomic::Ordering::SeqCst);
                toast(&app, &message);
            });
            if started.is_err() {
                SAVING_BACKGROUND.store(false, std::sync::atomic::Ordering::SeqCst);
            }
            Some(Ok(json!({ "ok": true }).to_string()))
        }
        _ => None,
    }
}

static SAVING_BACKGROUND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `saveBackgroundToInstances` + the toast `saveBackgroundAsync` makes of it: every folder under
/// `<data>/instances` gets the wallpaper, decoded once (exports::menu_background_many).
fn save_background(state: &Value, data_dir: &str, gold: bool) -> String {
    let instances = Path::new(data_dir).join("instances");
    let mut dirs = Vec::new();
    if instances.is_dir() {
        match std::fs::read_dir(&instances) {
            Ok(entries) => dirs.extend(entries.flatten().map(|e| e.path()).filter(|p| p.is_dir())),
            Err(e) => return format!("Couldn’t read the instances folder: {e}"),
        }
    }
    let look = crate::exports::Look::read(&state["settings"], &state["cosmetics"]);
    let written = if dirs.is_empty() { 0 } else { crate::exports::menu_background_many(&dirs, &look, gold) };
    slog!("[appearance] background saved to {written} of {} instance(s)", dirs.len());
    match written {
        0 => "Background saved. No instances to update yet.".into(),
        1 => "Background saved to 1 instance.".into(),
        n => format!("Background saved to {n} instances."),
    }
}

fn state(app: &AppHandle) -> Value {
    let hub = app.state::<StateHub>();
    json!({ "settings": hub.get(&["settings"]), "cosmetics": hub.get(&["cosmetics"]) })
}

pub(crate) async fn gold(app: &AppHandle) -> bool {
    crate::meinfo::theme_gold(app)
}

fn push(app: &AppHandle, payload: Value) {
    app.state::<crate::PushQueue>().push(app, payload);
}

fn toast(app: &AppHandle, message: &str) {
    push(app, json!({ "type": "toast", "message": message }));
}

/// The gallery and the chosen picture are `file:` URLs the page turns into asset URLs; a data
/// directory outside $HOME would otherwise be outside the static scope.
fn allow_assets(app: &AppHandle, look: &Look) {
    let scope = app.asset_protocol_scope();
    let _ = scope.allow_directory(look.backgrounds_dir(), false);
    if !look.background_path.trim().is_empty() {
        let _ = scope.allow_file(&look.background_path);
    }
}

/// Native picker, then the picked file is COPIED into the backgrounds folder so a wallpaper cannot
/// vanish because somebody tidied their Pictures folder. A plain thread: blocking is safe here.
fn browse(app: &AppHandle, profile: Option<String>) {
    let look = Look::read(&state(app), &crate::install::home().to_string_lossy());
    let start = Path::new(&look.background_path).parent().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned());
    let owner = crate::shots::owner(&app);
    let picked = match win::pick_image(owner, start.as_deref()) {
        Ok(Some(path)) => path,
        Ok(None) => return,
        Err(e) => return toast(app, &format!("Couldn’t add that image: {e}")),
    };
    let gold = tauri::async_runtime::block_on(gold(app));
    if !gold {
        return toast(app, &gold_message("Custom backgrounds"));
    }
    let dir = look.backgrounds_dir();
    let name = Path::new(&picked).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let copied = std::fs::create_dir_all(&dir).and_then(|_| {
        let mut target = java_path(&format!("{dir}\\{name}"));
        if Path::new(&target).exists() {
            // Never overwrite an existing wallpaper with a same-named different file.
            let ms = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            target = java_path(&format!("{dir}\\{ms}-{name}"));
        }
        std::fs::copy(&picked, &target).map(|_| target)
    });
    let target = match copied {
        Ok(target) => target,
        Err(e) => return toast(app, &format!("Couldn’t add that image: {e}")),
    };
    // Re-read: the picker may have been open for a long time.
    let mut look = Look::read(&state(app), &crate::install::home().to_string_lossy());
    let before = look.saved();
    if profile.is_none() {
        look.background_path = target.clone();
    }
    if let Err(e) = tauri::async_runtime::block_on(crate::actions::set_many(app, changed(&before, &look.saved()))) {
        return toast(app, &format!("Couldn’t add that image: {e}"));
    }
    allow_assets(app, &look);
    let mut payload = Map::new();
    payload.insert("type".into(), json!("appearance"));
    payload.extend(data(&look, gold));
    if let Some(profile) = profile {
        payload.insert("profile".into(), json!(profile));
        payload.insert("added".into(), json!(target));
    }
    push(app, Value::Object(payload));
}

// ---------------------------------------------------------------------------------------------
// The page's requests, as AppearanceActions answers them (no I/O but the gallery and delete)

pub struct Outcome {
    pub reply: Value,
    pub pushes: Vec<Value>,
}

pub fn run(look: &mut Look, gold: bool, action: &str, request: &Value) -> Option<Outcome> {
    let mut pushes = Vec::new();
    let reply = match action {
        "appearance.data" => Value::Object(data(look, gold)),
        "appearance.set" => {
            let key = java_string_of(request.get("key"), "");
            let refusal = apply(look, gold, &key, request.get("value"));
            if refusal.is_none() {
                
                pushes.push(json!({ "type": "accent", "accent": accent_tokens(look, gold) }));
            }
            let mut reply = data(look, gold);
            if let Some(refusal) = refusal {
                reply.insert("error".into(), json!(refusal));
            }
            Value::Object(reply)
        }
        "appearance.selectBackground" => {
            let path = java_string_of(request.get("path"), "");
            let mut reply = Map::new();
            if !is_blank(&path) && path != look.background_path && !gold {
                reply.insert("error".into(), json!(gold_message("Custom backgrounds")));
            } else {
                look.background_path = path;
            }
            reply.extend(data(look, gold));
            Value::Object(reply)
        }
        "appearance.deleteBackground" => {
            let path = java_string_of(request.get("path"), "");
            let mut reply = Map::new();
            if !is_blank(&path) {
                match delete_background(look, &path) {
                    Ok(()) => {
                        // A deleted file cannot stay the selected one, or the next launch paints
                        // nothing and the page shows a filename that no longer exists.
                        if path == look.background_path {
                            look.background_path = String::new();
                        }
                    }
                    Err(e) => {
                        reply.insert("error".into(), json!(format!("Couldn’t delete that file: {e}")));
                    }
                }
            }
            reply.extend(data(look, gold));
            Value::Object(reply)
        }
        "appearance.reset" => {
            look.accent_name = "Zest".into();
            look.ui_scale = 100;
            look.scroll = 100;
            look.reduced_motion = false;
            look.smooth_animations = true;
            // "Reset appearance" restores the SHIPPED background, it never strips it.
            look.background_enabled = true;
            look.background_path = String::new();
            look.accent_hex = "#087815".into();
            
            pushes.push(json!({ "type": "accent", "accent": accent_tokens(look, gold) }));
            Value::Object(data(look, gold))
        }
        _ => return None,
    };
    Some(Outcome { reply, pushes })
}

/// `AppearanceActions.apply`: None when applied, else why it was refused (nothing changed then).
fn apply(look: &mut Look, gold: bool, key: &str, value: Option<&Value>) -> Option<String> {
    match key {
        "accentName" => {
            let name = java_string_of(value, "null");
            if !name.eq_ignore_ascii_case("Zest") && !gold {
                return Some(gold_message("Full accent control"));
            }
            look.accent_name = if is_blank(&name) { "Custom".into() } else { name };
        }
        "accentHex" => {
            if !gold {
                return Some(gold_message("Full accent control"));
            }
            let hex = java_string_of(value, "null");
            look.accent_hex = if is_blank(&hex) { "#8FD86B".into() } else { hex };
            look.accent_name = "Custom".into();
        }
        "uiScale" => {
            let n = percent(value, look.ui_scale);
            look.ui_scale = if n <= 0 { 100 } else { n };
        }
        "scrollSensitivity" => look.scroll = number(value, look.scroll).clamp(40, 220),
        "reducedMotion" => look.reduced_motion = value == Some(&Value::Bool(true)),
        "glassStyle" | "cardOpacity" | "cardBlur" | "panelOpacity" | "bgDim" | "bgBlur" => {
            if !gold {
                return Some(gold_message("Glass"));
            }
            match key {
                "glassStyle" => look.glass_style = glass_style(&java_string_of(value, "null")),
                "cardOpacity" => look.card_opacity = number(value, look.card_opacity).clamp(30, 100),
                "cardBlur" => look.card_blur = number(value, look.card_blur).clamp(0, 24),
                "panelOpacity" => look.panel_opacity = number(value, look.panel_opacity).clamp(30, 100),
                "bgBlur" => look.bg_blur = number(value, look.bg_blur).clamp(0, 20),
                _ => {
                    let v = number(value, look.bg_dim);
                    look.bg_dim = if v <= 0 { 0 } else { v.min(90) };
                }
            }
        }
        "smoothAnimations" => look.smooth_animations = value == Some(&Value::Bool(true)),
        // Gold: anything but the default - background ON, shipped image.
        "backgroundEnabled" => {
            let on = value == Some(&Value::Bool(true));
            if !on && !gold {
                return Some(gold_message("Background controls"));
            }
            look.background_enabled = on;
        }
        _ => return Some(format!("Unknown appearance setting: {key}")),
    }
    None
}

fn delete_background(look: &Look, path: &str) -> Result<(), String> {
    let dir = look.backgrounds_dir();
    let normal = java_path(path);
    let inside = Path::new(&normal).parent().map(|p| p.to_string_lossy().eq_ignore_ascii_case(&dir)).unwrap_or(false);
    if !inside {
        return Err("only pictures in the backgrounds folder can be deleted here".into());
    }
    match std::fs::remove_file(&normal) {
        Ok(()) => Ok(()),
        // Files.deleteIfExists: already gone is not a failure.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// `AppearanceActions.data()`.
pub fn data(look: &Look, gold: bool) -> Map<String, Value> {
    let background = if gold { look.background_path.clone() } else { String::new() };
    let mut d = Map::new();
    d.insert("accents".into(), json!(ACCENTS));
    // EFFECTIVE, not stored: a lapsed plan shows what is actually painted (GoldAppearancePolicy).
    d.insert("accentName".into(), json!(effective_accent_name(look, gold)));
    d.insert("accentHex".into(), json!(effective_accent_hex(look, gold)));
    d.insert("uiScales".into(), json!(UI_SCALES));
    d.insert("uiScale".into(), json!(format!("{}%", look.ui_scale)));
    d.insert("scrollSensitivity".into(), json!(look.scroll));
    d.insert("cardOpacity".into(), json!(look.card_opacity));
    d.insert("cardBlur".into(), json!(look.card_blur));
    d.insert("glassStyle".into(), json!(look.glass_style));
    d.insert("panelOpacity".into(), json!(look.panel_opacity));
    d.insert("bgDim".into(), json!(look.bg_dim));
    d.insert("bgBlur".into(), json!(look.bg_blur));
    d.insert("reducedMotion".into(), json!(look.reduced_motion));
    d.insert("smoothAnimations".into(), json!(look.smooth_animations));
    d.insert("backgroundEnabled".into(), json!(!gold || look.background_enabled));
    d.insert("backgroundPath".into(), json!(background));
    d.insert("backgroundName".into(), json!(file_name(&background)));
    d.insert("backgroundUrl".into(), json!(file_url(&background)));
    d.insert("gallery".into(), Value::Array(gallery(&look.backgrounds_dir(), &background)));
    d.insert("gold".into(), json!(gold));
    d.insert("accentTokens".into(), accent_tokens(look, gold));
    d
}

/// Every image added, newest first, as absolute `file:` URLs (never copied into the web root).
fn gallery(dir: &str, active: &str) -> Vec<Value> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut rows: Vec<(i64, String)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = java_path(&format!("{dir}\\{name}"));
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if !meta.is_file() || !IMAGE_EXTENSIONS.contains(&extension(&name).as_str()) {
            continue;
        }
        let ms = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
        rows.push((ms, name));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0)); // stable sort
    rows.into_iter()
        .map(|(_, name)| {
            let path = java_path(&format!("{dir}\\{name}"));
            json!({ "path": path, "name": name, "url": crate::shots::file_uri(&path), "active": path == active })
        })
        .collect()
}

fn gold_message(feature: &str) -> String {
    format!("{feature} need Sour Gold.")
}

fn file_name(path: &str) -> String {
    if is_blank(path) {
        return "No background selected".into();
    }
    java_path(path).rsplit(crate::launch::SEP).next().unwrap_or("").to_string()
}

fn file_url(path: &str) -> String {
    if is_blank(path) {
        return String::new();
    }
    let normal = java_path(path);
    let mut url = crate::shots::file_uri(&normal);
    // Path.toUri marks a directory that exists with a trailing slash.
    if Path::new(&normal).is_dir() && !url.ends_with('/') {
        url.push('/');
    }
    url
}

fn extension(name: &str) -> String {
    name.rfind('.').map(|i| name[i + 1..].to_lowercase()).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// The look: Settings + Cosmetics, read with the stored format's load rules and defaults

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub theme_name: String,
    /// `Settings.getAccentName()` - never blank ("Custom" when unset).
    pub accent_name: String,
    /// `Cosmetics.getAccentHex()` - never blank.
    pub accent_hex: String,
    pub ui_scale: i32,
    pub scroll: i32,
    pub card_opacity: i32,
    pub card_blur: i32,
    pub glass_style: String,
    pub panel_opacity: i32,
    /// Effective 0..90 (stored as -1 for 0).
    pub bg_dim: i32,
    pub bg_blur: i32,
    pub reduced_motion: bool,
    pub smooth_animations: bool,
    pub background_enabled: bool,
    pub background_path: String,
    pub data_dir: String,
}

impl Look {
    /// `state` = `{"settings": {...}, "cosmetics": {...}}` as in state.json; `home` = the helper's
    /// `user.home` (the data directory's fallback).
    pub fn read(state: &Value, home: &str) -> Look {
        let s = |k: &str| state.get("settings").and_then(|m| m.get(k));
        let int = |k: &str, fallback: i64| jlong(s(k), fallback) as i32;
        let accent_name = jstring(s("accentName"));
        let theme_name = jstring(s("themeName"));
        let accent_hex = jstring(state.get("cosmetics").and_then(|m| m.get("accentHex")));
        let data_dir = jstring(s("dataDirectory"));
        let ui_scale = int("uiScale", 100);
        let bg_dim = int("bgDim", 55);
        Look {
            theme_name: if is_blank(&theme_name) { "Sour Dark".into() } else { theme_name },
            accent_name: if is_blank(&accent_name) { "Custom".into() } else { accent_name },
            accent_hex: if is_blank(&accent_hex) { "#087815".into() } else { accent_hex },
            ui_scale: if ui_scale <= 0 { 100 } else { ui_scale },
            scroll: int("scrollSensitivity", 100).clamp(40, 220),
            card_opacity: int("cardOpacity", 92).clamp(30, 100),
            card_blur: int("cardBlur", 0).clamp(0, 24),
            glass_style: glass_style(&jstring(s("glassStyle"))),
            panel_opacity: int("panelOpacity", 76).clamp(30, 100),
            bg_dim: if bg_dim <= 0 { 0 } else { bg_dim.min(90) },
            bg_blur: int("bgBlur", 0).clamp(0, 20),
            reduced_motion: jbool(s("reducedMotion"), false),
            smooth_animations: jbool(s("smoothAnimations"), true),
            background_enabled: jbool(s("backgroundEnabled"), true),
            background_path: jstring(s("backgroundImagePath")),
            data_dir: if is_blank(&data_dir) { format!("{home}/SourClientData") } else { data_dir },
        }
    }

    /// The page-owned keys as `StateStore.toMap` writes them: (["settings"|"cosmetics", key], value).
    pub fn saved(&self) -> Vec<(Vec<String>, Value)> {
        let set = |k: &str, v: Value| (vec!["settings".to_string(), k.to_string()], v);
        vec![
            set("accentName", json!(self.accent_name)),
            set("uiScale", json!(self.ui_scale)),
            set("scrollSensitivity", json!(self.scroll)),
            set("cardOpacity", json!(self.card_opacity)),
            set("cardBlur", json!(self.card_blur)),
            set("glassStyle", json!(self.glass_style)),
            set("panelOpacity", json!(self.panel_opacity)),
            set("bgDim", json!(if self.bg_dim == 0 { -1 } else { self.bg_dim })),
            set("bgBlur", json!(self.bg_blur)),
            set("reducedMotion", json!(self.reduced_motion)),
            set("smoothAnimations", json!(self.smooth_animations)),
            set("backgroundEnabled", json!(self.background_enabled)),
            set("backgroundImagePath", json!(self.background_path)),
            (vec!["cosmetics".into(), "accentHex".into()], json!(self.accent_hex)),
        ]
    }

    /// `Path.of(dataDirectory, "backgrounds").toString()`.
    pub fn backgrounds_dir(&self) -> String {
        java_path(&format!("{}\\backgrounds", self.data_dir))
    }
}

fn changed(before: &[(Vec<String>, Value)], after: &[(Vec<String>, Value)]) -> Vec<(Vec<String>, Value)> {
    after.iter().zip(before).filter(|(a, b)| a.1 != b.1).map(|(a, _)| a.clone()).collect()
}

fn glass_style(raw: &str) -> String {
    let s = raw.to_lowercase();
    match s.as_str() {
        "frosted" | "clear" | "custom" => s,
        _ => "solid".into(),
    }
}

fn effective_accent_name(look: &Look, gold: bool) -> String {
    if gold { look.accent_name.clone() } else { "Zest".into() }
}

fn effective_accent_hex(look: &Look, gold: bool) -> String {
    if gold { look.accent_hex.clone() } else { "#087815".into() }
}

// ---------------------------------------------------------------------------------------------
// Theme: the palette resolve and the accent derivations (float/double arithmetic kept exact, so a
// stored accent always produces the same colours)

pub(crate) type Rgb = (i32, i32, i32);

const TOK_BG_PRIMARY: Rgb = (0x0C, 0x10, 0x17);
const TOK_LIGHT_BG_PRIMARY: Rgb = (0xE7, 0xEB, 0xF1);
const TOK_TEXT_PRIMARY: Rgb = (0xEB, 0xF0, 0xF7);
const TOK_LIGHT_TEXT_PRIMARY: Rgb = (0x1B, 0x22, 0x2C);
const TOK_ACCENT_PRIMARY_DEFAULT: Rgb = (0x08, 0x78, 0x15);
const TOK_ACCENT_DEFAULT_HOVER: Rgb = (0x0A, 0xA0, 0x1D);

/// The accent colour tokens for a look (theme, accent name / hex) the page and the boot payload use.
pub fn accent_tokens(look: &Look, gold: bool) -> Value {
    let light = look.theme_name.to_lowercase().contains("light");
    let ground = if light { TOK_LIGHT_BG_PRIMARY } else { TOK_BG_PRIMARY };
    let fill = accent_primary(&effective_accent_name(look, gold), &effective_accent_hex(look, gold));
    let hover = if fill == TOK_ACCENT_PRIMARY_DEFAULT { TOK_ACCENT_DEFAULT_HOVER } else { blend(fill, TOK_TEXT_PRIMARY, 0.20) };
    let ink = if light { TOK_LIGHT_TEXT_PRIMARY } else { TOK_TEXT_PRIMARY };
    let mut readable = fill;
    let mut i = 0;
    while i < 14 && contrast(readable, ground) < 4.5 {
        readable = blend(readable, ink, 0.11);
        i += 1;
    }
    json!({
        "fill": hex(fill),
        "hover": hex(hover),
        "readable": hex(readable),
        "fillRgb": format!("{}, {}, {}", fill.0, fill.1, fill.2),
        "readableRgb": format!("{}, {}, {}", readable.0, readable.1, readable.2),
    })
}

pub(crate) fn accent_primary(name: &str, custom_hex: &str) -> Rgb {
    match name.to_lowercase().as_str() {
        "blue" => (0x4F, 0xB6, 0xFF),
        "violet" => (0x8B, 0x7C, 0xFF),
        "amber" => (0xF1, 0xB8, 0x5A),
        "rose" => (0xFF, 0x7F, 0x9F),
        "mint" | "forest" => (0x4C, 0xAF, 0x50),
        "custom" => parse_color(custom_hex).unwrap_or(TOK_ACCENT_PRIMARY_DEFAULT),
        _ => TOK_ACCENT_PRIMARY_DEFAULT,
    }
}

/// `Theme.parseColor`: `Color.decode` of the text with a `#` put in front when it has none.
/// That is `Integer.decode`, so after the `#`: hex digits, no sign, at most 0x7FFFFFFF; the low 24
/// bits are the colour.
pub(crate) fn parse_color(raw: &str) -> Option<Rgb> {
    if is_blank(raw) {
        return None;
    }
    let text = if raw.starts_with('#') { raw.to_string() } else { format!("#{raw}") };
    let digits = &text[1..];
    if digits.is_empty() || digits.starts_with('+') || digits.starts_with('-') || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let trimmed = digits.trim_start_matches('0');
    if trimmed.len() > 8 {
        return None;
    }
    let value = if trimmed.is_empty() { 0 } else { u64::from_str_radix(trimmed, 16).ok()? };
    if value > 0x7FFF_FFFF {
        return None;
    }
    Some((((value >> 16) & 0xFF) as i32, ((value >> 8) & 0xFF) as i32, (value & 0xFF) as i32))
}

/// `Theme.blend`: float arithmetic, `Math.round(float)` (half up), capped at 255.
pub(crate) fn blend(a: Rgb, b: Rgb, ratio: f32) -> Rgb {
    let inv = 1f32 - ratio;
    let mix = |x: i32, y: i32| (((x as f32) * inv + (y as f32) * ratio).round() as i32).min(255);
    (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

fn channel_luminance(raw: i32) -> f64 {
    let v = raw as f64 / 255.0;
    if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn luminance(c: Rgb) -> f64 {
    0.2126 * channel_luminance(c.0) + 0.7152 * channel_luminance(c.1) + 0.0722 * channel_luminance(c.2)
}

fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

// ---------------------------------------------------------------------------------------------
// Value rules: how stored strings and numbers are parsed and written back

/// `String.isBlank`.
pub(crate) fn is_blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

/// `Jsons.string`: absent/null -> "", else `String.valueOf`.
pub(crate) fn jstring(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        other => java_string_of(other, ""),
    }
}

/// `String.valueOf(request.getOrDefault(key, absent))`: an explicit null is "null".
pub(crate) fn java_string_of(v: Option<&Value>, absent: &str) -> String {
    match v {
        None => absent.to_string(),
        Some(Value::Null) => "null".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => match n.as_i64() {
            Some(i) => i.to_string(),
            None => java_double(n.as_f64().unwrap_or(0.0)),
        },
        // SimpleJson.stringify-ish; only ever fed to a parse that fails either way.
        Some(other) => other.to_string(),
    }
}

/// `Double.toString`.
pub(crate) fn java_double(d: f64) -> String {
    if d.is_nan() {
        return "NaN".into();
    }
    if d.is_infinite() {
        return if d > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let a = d.abs();
    if a == 0.0 || (1e-3..1e7).contains(&a) {
        let s = format!("{d}");
        return if s.contains('.') { s } else { format!("{s}.0") };
    }
    let s = format!("{d:e}");
    let (mantissa, exp) = s.split_once('e').unwrap_or((&s, "0"));
    let mantissa = if mantissa.contains('.') { mantissa.to_string() } else { format!("{mantissa}.0") };
    format!("{mantissa}E{exp}")
}

/// `Jsons.longValue`: a number (`longValue`, so a double truncates), or a string `Long.parseLong` takes.
pub(crate) fn jlong(v: Option<&Value>, fallback: i64) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().unwrap_or_else(|| n.as_f64().map(|f| f as i64).unwrap_or(fallback)),
        // Long.parseLong: optional sign, digits (Rust's i64 parse reads the same).
        _ => jstring(v).parse::<i64>().unwrap_or(fallback),
    }
}

/// `Jsons.bool`.
pub(crate) fn jbool(v: Option<&Value>, fallback: bool) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        _ => {
            let s = jstring(v);
            if is_blank(&s) { fallback } else { s.eq_ignore_ascii_case("true") }
        }
    }
}

/// `AppearanceActions.number`: a Number's `intValue()` (a long wraps, a double saturates), else
/// `(int) Double.parseDouble(String.valueOf(value).trim())`, else the fallback.
fn number(v: Option<&Value>, fallback: i32) -> i32 {
    match v {
        Some(Value::Number(n)) => match n.as_i64() {
            Some(i) => i as i32,
            None => n.as_f64().map(|f| f as i32).unwrap_or(fallback),
        },
        other => parse_java_double(&java_string_of(other, "null")).map(|f| f as i32).unwrap_or(fallback),
    }
}

/// `AppearanceActions.percent`: always through the text, `%` removed.
fn percent(v: Option<&Value>, fallback: i32) -> i32 {
    parse_java_double(&java_string_of(v, "null").replace('%', "")).map(|f| f as i32).unwrap_or(fallback)
}

/// `Double.parseDouble` for the decimal forms (String.trim, optional f/d suffix, Java's own
/// spelling of NaN and Infinity; hex floats are not modelled).
pub(crate) fn parse_java_double(raw: &str) -> Option<f64> {
    let s = raw.trim_matches(|c: char| c <= ' ');
    let body = s.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(s);
    let unsigned = body.strip_prefix(['+', '-']).unwrap_or(body);
    if unsigned == "NaN" {
        return Some(f64::NAN);
    }
    if unsigned == "Infinity" {
        return Some(if body.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY });
    }
    // Rust also takes "inf"/"nan" in any case; Java does not. A suffix is only legal after a number.
    if unsigned.is_empty() || !unsigned.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-')) {
        return None;
    }
    if !unsigned.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    body.parse::<f64>().ok()
}

/// `Path.of(text).toString()` off Windows: see `launch::jpath`.
#[cfg(not(windows))]
pub fn java_path(text: &str) -> String {
    crate::launch::jpath(text)
}

/// `Path.of(text).toString()` on Windows: `/` becomes `\`, repeated separators collapse, and a
/// trailing one goes (except a root like `C:\`).
#[cfg(windows)]
pub fn java_path(text: &str) -> String {
    let slashed = text.replace('/', "\\");
    let (prefix, rest) = match slashed.strip_prefix("\\\\") {
        Some(unc) => ("\\\\", unc),
        None => ("", slashed.as_str()),
    };
    let mut out = String::from(prefix);
    let mut last_sep = !prefix.is_empty();
    for c in rest.chars() {
        if c == '\\' {
            if last_sep {
                continue;
            }
            last_sep = true;
        } else {
            last_sep = false;
        }
        out.push(c);
    }
    let is_root = out.len() == 3 && out.as_bytes()[1] == b':' || out == "\\";
    if out.ends_with('\\') && !is_root && out.len() > prefix.len() {
        out.pop();
    }
    out
}

/// Explorer's own file picker, several files at once (`NativeFileDialog.openMany`). Empty when cancelled.
/// Blocks: call it from a plain thread.
#[cfg(windows)]
pub(crate) fn pick_files(owner: isize, title: &str, filter_name: &str, spec: &str) -> Result<Vec<String>, String> {
    win::pick_many(owner, title, filter_name, spec)
}

#[cfg(not(windows))]
pub(crate) fn pick_files(owner: isize, title: &str, filter_name: &str, spec: &str) -> Result<Vec<String>, String> {
    crate::unixdesk::pick_many(owner, title, filter_name, spec)
}

#[cfg(not(windows))]
use crate::unixdesk as win;

// ---------------------------------------------------------------------------------------------
// Windows: the file picker

#[cfg(windows)]
mod win {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::*;

    /// Several files of one kind. Empty when cancelled.
    pub fn pick_many(owner: isize, title: &str, filter_name: &str, spec: &str) -> Result<Vec<String>, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message().to_string())?;
            let options = dialog.GetOptions().map_err(|e| e.message().to_string())?;
            dialog.SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_ALLOWMULTISELECT).map_err(|e| e.message().to_string())?;
            let _ = dialog.SetTitle(&HSTRING::from(title));
            let (name, spec) = (HSTRING::from(filter_name), HSTRING::from(spec));
            let filters = [COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }];
            let _ = dialog.SetFileTypes(&filters);
            let parent = (owner != 0).then_some(HWND(owner as *mut _));
            if let Err(e) = dialog.Show(parent) {
                if e.code().0 as u32 == 0x8007_04C7 {
                    return Ok(Vec::new());
                }
                return Err(format!("{} ({:#010x})", e.message(), e.code().0 as u32));
            }
            let items = dialog.GetResults().map_err(|e| e.message().to_string())?;
            let mut out = Vec::new();
            for i in 0..items.GetCount().map_err(|e| e.message().to_string())? {
                let item = items.GetItemAt(i).map_err(|e| e.message().to_string())?;
                let path = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| e.message().to_string())?;
                out.push(path.to_string().map_err(|e| e.to_string())?);
                CoTaskMemFree(Some(path.0 as *const _));
            }
            Ok(out)
        }
    }

    /// Explorer's own file picker, pictures only. Ok(None) when cancelled.
    pub fn pick_image(owner: isize, start: Option<&str>) -> Result<Option<String>, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message().to_string())?;
            let options = dialog.GetOptions().map_err(|e| e.message().to_string())?;
            dialog.SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM).map_err(|e| e.message().to_string())?;
            let _ = dialog.SetTitle(&HSTRING::from("Select background media"));
            let name = HSTRING::from("Images (png, jpg, gif, webp)");
            let spec = HSTRING::from("*.png;*.jpg;*.jpeg;*.gif;*.webp");
            let filters = [COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }];
            let _ = dialog.SetFileTypes(&filters);
            if let Some(start) = start {
                if let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(start), None) {
                    let _ = dialog.SetFolder(&folder);
                }
            }
            let parent = (owner != 0).then_some(HWND(owner as *mut _));
            if let Err(e) = dialog.Show(parent) {
                // HRESULT_FROM_WIN32(ERROR_CANCELLED): the player closed it.
                if e.code().0 as u32 == 0x8007_04C7 {
                    return Ok(None);
                }
                return Err(format!("{} ({:#010x})", e.message(), e.code().0 as u32));
            }
            let item = dialog.GetResult().map_err(|e| e.message().to_string())?;
            let path = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| e.message().to_string())?;
            let text = path.to_string().map_err(|e| e.to_string())?;
            CoTaskMemFree(Some(path.0 as *const _));
            Ok(Some(text))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_match_java() {
        // Theme defaults: Zest on the dark ground.
        let look = Look::read(&json!({}), "C:\\Users\\x");
        let t = accent_tokens(&look, false);
        assert_eq!(t["fill"], "#087815");
        assert_eq!(t["hover"], "#0AA01D");
        assert_eq!(parse_color("ff8800"), Some((255, 136, 0)));
        assert_eq!(parse_color("#1FFFFFF"), Some((255, 255, 255)));
        assert_eq!(parse_color("#FFFFFFFF"), None);
        assert_eq!(parse_color("#-12"), None);
        assert_eq!(parse_color("#"), None);
        #[cfg(windows)]
        {
            assert_eq!(java_path("C:/a//b/"), "C:\\a\\b");
            assert_eq!(java_path("C:\\"), "C:\\");
            assert_eq!(java_path("\\\\srv\\share\\x"), "\\\\srv\\share\\x");
        }
        #[cfg(not(windows))]
        {
            assert_eq!(java_path("/a//b/"), "/a/b");
            assert_eq!(java_path("/"), "/");
            assert_eq!(java_path("/home/x\\backgrounds"), "/home/x/backgrounds");
        }
        assert_eq!(java_double(12.0), "12.0");
        assert_eq!(java_double(1e10), "1.0E10");
        assert_eq!(percent(Some(&json!("110%")), 7), 110);
        assert_eq!(percent(Some(&json!(125.9)), 7), 125);
        assert_eq!(number(Some(&json!(" 12.7 ")), 7), 12);
        assert_eq!(number(Some(&json!("inf")), 7), 7);
        assert_eq!(number(Some(&json!("Infinity")), 7), i32::MAX);
        assert_eq!(number(Some(&json!(4294967297i64)), 7), 1);
        assert_eq!(number(Some(&json!(true)), 7), 7);
        // bgDim: 0 is a real choice, stored as -1.
        let mut l = Look::read(&json!({ "settings": { "bgDim": -1 } }), "h");
        assert_eq!(l.bg_dim, 0);
        assert!(l.saved().iter().any(|(p, v)| p[1] == "bgDim" && *v == json!(-1)));
        assert_eq!(apply(&mut l, true, "bgDim", Some(&json!(95))), None);
        assert_eq!(l.bg_dim, 90);
    }

    /// Replays a list of operations against a saved state and writes the replies, pushes and saved look.
    /// `SOUR_PARITY_APPEARANCE` = {"state": file, "home": dir, "data": dir?, "gold": bool, "ops": file,
    /// "out": file}. Prints `PARITY ok` once the output is written.
    #[test]
    fn parity_appearance() {
        let Ok(spec) = std::env::var("SOUR_PARITY_APPEARANCE") else { return };
        let spec: Value = serde_json::from_str(&spec).unwrap();
        let text = |k: &str| spec[k].as_str().unwrap_or("").to_string();
        let raw = std::fs::read_to_string(text("state")).unwrap();
        let state: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).unwrap();
        let mut look = Look::read(&state, &text("home"));
        if !text("data").is_empty() {
            look.data_dir = text("data");
        }
        let gold = spec["gold"].as_bool().unwrap_or(false);
        let ops: Value = serde_json::from_str(&std::fs::read_to_string(text("ops")).unwrap()).unwrap();
        let mut results = Vec::new();
        for op in ops.as_array().unwrap() {
            let action = op["action"].as_str().unwrap_or("");
            let row = match run(&mut look, gold, action, op) {
                Some(outcome) => json!({ "reply": outcome.reply, "pushes": outcome.pushes }),
                None => json!({ "failure": format!("not a Rust action: {action}") }),
            };
            results.push(row);
        }
        let mut saved = Map::new();
        for (path, value) in look.saved() {
            saved.insert(path[1].clone(), value);
        }
        let out = json!({ "results": results, "saved": saved });
        std::fs::write(text("out"), serde_json::to_string_pretty(&out).unwrap()).unwrap();
        println!("PARITY ok");
    }
}
