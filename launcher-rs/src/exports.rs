//! The game files a launch writes into an instance ("Writing game files"):
//!
//! - `sourclient/ui/menu-background.properties` + `current-background.png` (the wallpaper the in-game menus
//!   draw); one decode serves many instances (`appearance.saveBackground`).
//! - `sourclient/ui/theme.properties` and the themed Forge splash (`config/splash.properties`,
//!   `resources/pack.mcmeta`, three PNGs in two folders).
//! - the licence clear-out and `sourclient/backend.properties`.
//!
//! Whether the account is Gold and the backend URL are handed in; everything else is read from the
//! settings/cosmetics.
//!
//! Notes on the output:
//! - `.properties` keys are in insertion order, and the date comment carries an offset (`+13:00`).
//! - PNGs are encoded by the `png` crate. The splash logo reproduces Java2D's nearest-neighbour scaler
//!   (OpenJDK `ScaledBlit.c`: `shift`, `SRCLOC`) and its lossy non-premultiplied SrcOver (`AlphaMath.c`
//!   mul8/div8 tables), so it is pixel-identical to the logo earlier launcher versions made.
//! - A JPEG wallpaper (and the shipped default, which is one) is decoded by WIC.
//! - Formats: JPEG, PNG, GIF, BMP, TIFF and WBMP are accepted. WIC reads more (WebP, HEIC...), so the file is
//!   sniffed and anything else is "unreadable" -> the shipped default.

use crate::appearance::{accent_primary, blend, is_blank, jbool, jlong, jstring, java_path, parse_color, Rgb};
use crate::imports::properties_store;
use crate::layout::OMap;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The wordmark `BrandIcons.wordmark()` reads (`/brand/wordmark.png`).
const WORDMARK: &[u8] = include_bytes!("../../src/main/resources/brand/wordmark.png");
/// `DefaultBackgroundArt.RESOURCE`.
const DEFAULT_BACKGROUND: &[u8] = include_bytes!("../../src/main/resources/backgrounds/sour-default-background.jpg");
/// `DefaultBackgroundArt.SOURCE_MARKER`.
const DEFAULT_MARKER: &str = "bundled:sour-default-background";

const SPLASH_PACK_MCMETA: &str = "{\n  \"pack\": {\n    \"pack_format\": 1,\n    \"description\": \"SourClient Forge splash resources\"\n  }\n}\n";

// ---------------------------------------------------------------------------------------------
// Inputs: the Settings / Cosmetics getters these exports read

pub struct Look {
    pub theme_name: String,
    accent_name: String,
    accent_hex: String,
    general_ui_hex: String,
    custom_background_hex: String,
    roundness: i64,
    background_enabled: bool,
    background_path: String,
}

impl Look {
    /// `settings` / `cosmetics` as state.json holds them (`StateStore.settingsToMap` / `cosmeticsToMap`).
    pub fn read(settings: &Value, cosmetics: &Value) -> Look {
        let s = |k: &str| settings.get(k);
        let theme_name = jstring(s("themeName"));
        let accent_name = jstring(s("accentName"));
        let accent_hex = jstring(cosmetics.get("accentHex"));
        let roundness = match s("roundness") {
            None | Some(Value::Null) => 0,
            other => jlong(other, 0).clamp(0, 12),
        };
        Look {
            // Settings.getThemeName / getAccentName, Cosmetics.getAccentHex
            theme_name: if is_blank(&theme_name) { "Sour Dark".into() } else { theme_name },
            accent_name: if is_blank(&accent_name) { "Custom".into() } else { accent_name },
            // Not #8FD86B: loading state already turns a blank into the shipped green
            // (appearance::Look reads it the same way).
            accent_hex: if is_blank(&accent_hex) { "#087815".into() } else { accent_hex },
            general_ui_hex: valid_hex(&jstring(s("generalUiColorHex")), "#111927"),
            custom_background_hex: valid_hex(&jstring(s("customBackgroundColorHex")), "#06090F"),
            roundness,
            background_enabled: jbool(s("backgroundEnabled"), true),
            background_path: jstring(s("backgroundImagePath")),
        }
    }

    /// `GoldAppearancePolicy.accentName` (the getter is never blank, so only the Gold gate is left).
    fn accent_name(&self, gold: bool) -> &str {
        if gold { &self.accent_name } else { "Zest" }
    }
    fn accent_hex(&self, gold: bool) -> &str {
        if gold { &self.accent_hex } else { "#087815" }
    }
    /// `GoldAppearancePolicy.backgroundEnabled`.
    fn background_enabled(&self, gold: bool) -> bool {
        !gold || self.background_enabled
    }
    fn background_path(&self, gold: bool) -> &str {
        if gold { &self.background_path } else { "" }
    }
}

/// `Settings.validHex`: trimmed, `#` added, exactly six hex digits, upper-cased; else the fallback.
fn valid_hex(raw: &str, fallback: &str) -> String {
    if is_blank(raw) {
        return fallback.into();
    }
    let clean = crate::jjson::java_trim(raw);
    let clean = if clean.starts_with('#') { clean.to_string() } else { format!("#{clean}") };
    let ok = clean.len() == 7 && clean[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ok { clean.to_uppercase() } else { fallback.into() }
}

/// The backend base URL from settings (the launch hands the URL over; this is for the test tool).
#[cfg_attr(not(test), allow(dead_code))]
pub fn backend_base_url(settings: &Value) -> String {
    let raw = jstring(settings.get("launcherApiBaseUrl"));
    let configured = if is_blank(&raw) { "https://api.sourclient.com".to_string() } else { crate::jjson::java_trim(&raw).to_string() };
    let configured = crate::jjson::java_trim(&configured).to_string();
    if is_blank(&configured) || ["off", "none", "disabled", "-"].contains(&configured.to_lowercase().as_str()) {
        return String::new();
    }
    configured.strip_suffix('/').map(str::to_string).unwrap_or(configured)
}

// ---------------------------------------------------------------------------------------------
// The launch step

/// The `game.exports` ask: `{instance, gold, baseUrl, state: {settings, cosmetics}}` (StateStore.exportSnapshot).
pub fn handle_ask(ask: &Value) -> Result<(), String> {
    let instance = ask["instance"].as_str().filter(|s| !s.is_empty()).ok_or("no instance")?;
    let look = Look::read(&ask["state"]["settings"], &ask["state"]["cosmetics"]);
    let gold = ask["gold"].as_bool().unwrap_or(false);
    let base_url = ask["baseUrl"].as_str().unwrap_or("");
    let started = std::time::Instant::now();
    let result = export_instance(Path::new(instance), &look, gold, base_url);
    crate::slog!(
        "[exports] {}: {} in {} ms",
        Path::new(instance).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        match &result { Ok(()) => "written".to_string(), Err(e) => format!("failed ({e})") },
        started.elapsed().as_millis()
    );
    result
}

/// Everything `install` writes between "Cloaks ready" and the account roster.
pub fn export_instance(instance: &Path, look: &Look, gold: bool, base_url: &str) -> Result<(), String> {
    menu_background(instance, look, gold)?;
    theme(instance, look, gold)?;
    // LicenseService.clearFromInstance: best effort.
    let _ = std::fs::remove_file(instance.join("sourclient").join("license.sourkey"));
    backend_config(instance, base_url);
    Ok(())
}

/// `exportBackendConfig`: fail-open.
pub fn backend_config(instance: &Path, base_url: &str) {
    let dir = instance.join("sourclient");
    let _ = std::fs::create_dir_all(&dir).and_then(|_| {
        std::fs::write(
            dir.join("backend.properties"),
            format!("# Sour Client backend endpoint (written by the launcher each launch)\nbaseUrl={base_url}\n"),
        )
    });
}

// ---------------------------------------------------------------------------------------------
// MenuBackgroundExportService

pub fn menu_background(instance: &Path, look: &Look, gold: bool) -> Result<(), String> {
    let ui = instance.join("sourclient").join("ui");
    std::fs::create_dir_all(&ui).map_err(|e| e.to_string())?;
    launcher_background(&ui);
    let mut props = OMap::default();
    if !look.background_enabled(gold) {
        return export_default(&ui, &mut props);
    }
    let configured = crate::jjson::java_trim(look.background_path(gold)).to_string();
    if is_blank(&configured) {
        return export_default(&ui, &mut props);
    }
    props.put("sourcePath", java_path(&configured));
    let source = PathBuf::from(&configured);
    if !source.is_file() {
        return export_default(&ui, &mut props);
    }
    let lower = source.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if lower.ends_with(".mp4") || lower.ends_with(".webm") || lower.ends_with(".mov") {
        props.put("enabled", "true".into());
        props.put("type", "video".into());
        write_props(&ui, &props, MENU_COMMENT)?;
        let _ = std::fs::remove_file(ui.join("current-background.png"));
        return Ok(());
    }
    let bytes = std::fs::read(&source).unwrap_or_default();
    let target = ui.join("current-background.png");
    // A PNG goes through ImageIO with its samples untouched (16-bit stays 16-bit, a palette stays a
    // palette), so it is re-encoded sample for sample; anything else is decoded to 8-bit pixels.
    let png_copied = sniff(&bytes) == Some("png") && swap_in(&target, |t| reencode_png(&bytes, t)).is_ok();
    if !png_copied {
        let Some(image) = decode_like_imageio(&bytes) else {
            return export_default(&ui, &mut props);
        };
        swap_in(&target, |t| image.write_png(t))?;
    }
    props.put("enabled", "true".into());
    props.put("type", "image".into());
    props.put("currentImagePath", java_path(&target.to_string_lossy()));
    write_props(&ui, &props, MENU_COMMENT)
}

/// `exportToInstances`: the first instance the normal way, the rest a copy of its PNG and its own
/// properties (read back from the first, `currentImagePath` re-pointed). Returns how many landed.
pub fn menu_background_many(instances: &[PathBuf], look: &Look, gold: bool) -> usize {
    let mut written = 0;
    let mut master: Option<PathBuf> = None;
    for dir in instances {
        // Until one instance has produced a PNG (a video wallpaper never
        // does, and a failed one counts nothing), every instance takes the normal path.
        let Some(master) = &master else {
            if menu_background(dir, look, gold).is_ok() {
                let produced = dir.join("sourclient").join("ui").join("current-background.png");
                master = produced.is_file().then_some(produced);
                written += 1;
            }
            continue;
        };
        let result = (|| -> Result<(), String> {
            let ui = dir.join("sourclient").join("ui");
            std::fs::create_dir_all(&ui).map_err(|e| e.to_string())?;
            launcher_background(&ui);
            let target = ui.join("current-background.png");
            swap_in(&target, |t| std::fs::copy(master, t).map(|_| ()).map_err(|e| e.to_string()))?;
            let mut props = master_properties(master.parent().unwrap_or(Path::new(".")));
            props.put("currentImagePath", java_path(&target.to_string_lossy()));
            write_props(&ui, &props, MENU_COMMENT)
        })();
        if result.is_ok() {
            written += 1;
        }
    }
    written
}

const MENU_COMMENT: &str = "Sour Client menu background runtime config";

/// The launcher's own background picture (`sour-default-background.jpg`, Home's default hero) as
/// `sourclient/ui/default-background.png`, ALWAYS, beside whatever wallpaper the player picked. The 1.21.11 menus
/// draw it when the picked wallpaper cannot be read (SourMenuWallpaper), so a bad read shows one of the three
/// allowed pictures (picked / launcher's / Minecraft's) instead of 1.8.9's old panorama.
/// Decoded only when missing or when the bundled picture changed (`default-background.src` holds its stamp).
fn launcher_background(ui: &Path) {
    let target = ui.join("default-background.png");
    let marker = ui.join("default-background.src");
    let stamp = format!("{} {:016x}", DEFAULT_BACKGROUND.len(), fnv1a(DEFAULT_BACKGROUND));
    if target.is_file() && std::fs::read_to_string(&marker).ok().as_deref() == Some(stamp.as_str()) {
        return;
    }
    let Some(img) = decode_like_imageio(DEFAULT_BACKGROUND) else { return };
    if swap_in(&target, |t| img.write_png(t)).is_ok() {
        let _ = swap_in(&marker, |t| std::fs::write(t, &stamp).map_err(|e| e.to_string()));
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3))
}

fn export_default(ui: &Path, props: &mut OMap) -> Result<(), String> {
    let target = ui.join("current-background.png");
    let ok = decode_like_imageio(DEFAULT_BACKGROUND).map(|img| swap_in(&target, |t| img.write_png(t)).is_ok()).unwrap_or(false);
    if !ok {
        // clear(): only a genuinely unreadable bundled resource gets here.
        let _ = std::fs::remove_file(&target);
        props.put("enabled", "false".into());
        props.put("type", String::new());
        return write_props(ui, props, MENU_COMMENT);
    }
    props.put("sourcePath", DEFAULT_MARKER.into());
    props.put("enabled", "true".into());
    props.put("type", "image".into());
    props.put("currentImagePath", java_path(&target.to_string_lossy()));
    write_props(ui, props, MENU_COMMENT)
}

fn master_properties(master_ui: &Path) -> OMap {
    match std::fs::read(master_ui.join("menu-background.properties")) {
        Ok(bytes) => properties_load(&bytes),
        Err(_) => {
            let mut p = OMap::default();
            p.put("enabled", "true".into());
            p.put("type", "image".into());
            p
        }
    }
}

fn write_props(dir: &Path, props: &OMap, comment: &str) -> Result<(), String> {
    let name = if comment == MENU_COMMENT { "menu-background.properties" } else { "theme.properties" };
    let text = properties_store(props, comment);
    swap_in(&dir.join(name), |t| std::fs::write(t, &text).map_err(|e| e.to_string()))
}

/// Write `target` whole or not at all: into `<name>.tmp` beside it, then renamed over it. A running game re-reads
/// the wallpaper files every two seconds (1.21.11 SourMenuWallpaper.refresh), and a half-written PNG or an
/// emptied properties file read mid-write flipped its menus to the vanilla panorama.
fn swap_in(target: &Path, write: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let tmp = target.with_file_name(name);
    let result = write(&tmp).and_then(|()| std::fs::rename(&tmp, target).map_err(|e| e.to_string()));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

// ---------------------------------------------------------------------------------------------
// Theme.resolvePalette + ThemePalette

struct Palette {
    light: bool,
    background: Rgb,
    surface_alt: Rgb,
    bg_secondary: Rgb,
    bg_tertiary: Rgb,
    card_core: Rgb,
    border: Rgb,
    primary: Rgb,
    secondary: Rgb,
    tertiary: Rgb,
    text: Rgb,
    text_secondary: Rgb,
    text_muted: Rgb,
}

const fn rgb(v: u32) -> Rgb {
    (((v >> 16) & 0xFF) as i32, ((v >> 8) & 0xFF) as i32, (v & 0xFF) as i32)
}
const TOK_WARNING: Rgb = rgb(0xE6B34C);
const TOK_ERROR: Rgb = rgb(0xE5624D);

impl Palette {
    fn resolve(theme_name: &str, accent_name: &str, accent_hex: &str, ui_hex: &str, bg_hex: &str) -> Palette {
        let light = theme_name.to_lowercase().contains("light");
        let (mut bg_p, mut bg_s, mut bg_t, mut input, card_core, text, text_sec, text_muted) = if light {
            (rgb(0xE7EBF1), rgb(0xDDE2EA), rgb(0xD0D7E1), rgb(0xFFFFFF), (255, 255, 255), rgb(0x1B222C), rgb(0x586372), rgb(0x8B95A3))
        } else {
            (rgb(0x0C1017), rgb(0x131A24), rgb(0x1A2230), rgb(0x1A2230), (30, 40, 54), rgb(0xEBF0F7), rgb(0x9AA5B4), rgb(0x616B7A))
        };
        if let Some(custom) = parse_color(bg_hex) {
            bg_p = blend(bg_p, custom, 0.12);
            bg_s = blend(bg_s, blend(custom, bg_s, 0.5), 0.12);
            bg_t = blend(bg_t, blend(custom, bg_t, 0.5), 0.12);
        }
        if let Some(custom) = parse_color(ui_hex) {
            input = blend(input, custom, 0.12);
        }
        let accent = accent_primary(accent_name, accent_hex);
        Palette {
            light,
            background: bg_p,
            surface_alt: input,
            bg_secondary: bg_s,
            bg_tertiary: bg_t,
            card_core,
            border: blend(bg_p, text, 0.075),
            primary: accent,
            secondary: blend(accent, bg_t, 0.28),
            tertiary: blend(accent, text, 0.20),
            text,
            text_secondary: text_sec,
            text_muted,
        }
    }
    fn card_base(&self) -> Rgb {
        if self.light { blend(self.background, self.card_core, 0.78) } else { blend(self.background, self.bg_secondary, 0.5) }
    }
    fn tile_well(&self) -> Rgb {
        if self.light { blend(self.card_base(), self.bg_tertiary, 0.45) } else { blend(self.card_base(), self.surface_alt, 0.62) }
    }
}

fn hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}
fn splash_hex(c: Rgb) -> String {
    format!("0x{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

// ---------------------------------------------------------------------------------------------
// UiThemeExportService

pub fn theme(instance: &Path, look: &Look, gold: bool) -> Result<(), String> {
    let accent_name = look.accent_name(gold).to_string();
    let accent_hex = look.accent_hex(gold).to_string();
    let palette = Palette::resolve(&look.theme_name, &accent_name, &accent_hex, &look.general_ui_hex, &look.custom_background_hex);
    let ui = instance.join("sourclient").join("ui");
    std::fs::create_dir_all(&ui).map_err(|e| e.to_string())?;

    let mut p = OMap::default();
    p.put("themeName", look.theme_name.clone());
    p.put("accentName", accent_name);
    p.put("accentHex", accent_hex);
    p.put("generalUiColorHex", look.general_ui_hex.clone());
    p.put("customBackgroundColorHex", look.custom_background_hex.clone());
    p.put("roundness", look.roundness.to_string());
    p.put("menuFont", "Bebas Neue".into());
    let ground = palette.background;
    let panel = palette.card_base();
    let row = palette.tile_well();
    let row_hover = blend(row, palette.text, 0.06);
    let row_selected = blend(row, palette.text, if palette.light { 0.12 } else { 0.11 });
    let elevated = blend(panel, palette.text, 0.05);
    let divider = blend(ground, palette.text, if palette.light { 0.16 } else { 0.11 });
    for (k, v) in [
        ("background", ground),
        ("surface", panel),
        ("surfaceAlt", palette.surface_alt),
        ("card", row),
        ("hover", row_hover),
        ("surfaceHover", row_hover),
        ("selected", row_selected),
        ("surfaceElevated", elevated),
        ("divider", divider),
        ("border", divider),
        ("primary", palette.primary),
        ("secondary", palette.secondary),
        ("tertiary", palette.tertiary),
        ("text", palette.text),
        ("textSecondary", palette.text_secondary),
        ("textMuted", palette.text_muted),
        ("success", palette.primary),
        ("warning", TOK_WARNING),
        ("danger", TOK_ERROR),
    ] {
        p.put(k, hex(v));
    }
    if !palette.light {
        for (k, v) in [
            ("background", "#0A0A0B"),
            ("surface", "#D1111113"),
            ("surfaceAlt", "#9916161A"),
            ("card", "#B318181B"),
            ("hover", "#BF1F1F23"),
            ("surfaceHover", "#BF1F1F23"),
            ("selected", "#CC27272B"),
            ("surfaceElevated", "#D918181B"),
            ("divider", "#232326"),
            ("border", "#232326"),
            ("text", "#EDEDEF"),
            ("textSecondary", "#A1A1AA"),
            ("textMuted", "#7E7E87"),
            ("danger", "#E5624D"),
            ("warning", "#E7C46B"),
        ] {
            p.put(k, v.into());
        }
    }
    p.put("headingFont", "Bebas Neue".into());
    p.put("bodyFont", "Inter".into());
    std::fs::write(ui.join("theme.properties"), properties_store(&p, "Sour Client runtime UI theme")).map_err(|e| e.to_string())?;
    splash(instance, &palette)
}

fn splash(instance: &Path, palette: &Palette) -> Result<(), String> {
    let config = instance.join("config");
    let resources = instance.join("resources");
    let title = resources.join("assets").join("minecraft").join("textures").join("gui").join("title");
    let legacy = resources.join("textures").join("gui").join("title");
    for d in [&config, &title, &legacy] {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(resources.join("pack.mcmeta"), SPLASH_PACK_MCMETA).map_err(|e| e.to_string())?;
    let splash_path = config.join("splash.properties");
    let mut s = match std::fs::read(&splash_path) {
        Ok(bytes) if splash_path.is_file() => properties_load(&bytes),
        _ => OMap::default(),
    };
    for (k, v) in [
        ("enabled", "true"),
        ("rotate", "false"),
        ("resourcePackPath", "resources"),
        ("logoTexture", "textures/gui/title/sour-splash-logo.png"),
        ("forgeTexture", "textures/gui/title/sour-splash-forge-empty.png"),
        ("logoOffset", "0"),
        ("fontTexture", "textures/font/ascii.png"),
    ] {
        s.put(k, v.into());
    }
    s.put("background", splash_hex(palette.background));
    s.put("font", splash_hex((255, 255, 255)));
    s.put("barBackground", splash_hex(palette.surface_alt));
    s.put("barBorder", splash_hex(palette.border));
    s.put("bar", splash_hex(palette.primary));
    s.put("showMemory", "false".into());

    let logo = splash_logo(palette)?;
    let forge_empty = Image { w: 4, h: 4, rgba: vec![0; 64], alpha: true };
    for (name, img) in [("sour-splash-logo.png", &logo), ("sour-logo.png", &logo), ("sour-splash-forge-empty.png", &forge_empty)] {
        let canonical = title.join(name);
        img.write_png(&canonical)?;
        std::fs::copy(&canonical, legacy.join(name)).map_err(|e| e.to_string())?;
    }
    std::fs::write(&splash_path, properties_store(&s, "Sour Client themed Forge splash")).map_err(|e| e.to_string())
}

/// `buildSplashLogo512` with the wordmark present (it is compiled in): a 512x512 transparent ARGB, the
/// wordmark recoloured (`recolorNearWhite`) and drawn scaled to fit 252, centred, 110 px above centre.
fn splash_logo(palette: &Palette) -> Result<Image, String> {
    let mark = decode_png(WORDMARK).ok_or("wordmark unreadable")?;
    let target = if palette.light { palette.tile_well() } else { palette.text };
    // recolorNearWhite: drawImage(src, 0, 0) onto a fresh TYPE_INT_ARGB - Java2D's SrcOver - then recolour.
    let mut src = Image { w: mark.w, h: mark.h, rgba: vec![0; mark.rgba.len()], alpha: true };
    for (i, px) in mark.rgba.chunks_exact(4).enumerate() {
        let out = srcover_onto_clear(px);
        src.rgba[i * 4..i * 4 + 4].copy_from_slice(&out);
    }
    for px in src.rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let (r, g, b) = (px[0] as i32, px[1] as i32, px[2] as i32);
        let (min, max) = (r.min(g).min(b), r.max(g).max(b));
        if min >= 150 && max - min <= 45 {
            px[0] = target.0 as u8;
            px[1] = target.1 as u8;
            px[2] = target.2 as u8;
        }
    }
    let (w, h) = (512u32, 512u32);
    let max_logo = 252f64;
    let scale = (max_logo / src.w as f64).min(max_logo / src.h as f64);
    let lw = ((src.w as f64 * scale + 0.5).floor() as i64).max(1);
    let lh = ((src.h as f64 * scale + 0.5).floor() as i64).max(1);
    let lx = (w as i64 - lw) / 2;
    let ly = (h as i64 - lh) / 2 - 110;
    let mut img = Image { w, h, rgba: vec![0; (w * h * 4) as usize], alpha: true };
    let xs = nn_map(src.w, src.h, src.w as i64, lw);
    let ys = nn_map(src.w, src.h, src.h as i64, lh);
    for (dy, sy) in ys.iter().enumerate() {
        let y = ly + dy as i64;
        if y < 0 || y >= h as i64 {
            continue;
        }
        for (dx, sx) in xs.iter().enumerate() {
            let x = lx + dx as i64;
            if x < 0 || x >= w as i64 {
                continue;
            }
            let si = ((*sy as u32 * src.w + *sx as u32) * 4) as usize;
            let out = srcover_onto_clear(&src.rgba[si..si + 4]);
            let di = ((y as u32 * w + x as u32) * 4) as usize;
            img.rgba[di..di + 4].copy_from_slice(&out);
        }
    }
    Ok(img)
}

/// Java2D's nearest-neighbour source index for each destination pixel of a scale from `sn` to `dn`
/// (OpenJDK `ScaledBlit.c`, single-tile path, destination origin on a whole pixel): `shift` from the
/// source width|height, `scale = sn/dn << shift`, `inc = (int) scale`, `loc0 = ceil(0.5*scale - 0.5)`,
/// pixel i -> `(loc0 + inc*i) >> shift`. Checked against Java2D on 300 random sizes (one tiled outlier).
fn nn_map(sw: u32, sh: u32, sn: i64, dn: i64) -> Vec<i64> {
    let mut v = (sw | sh) as i32;
    let mut shift = 0;
    loop {
        v = v.wrapping_shl(1);
        if v <= 0 {
            break;
        }
        shift += 1;
    }
    let scale = (sn as f64 / dn as f64) * (1i64 << shift) as f64;
    let inc = scale as i32 as i64;
    let loc0 = (0.5 * scale - 0.5).ceil() as i32 as i64;
    (0..dn).map(|i| ((loc0 + inc * i) as i32 >> shift) as i64).collect()
}

/// `AlphaMath.c`'s tables, exactly as initAlphaTables fills them.
fn mul8(a: u32, b: u32) -> u32 {
    if a == 0 || b == 0 {
        return 0;
    }
    let inc = a * 0x010101;
    let val = inc.wrapping_add(1 << 23).wrapping_add(inc.wrapping_mul(b - 1));
    val >> 24
}
fn div8(a: u32, b: u32) -> u32 {
    // div8table[a][b]: 255 for b >= a.
    if b >= a {
        return 255;
    }
    let inc = ((0xFFu32 << 24) + a / 2) / a;
    let val = (1u32 << 23).wrapping_add(inc.wrapping_mul(b));
    val >> 24
}

/// One non-premultiplied ARGB pixel drawn SrcOver onto a fully transparent IntArgb pixel.
fn srcover_onto_clear(px: &[u8]) -> [u8; 4] {
    let a = px[3] as u32;
    if a == 0 {
        return [0, 0, 0, 0];
    }
    if a == 255 {
        return [px[0], px[1], px[2], 255];
    }
    let c = |v: u8| div8(a, mul8(a, v as u32)) as u8;
    [c(px[0]), c(px[1]), c(px[2]), a as u8]
}

// ---------------------------------------------------------------------------------------------
// Pictures

pub struct Image {
    pub(crate) w: u32,
    pub(crate) h: u32,
    pub(crate) rgba: Vec<u8>,
    /// Whether ImageIO's picture would have an alpha channel (it writes RGBA PNG then, else RGB).
    alpha: bool,
}

impl Image {
    /// `ImageIO.write(image, "PNG")` to memory: RGBA when the picture has alpha, else RGB.
    pub(crate) fn png_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let _ = self.encode_png(&mut out);
        out
    }

    fn write_png(&self, path: &Path) -> Result<(), String> {
        let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
        self.encode_png(std::io::BufWriter::new(file))
    }

    fn encode_png<W: std::io::Write>(&self, sink: W) -> Result<(), String> {
        let mut enc = png::Encoder::new(sink, self.w, self.h);
        enc.set_depth(png::BitDepth::Eight);
        let data: Vec<u8> = if self.alpha {
            enc.set_color(png::ColorType::Rgba);
            self.rgba.clone()
        } else {
            enc.set_color(png::ColorType::Rgb);
            self.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect()
        };
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&data).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())
    }
}

/// `ImageIO.write(ImageIO.read(png), "PNG")` for a PNG: the same colour type, bit depth, palette and
/// transparency, the samples as they were (de-interlaced; ancillary chunks dropped, as ImageIO drops them).
fn reencode_png(bytes: &[u8], target: &Path) -> Result<(), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::IDENTITY);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let info = reader.info();
    let file = std::fs::File::create(target).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), frame.width, frame.height);
    enc.set_color(frame.color_type);
    enc.set_depth(frame.bit_depth);
    if let Some(palette) = &info.palette {
        enc.set_palette(palette.to_vec());
    }
    if let Some(trns) = &info.trns {
        enc.set_trns(trns.to_vec());
    }
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&buf[..frame.buffer_size()]).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())
}

/// `ImageIO.read`: null for anything its readers do not take (sniffed - WIC would take more).
pub(crate) fn decode_like_imageio(bytes: &[u8]) -> Option<Image> {
    let kind = sniff(bytes)?;
    if kind == "png" {
        if let Some(img) = decode_png(bytes) {
            return Some(img);
        }
    }
    wic::decode(bytes)
}

fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if b.starts_with(&[0xFF, 0xD8]) {
        Some("jpeg")
    } else if b.starts_with(b"GIF8") {
        Some("gif")
    } else if b.starts_with(b"BM") {
        Some("bmp")
    } else if b.starts_with(&[b'I', b'I', 0x2A, 0]) || b.starts_with(&[b'M', b'M', 0, 0x2A]) {
        Some("tiff")
    } else {
        None
    }
}

/// A PNG to 8-bit RGBA (16-bit samples keep their high byte, as ImageIO's 16-to-8 reduction does when
/// the picture is drawn; the export only compares at 8 bits). `alpha` = the file has an alpha channel
/// or a tRNS chunk, which is when ImageIO's picture does.
pub(crate) fn decode_png(bytes: &[u8]) -> Option<Image> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let has_trns = reader.info().trns.is_some();
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (frame.width, frame.height);
    let data = &buf[..frame.buffer_size()];
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let alpha = match frame.color_type {
        png::ColorType::Rgba => {
            rgba.extend_from_slice(data);
            true
        }
        png::ColorType::Rgb => {
            data.chunks_exact(3).for_each(|p| rgba.extend_from_slice(&[p[0], p[1], p[2], 255]));
            has_trns
        }
        png::ColorType::GrayscaleAlpha => {
            data.chunks_exact(2).for_each(|p| rgba.extend_from_slice(&[p[0], p[0], p[0], p[1]]));
            true
        }
        png::ColorType::Grayscale => {
            data.iter().for_each(|&g| rgba.extend_from_slice(&[g, g, g, 255]));
            has_trns
        }
        png::ColorType::Indexed => return None,
    };
    Some(Image { w, h, rgba, alpha })
}

#[cfg(windows)]
mod wic {
    use super::Image;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;

    /// Frame 0 to non-premultiplied RGBA; `alpha` when the decoded format carries one.
    pub fn decode(bytes: &[u8]) -> Option<Image> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            let stream = wic.CreateStream().ok()?;
            stream.InitializeFromMemory(bytes).ok()?;
            let decoder = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let (mut w, mut h) = (0u32, 0u32);
            frame.GetSize(&mut w, &mut h).ok()?;
            let converter = wic.CreateFormatConverter().ok()?;
            converter
                .Initialize(&frame, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
                .ok()?;
            let mut rgba = vec![0u8; (w * h * 4) as usize];
            converter.CopyPixels(std::ptr::null(), w * 4, &mut rgba).ok()?;
            // RGBA is written only when some pixel is not opaque; either way the pixels are the same.
            let alpha = rgba.chunks_exact(4).any(|p| p[3] != 255);
            Some(Image { w, h, rgba, alpha })
        }
    }
}

/// Off Windows the `image` crate stands in for WIC (PNG and JPEG, the formats the exports carry).
#[cfg(not(windows))]
mod wic {
    pub fn decode(bytes: &[u8]) -> Option<super::Image> {
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        let rgba = img.into_raw();
        // RGBA is written only when some pixel is not opaque; either way the pixels are the same.
        let alpha = rgba.chunks_exact(4).any(|p| p[3] != 255);
        Some(super::Image { w, h, rgba, alpha })
    }
}

// ---------------------------------------------------------------------------------------------
// Properties.load (ISO-8859-1, LineReader + loadConvert)

pub(crate) fn properties_load(bytes: &[u8]) -> OMap {
    let text: Vec<char> = bytes.iter().map(|&b| b as char).collect();
    let mut out = OMap::default();
    let mut i = 0;
    let n = text.len();
    while i < n {
        // One logical line.
        let mut line: Vec<char> = Vec::new();
        let mut skip_ws = true;
        let mut is_comment = false;
        let mut new_line = true;
        let mut appended = false;
        loop {
            if i >= n {
                break;
            }
            let c = text[i];
            i += 1;
            if skip_ws {
                if c == ' ' || c == '\t' || c == '\x0c' {
                    continue;
                }
                if !appended && (c == '\r' || c == '\n') {
                    continue;
                }
                skip_ws = false;
                appended = false;
            }
            if new_line {
                new_line = false;
                if c == '#' || c == '!' {
                    is_comment = true;
                }
            }
            if c != '\n' && c != '\r' {
                line.push(c);
                continue;
            }
            // End of a physical line.
            if is_comment || line.is_empty() {
                is_comment = false;
                new_line = true;
                skip_ws = true;
                line.clear();
                continue;
            }
            let backslashes = line.iter().rev().take_while(|&&ch| ch == '\\').count();
            if backslashes % 2 == 1 {
                line.pop();
                skip_ws = true;
                appended = true;
                if c == '\r' && i < n && text[i] == '\n' {
                    i += 1;
                }
                continue;
            }
            break;
        }
        if is_comment || line.is_empty() {
            continue;
        }
        if line.iter().rev().take_while(|&&ch| ch == '\\').count() % 2 == 1 {
            line.pop(); // a continuation at end of file
        }
        let len = line.len();
        let mut key_len = 0;
        let mut value_start = len;
        let mut has_sep = false;
        let mut preceding_backslash = false;
        while key_len < len {
            let c = line[key_len];
            if (c == '=' || c == ':') && !preceding_backslash {
                value_start = key_len + 1;
                has_sep = true;
                break;
            } else if (c == ' ' || c == '\t' || c == '\x0c') && !preceding_backslash {
                value_start = key_len + 1;
                break;
            }
            preceding_backslash = c == '\\' && !preceding_backslash;
            key_len += 1;
        }
        while value_start < len {
            let c = line[value_start];
            if c != ' ' && c != '\t' && c != '\x0c' {
                if !has_sep && (c == '=' || c == ':') {
                    has_sep = true;
                } else {
                    break;
                }
            }
            value_start += 1;
        }
        let key = load_convert(&line[..key_len]);
        let value = load_convert(&line[value_start.min(len)..]);
        out.put(&key, value);
    }
    out
}

fn load_convert(chars: &[char]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(&e) = chars.get(i) else { break };
        i += 1;
        match e {
            'u' => {
                let hex: String = chars.iter().skip(i).take(4).collect();
                i += 4;
                if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(ch);
                }
            }
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'n' => out.push('\n'),
            'f' => out.push('\x0c'),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn alpha_tables_match_java2d() {
        // Measured from Java2D: alpha 10 over a clear pixel turns (200, 100, 7) into (204, 102, 0).
        assert_eq!(srcover_onto_clear(&[200, 100, 7, 10]), [204, 102, 0, 10]);
        assert_eq!(mul8(255, 77), 77);
        assert_eq!(div8(255, 77), 77);
    }

    #[test]
    fn nn_map_matches_java2d() {
        // Measured from Java2D (drawImage, nearest neighbour).
        assert_eq!(&nn_map(800, 703, 800, 252)[..12], &[1, 4, 7, 11, 14, 17, 20, 23, 26, 30, 33, 36]);
        assert_eq!(&nn_map(800, 703, 703, 221)[..12], &[1, 4, 7, 11, 14, 17, 20, 23, 27, 30, 33, 36]);
        assert_eq!(nn_map(10, 1, 10, 3), vec![1, 4, 8]);
        assert_eq!(nn_map(7, 1, 7, 5), vec![0, 2, 3, 4, 6]);
    }

    #[test]
    fn helpers_match_java() {
        assert_eq!(valid_hex(" abc123 ", "#000000"), "#ABC123");
        assert_eq!(valid_hex("zzz", "#06090F"), "#06090F");
        assert_eq!(backend_base_url(&json!({})), "https://api.sourclient.com");
        assert_eq!(backend_base_url(&json!({"launcherApiBaseUrl": " OFF "})), "");
        assert_eq!(backend_base_url(&json!({"launcherApiBaseUrl": "https://x.example/"})), "https://x.example");
        let p = properties_load(b"# c\n a = b\\\n   c\nk\\:x:v\\u0041\n\nempty\n!x=y\n");
        assert_eq!(p.0, vec![("a".into(), "bc".into()), ("k:x".into(), "vA".into()), ("empty".into(), String::new())]);
    }

    /// SOUR_PARITY_EXPORTS = {"cases": [{"home", "gold", "out", "many": [..]}]}; skipped when unset.
    #[test]
    fn parity_exports() {
        let Ok(cfg) = std::env::var("SOUR_PARITY_EXPORTS") else { return };
        let cfg: Value = serde_json::from_str(&cfg).unwrap();
        for case in cfg["cases"].as_array().unwrap() {
            let home = case["home"].as_str().unwrap();
            let text = std::fs::read_to_string(format!("{home}\\.sourclient\\state.json")).unwrap();
            let state: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
            let look = Look::read(&state["settings"], &state["cosmetics"]);
            let gold = case["gold"].as_bool().unwrap_or(false);
            let base = backend_base_url(&state["settings"]);
            if let Some(many) = case["many"].as_array() {
                let dirs: Vec<PathBuf> = many.iter().map(|d| PathBuf::from(d.as_str().unwrap())).collect();
                let n = menu_background_many(&dirs, &look, gold);
                std::fs::write(format!("{}\\many-count.txt", case["out"].as_str().unwrap()), n.to_string()).unwrap();
            } else {
                let out = PathBuf::from(case["out"].as_str().unwrap());
                if let Err(e) = export_instance(&out, &look, gold, &base) {
                    std::fs::write(out.join("export-error.txt"), e).unwrap();
                }
            }
        }
        println!("PARITY ok");
    }
}

#[cfg(test)]
mod swap_in_tests {
    #[test]
    fn launcher_background_written_once_and_kept() {
        let ui = std::env::temp_dir().join(format!("sour-defbg-{}", std::process::id()));
        std::fs::create_dir_all(&ui).unwrap();
        super::launcher_background(&ui);
        let png = ui.join("default-background.png");
        let bytes = std::fs::read(&png).unwrap();
        assert_eq!(&bytes[..4], &[0x89u8, b'P', b'N', b'G']);
        let first = std::fs::metadata(&png).unwrap().modified().unwrap();
        super::launcher_background(&ui); // stamp matches: not rewritten
        assert_eq!(std::fs::metadata(&png).unwrap().modified().unwrap(), first);
        std::fs::write(ui.join("default-background.src"), "old").unwrap(); // a different bundled picture
        super::launcher_background(&ui);
        assert_ne!(std::fs::read_to_string(ui.join("default-background.src")).unwrap(), "old");
        let _ = std::fs::remove_dir_all(&ui);
    }

    #[test]
    fn writes_whole_and_leaves_no_temp() {
        let dir = std::env::temp_dir().join(format!("sour-swap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("menu-background.properties");
        std::fs::write(&target, "old").unwrap();
        super::swap_in(&target, |t| std::fs::write(t, "new").map_err(|e| e.to_string())).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "new");
        // A failed write keeps the old file and cleans its temp.
        assert!(super::swap_in(&target, |t| {
            std::fs::write(t, "half").unwrap();
            Err("boom".into())
        })
        .is_err());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "new");
        assert!(!dir.join("menu-background.properties.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
