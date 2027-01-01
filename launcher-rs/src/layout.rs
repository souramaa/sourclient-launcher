//! The other client's layout: which mods it had on, where its HUD elements sat and the mod settings
//! Sour has an equivalent for, read from Lunar's `mods.json` or a Badlion mod-profile zip. Written into
//! the new instance as `config/sourclient-migration.properties`, which the GAME applies and retires on
//! its next launch (`imports.rs` writes the file).

use crate::appearance::{java_double, parse_java_double};
use crate::jjson::{self, java_blank, java_eq_ignore_case, java_round, java_trim, jmax, jmin, win_path_cmp, J};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Elem {
    pub id: String,
    pub enabled: Option<bool>,
    pub anchor: Option<String>,
    pub fx: Option<f64>,
    pub fy: Option<f64>,
    pub px: Option<i32>,
    pub py: Option<i32>,
    /// Scaled-pixel nudges added after a fraction is resolved. Used where the
    /// source stores a widget's CENTRE and the Sour widget's own size is only known in GUI pixels (the
    /// scoreboard). An older game jar ignores them and lands a few pixels off.
    pub dx: Option<i32>,
    pub dy: Option<i32>,
}

impl Elem {
    fn state(id: &str, enabled: Option<bool>) -> Elem {
        Elem { id: id.into(), enabled, ..Default::default() }
    }
    pub fn has_placement(&self) -> bool {
        self.anchor.is_some() && (self.fx.is_some() || self.px.is_some()) && (self.fy.is_some() || self.py.is_some())
    }
    fn merge(&self, other: &Elem) -> Elem {
        let state = match (self.enabled, other.enabled) {
            (None, o) => o,
            (s, None) => s,
            (Some(a), Some(b)) => Some(a || b),
        };
        let from = if self.has_placement() || !other.has_placement() { self } else { other };
        Elem { id: self.id.clone(), enabled: state, ..from.clone() }
    }
}

/// A `LinkedHashMap<String, String>`: `put` keeps an existing key's position.
#[derive(Clone, Debug, Default)]
pub struct OMap(pub Vec<(String, String)>);

impl OMap {
    pub fn put(&mut self, k: &str, v: String) {
        match self.0.iter_mut().find(|(key, _)| key == k) {
            Some(slot) => slot.1 = v,
            None => self.0.push((k.to_string(), v)),
        }
    }
    fn put_if_absent(&mut self, k: &str, v: String) {
        if !self.0.iter().any(|(key, _)| key == k) {
            self.0.push((k.to_string(), v));
        }
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Debug)]
pub struct Layout {
    pub elements: Vec<Elem>,
    pub skipped: Vec<String>,
    pub settings: OMap,
    pub gui_scale: i32,
    pub source_profile: String,
}

impl Layout {
    pub fn new() -> Layout {
        Layout { elements: vec![], skipped: vec![], settings: OMap::default(), gui_scale: -1, source_profile: String::new() }
    }
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty() && self.settings.is_empty()
    }
}

/// One mod per Sour module, in first-insertion order.
#[derive(Default)]
struct ByModule(Vec<Elem>);

impl ByModule {
    fn fold(&mut self, e: Elem) {
        match self.0.iter_mut().find(|x| x.id == e.id) {
            Some(existing) => *existing = existing.merge(&e),
            None => self.0.push(e),
        }
    }
    fn put(&mut self, e: Elem) {
        match self.0.iter_mut().find(|x| x.id == e.id) {
            Some(existing) => *existing = e,
            None => self.0.push(e),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The alias tables (MOD_ID_MAP / BOX_ID_MAP). Later rows win, as `map.put` does.

const MOD_ROWS: &[(&str, &[&str])] = &[
    ("fps", &["showfps", "fps"]),
    ("cps", &["showcps", "cps"]),
    ("ping", &["showping", "ping"]),
    ("coordinates", &["coordinates"]),
    ("clock", &["clock", "timedisplay", "showtimeicon"]),
    ("memory", &["memory", "memorydisplay"]),
    ("direction", &["direction", "directionhud", "showdirection"]),
    ("keystrokes", &["keystrokes", "keystroke"]),
    ("speed", &["speedometer"]),
    ("tps", &["tps", "showtps"]),
    ("server_address", &["serveraddress"]),
    ("item_counter", &["itemcounter", "itemtracker"]),
    ("bedwars_resources", &["bedwarsdisplay", "bedwarsdisplaymod", "hypixelbedwars"]),
    ("hypixel_session", &["hypixelutils", "hypixelmod"]),
    ("reach_display", &["reach", "reachdisplay"]),
    ("armor_status", &["armorstatus"]),
    ("potion_status", &["potionstatus", "potioneffects"]),
    ("combo_counter", &["combo", "combocounter"]),
    ("stopwatch", &["stopwatch"]),
    ("scoreboard", &["scoreboard"]),
    ("tab_overlay", &["tab", "tablist", "playerlist"]),
    ("level_head", &["levelhead"]),
    ("name_tags", &["nametag", "nametags", "nametagmod"]),
    ("titles", &["titles"]),
    ("build_limits", &["heightlimitblockoverlay", "heightoverlay"]),
    ("tnt_timer", &["tnttime", "tnttimer", "tntcountdown"]),
    ("toggle_movement", &["togglesneak", "togglesprint"]),
    ("animations_17", &["animations", "onesevenvisuals", "onesevenanimations"]),
    ("crosshair", &["crosshair"]),
    ("hitboxes", &["hitbox", "hitboxes"]),
    ("hit_color", &["hitcolor"]),
    ("block_overlay", &["blockoverlay", "blockoutline"]),
    ("camera", &["zoom", "freecam", "freelook", "perspective", "snaplook"]),
    ("fov_changer", &["fov", "fovchanger"]),
    ("raw_input", &["mouse", "rawinput"]),
    ("fullbright", &["fullbright", "saturation", "colorsaturation", "lighting"]),
    ("bossbar_controls", &["bossbar"]),
    ("gui_blur", &["menublur", "inventoryblur", "guimod"]),
    ("motion_blur", &["motionblur"]),
    ("time_changer", &["timechanger"]),
    ("chat_cleaner", &["chat", "chatmod"]),
    ("auto_gg", &["autogg"]),
    ("auto_tip", &["autotip"]),
    ("auto_text", &["autotext", "autotextactions", "autotexthotkey"]),
    ("nick_hider", &["nickhider"]),
    ("waypoints", &["waypoints"]),
    ("chunk_borders", &["chunkborders"]),
    ("item_transforms", &["itemsize", "itemcustomizer"]),
    ("item_physics", &["itemphysic", "itemphysics"]),
    ("item_tooltips", &["scrollabletooltips"]),
    ("particles", &["particles", "particlechanger"]),
    ("mlg_cobweb", &["mlgcobweb"]),
    ("quick_play", &["quickplay"]),
    ("weather_changer", &["weatherchanger", "weather"]),
    ("build_limits", &["heightlimit"]),
    ("skin_layers_3d", &["3dskins", "skinlayers3d", "3dskinlayers", "skins3d"]),
    ("pack_display", &["packdisplay", "resourcepackdisplay"]),
    ("glint_colour", &["glintcolorizer", "enchantglint"]),
    ("sky_fog", &["fog"]),
    ("item_cooldowns", &["cooldowns"]),
    ("attack_cooldown", &["attackindicator"]),
    ("tier_tagger", &["tiertagger"]),
];

const BOX_ROWS: &[(&str, &[&str])] = &[
    ("fps", &["fps"]),
    ("cps", &["cps"]),
    ("ping", &["ping"]),
    ("coordinates", &["coordinates"]),
    ("clock", &["clock"]),
    ("memory", &["memory"]),
    ("tps", &["tps"]),
    ("direction", &["direction"]),
    ("keystrokes", &["keystrokes"]),
    ("speed", &["speedometer"]),
    ("server_address", &["serveraddress"]),
    ("item_counter", &["itemcounter"]),
    ("bedwars_resources", &["bedwarsdisplay"]),
    ("reach_display", &["reach", "reachdisplay"]),
    ("armor_status", &["armorstatus", "helmet"]),
    ("potion_status", &["potionstatus"]),
    ("combo_counter", &["combo", "combocounter"]),
    ("stopwatch", &["stopwatch"]),
    ("scoreboard", &["scoreboard"]),
    ("build_limits", &["heightoverlay"]),
    ("toggle_status", &["togglesprint", "togglesneak"]),
    ("chat_cleaner", &["chat"]),
];

fn lookup(rows: &'static [(&'static str, &'static [&'static str])], alias: &str) -> Option<&'static str> {
    rows.iter().rev().find(|(_, aliases)| aliases.contains(&alias)).map(|(id, _)| *id)
}
fn mod_id(raw: &str) -> Option<&'static str> {
    lookup(MOD_ROWS, &normalize_id(raw))
}

const HUD_MODULES: &[&str] = &[
    "fps", "cps", "ping", "coordinates", "build_limits", "clock", "memory", "direction",
    "keystrokes", "speed", "tps", "server_address", "session_info", "item_counter",
    "bedwars_resources", "hypixel_session", "reach_display", "armor_status", "inventory",
    "potion_status", "toggle_status", "combo_counter", "stopwatch", "chat_cleaner",
    "titles", "titles_subtitle", "scoreboard", "pack_display",
];
const OWN_STYLE: &[&str] = &["keystrokes", "titles", "titles_subtitle", "chat_cleaner"];
const LUNAR_PANEL_BY_DEFAULT: &[&str] = &[
    "fps", "cps", "ping", "clock", "memory", "combo_counter", "reach_display", "server_address", "stopwatch", "coordinates",
];
const LUNAR_PANEL_COLOUR: &str = "#6F000000";

fn hud(id: &str) -> bool {
    HUD_MODULES.contains(&id)
}

/// Letters and digits only, lower-cased.
fn normalize_id(raw: &str) -> String {
    raw.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn lwjgl_key(name: &str) -> Option<i32> {
    let n = name.strip_prefix("KEY_")?;
    let rows: [(&str, i32); 3] = [("QWERTYUIOP", 16), ("ASDFGHJKL", 30), ("ZXCVBNM", 44)];
    if n.chars().count() == 1 {
        let c = n.chars().next()?;
        for (row, base) in rows {
            if let Some(i) = row.find(c) {
                return Some(base + i as i32);
            }
        }
        if let Some(d) = c.to_digit(10) {
            return Some(if d == 0 { 11 } else { 1 + d as i32 });
        }
    }
    if let Some(f) = n.strip_prefix('F').and_then(|f| f.parse::<i32>().ok()).filter(|_| !n[1..].starts_with(['+', '-', '0'])) {
        return match f {
            1..=10 => Some(58 + f),
            11 => Some(87),
            12 => Some(88),
            _ => None,
        };
    }
    Some(match n {
        "LSHIFT" => 42,
        "RSHIFT" => 54,
        "LCONTROL" => 29,
        "RCONTROL" => 157,
        "LMENU" => 56,
        "RMENU" => 184,
        "TAB" => 15,
        "CAPITAL" => 58,
        "SPACE" => 57,
        "GRAVE" => 41,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// Small helpers

/// `unwrap`: `{"value": x}` (exactly one key) reads as x.
fn unwrap(raw: Option<&J>) -> Option<&J> {
    match raw {
        Some(r @ J::Map(m)) if m.len() == 1 && r.contains_key("value") => r.get("value"),
        other => other,
    }
}
fn option<'a>(options: &[&'a J], key: &str) -> Option<&'a J> {
    options.iter().find_map(|o| o.get(key))
}
fn obool(options: &[&J], key: &str) -> Option<bool> {
    unwrap(option(options, key)).and_then(J::bool)
}
fn onumber(options: &[&J], key: &str) -> Option<f64> {
    match unwrap(option(options, key))? {
        J::Long(_) | J::Double(_) => unwrap(option(options, key))?.num().filter(|d| !d.is_nan()),
        J::Str(s) => parse_java_double(s),
        _ => None,
    }
}
fn lunar_colour(raw: Option<&J>) -> Option<String> {
    raw.and_then(|c| c.get("value")).and_then(J::int_value).map(|argb| format!("#{:08X}", argb as u32))
}
fn hud_scale(scale: Option<f64>) -> Option<String> {
    let s = scale?;
    if s <= 0.0 {
        return None;
    }
    Some(java_double((jmax(0.5, jmin(2.0, s)) * 10.0).round_ties_even() / 10.0))
}
fn whole(v: Option<f64>, min: i64, max: i64) -> Option<String> {
    v.map(|v| java_round(v).clamp(min, max).to_string())
}
fn clamped(v: Option<f64>, min: f64, max: f64) -> Option<String> {
    v.map(|v| java_double(jmax(min, jmin(max, v))))
}
fn absent(out: &mut OMap, key: &str, v: Option<String>) {
    if let Some(v) = v {
        out.put_if_absent(key, v);
    }
}
fn absent_bool(out: &mut OMap, key: &str, v: Option<bool>) {
    absent(out, key, v.map(|b| b.to_string()));
}
fn put_bool(out: &mut OMap, key: &str, v: Option<bool>) {
    if let Some(b) = v {
        out.put(key, b.to_string());
    }
}
fn put_number(out: &mut OMap, key: &str, v: Option<f64>) {
    if let Some(v) = v {
        let r = v.round_ties_even();
        out.put(key, if v == r { (r as i64).to_string() } else { java_double(v) });
    }
}
fn not(v: Option<bool>) -> Option<bool> {
    v.map(|b| !b)
}
fn mbool(m: &J, key: &str) -> Option<bool> {
    unwrap(m.get(key)).and_then(J::bool)
}
fn mnumber(m: &J, key: &str) -> Option<f64> {
    unwrap(m.get(key)).and_then(J::num).filter(|d| !d.is_nan())
}
fn scaled(v: Option<f64>, factor: f64, min: f64, max: f64) -> Option<f64> {
    v.map(|v| jmax(min, jmin(max, v * factor)).round_ties_even())
}
fn to_double(v: Option<&J>) -> f64 {
    v.and_then(J::num).unwrap_or(0.0)
}
fn clamp_fraction(v: f64) -> f64 {
    if v.is_nan() || v < 0.0 {
        0.0
    } else {
        jmin(v, 1.0)
    }
}
fn colour_enabled(raw: Option<&J>) -> Option<bool> {
    raw.filter(|r| r.is_map()).and_then(|r| r.get("enabled")).and_then(J::bool)
}
fn rgba(colour: &J) -> Option<String> {
    let c = colour.get("color").filter(|c| c.is_map())?;
    if let Some(mode) = colour.get("mode").and_then(J::str) {
        if !java_eq_ignore_case(mode, "STATIC") {
            return None;
        }
    }
    let ch = |k: &str| c.get(k).and_then(J::int_value).map(|v| v & 0xFF);
    let (r, g, b, a) = (ch("red")?, ch("green")?, ch("blue")?, ch("alpha")?);
    Some(format!("#{a:02X}{r:02X}{g:02X}{b:02X}"))
}
fn badlion_colour(raw: Option<&J>) -> Option<String> {
    raw.filter(|r| r.is_map()).and_then(rgba)
}
fn enabled_badlion_colour(raw: Option<&J>) -> Option<String> {
    if colour_enabled(raw) == Some(true) { badlion_colour(raw) } else { None }
}
fn put_colour(out: &mut OMap, key: &str, raw: Option<&J>) -> bool {
    let Some(colour) = raw.filter(|r| r.is_map()) else { return false };
    if colour.get("enabled").and_then(J::bool) != Some(true) {
        return false;
    }
    match rgba(colour) {
        Some(hex) => {
            out.put(key, hex);
            true
        }
        None => false,
    }
}
fn badlion_flag(raw: Option<&J>) -> Option<bool> {
    raw.filter(|r| r.is_map()).and_then(|r| r.get("value")).and_then(J::bool)
}
fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// Modified time in ms, 0 when unreadable.
pub fn mtime(p: &Path) -> i64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .map(|t| match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_millis() as i64,
            Err(e) => -(e.duration().as_millis() as i64),
        })
        .unwrap_or(0)
}

pub fn read_text(p: &Path) -> Result<String, String> {
    std::fs::read(p).map(|b| jjson::decode(&b)).map_err(|e| io_error(p, &e))
}

/// A short error text for this I/O failure (`java.io.IOException: ...` style).
pub fn io_error(p: &Path, e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => format!("java.nio.file.NoSuchFileException: {}", p.display()),
        std::io::ErrorKind::PermissionDenied => format!("java.nio.file.AccessDeniedException: {}", p.display()),
        _ => format!("java.io.IOException: {e}"),
    }
}

/// Files listed in directory order, None when the folder cannot be listed.
fn list(dir: &Path) -> Option<Vec<PathBuf>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).ok()? {
        out.push(e.ok()?.path());
    }
    Some(out)
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The highest by `key`, keeping the FIRST on a tie.
fn max_by<T, K: PartialOrd>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> K) -> Option<T> {
    let mut best: Option<(T, K)> = None;
    for item in items {
        let k = key(&item);
        if best.as_ref().is_none_or(|(_, bk)| k > *bk) {
            best = Some((item, k));
        }
    }
    best.map(|(t, _)| t)
}

// ---------------------------------------------------------------------------------------------
// Entry points

pub struct SourceProfile {
    pub id: String,
    pub label: String,
    pub active: bool,
}

fn source_profile(id: String, label: String, active: bool) -> SourceProfile {
    let label = if java_blank(&label) { id.clone() } else { label };
    SourceProfile { id, label, active }
}

pub fn list_profiles(client: &str, root: &Path, home: &Path) -> Vec<SourceProfile> {
    let mut out = Vec::new();
    let name = lower(client);
    if name.contains("lunar") {
        list_lunar_profiles(root, home, &mut out);
    } else if name.contains("badlion") {
        list_badlion_profiles(root, &mut out);
    }
    out.sort_by_key(|p| if p.active { 0 } else { 1 });
    out
}

fn list_lunar_profiles(root: &Path, home: &Path, out: &mut Vec<SourceProfile>) {
    let Some(game) = lunar_game_settings_dir(root, home) else { return };
    let mut seen: Vec<String> = Vec::new();
    let manager = game.join("profile_manager.json");
    if manager.is_file() {
        if let Ok(J::List(entries)) = read_text(&manager).and_then(|t| jjson::parse(&t)) {
            for row in &entries {
                let Some(folder) = row.get("name").and_then(J::str) else { continue };
                if row.is_map() && !java_blank(folder) && game.join(folder).join("mods.json").is_file()
                    && !seen.iter().any(|s| s == folder)
                {
                    seen.push(folder.to_string());
                    let label = row.get("displayName").and_then(J::str).unwrap_or(folder);
                    out.push(source_profile(folder.into(), label.into(), row.get("active") == Some(&J::Bool(true))));
                }
            }
        }
    }
    if !out.is_empty() {
        return;
    }
    if let Some(entries) = list(&game) {
        let mut folders: Vec<String> =
            entries.iter().filter(|p| p.is_dir() && p.join("mods.json").is_file()).map(|p| file_name(p)).collect();
        folders.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        for f in folders {
            out.push(source_profile(f.clone(), f, false));
        }
    }
}

fn zips_in(profiles: &Path) -> Option<Vec<PathBuf>> {
    Some(list(profiles)?.into_iter().filter(|p| p.is_file() && lower(&file_name(p)).ends_with(".zip")).collect())
}

fn sorted_paths(mut v: Vec<PathBuf>) -> Vec<PathBuf> {
    v.sort_by(|a, b| win_path_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
    v
}

fn list_badlion_profiles(root: &Path, out: &mut Vec<SourceProfile>) {
    let profiles = root.join("BLClient-Mod-Profiles");
    if !profiles.is_dir() {
        return;
    }
    let active = badlion_active_profile_name(root);
    let mut seen: Vec<String> = Vec::new();
    let Some(zips) = zips_in(&profiles) else { return };
    for zip in sorted_paths(zips) {
        let Some(name) = badlion_profile_name(&zip) else { continue };
        if seen.contains(&lower(&name)) {
            continue;
        }
        seen.push(lower(&name));
        let is_active = match &active {
            Some(a) => java_eq_ignore_case(a, &name),
            None => badlion_profile_is_active(&zip),
        };
        out.push(source_profile(name.clone(), name, is_active));
    }
}

/// Never fails - a reader that fails becomes a skipped line.
pub fn read_layout(client: &str, root: &Path, profile: &str, home: &Path) -> Layout {
    let mut result = Layout::new();
    let name = lower(client);
    let wanted = if java_blank(profile) { None } else { Some(profile) };
    let read = if name.contains("lunar") {
        read_lunar(root, &mut result, wanted, home)
    } else if name.contains("badlion") {
        read_badlion(root, &mut result, wanted)
    } else if name.contains("dawn") || name.contains("feather") {
        // `profile` here is Dawn's LAUNCHER profile id; the mod settings profile is the one current.profile names
        read_dawn(root, &mut result, None)
    } else if name.contains("oneclient") {
        read_oneclient(root, &mut result)
    } else {
        result.skipped.push(format!("{client} does not store a HUD layout we can read"));
        Ok(())
    };
    if let Err(t) = read {
        result.skipped.push(format!("HUD layout — could not read {client} settings ({t})"));
    }
    result
}

// ---------------------------------------------------------------------------------------------
// Dawn (Feather's successor; Feather writes the same files)
//
// `<game folder>/feather/configuration/current.profile` names the profile, `profiles/<name>.json` holds it:
// one object per mod, keyed by Dawn's mod id, that stores ONLY what the player changed, every value a string:
//   "toggleSprint": { "**ArbitraryData**": {}, "enabled": "false" }
//   "fps":          { "**ArbitraryData**": {}, "hudAnchor": "top_center", "hudRelativeY": "176.0" }
// So an untouched mod says nothing, and its Dawn default is not known here: only explicit on/off states come
// across. Positions are NOT carried yet - one real sample (a top_center anchor, Y only) is not enough to know
// the unit or how a centre anchor maps to Sour's four corners.

fn read_dawn(root: &Path, result: &mut Layout, wanted: Option<&str>) -> Result<(), String> {
    let conf = root.join("feather").join("configuration");
    let profiles = conf.join("profiles");
    if !profiles.is_dir() {
        result.skipped.push("HUD layout — no Dawn mod settings found for this profile".into());
        return Ok(());
    }
    let current = || read_text(&conf.join("current.profile")).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let name = wanted.map(str::to_string).or_else(current).unwrap_or_else(|| "default".into());
    let file = profiles.join(format!("{name}.json"));
    if !file.is_file() {
        result.skipped.push(format!("HUD layout — Dawn profile \"{name}\" not found"));
        return Ok(());
    }
    result.source_profile = name;
    let top = jjson::parse(&read_text(&file)?)?;
    let mut by = ByModule::default();
    let mut moved = Vec::new();
    for (dawn_id, m) in top.entries().into_iter().flatten() {
        if dawn_id.starts_with("**") {
            continue;
        }
        let Some(sour) = mod_id(dawn_id) else { continue };
        let enabled = match m.get("enabled") {
            Some(J::Bool(b)) => Some(*b),
            Some(J::Str(s)) if s.eq_ignore_ascii_case("true") => Some(true),
            Some(J::Str(s)) if s.eq_ignore_ascii_case("false") => Some(false),
            _ => None,
        };
        if m.get("hudAnchor").is_some() || m.get("hudRelativeX").is_some() || m.get("hudRelativeY").is_some() {
            moved.push(dawn_id.clone());
        }
        if enabled.is_some() {
            by.fold(Elem::state(sour, enabled));
        }
    }
    result.elements.extend(by.0);
    if !moved.is_empty() {
        result.skipped.push(format!("HUD positions from Dawn are not carried yet ({})", moved.join(", ")));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// OneClient
//
// One game folder for every version. `config/huds/*.json` holds one file per HUD element on the screen (an element the
// player does not have has no file), `config/<mod>.json` one file per mod. An element hangs off a ninth of the screen
// (`section`): `relativeX/Y` are GUI pixels from that ninth's edge, or from the middle of the screen, to a point on the
// element, and that point is the matching edge or middle unless a snap edge or growth anchor names another.

/// {HUD class, our module, a typical width and height for the points that are not our own corner}
const ONECLIENT_HUDS: &[(&str, &str, f64, f64)] = &[
    ("evergreenhud.client.hud.FpsHud", "fps", 50.0, 18.0),
    ("evergreenhud.client.hud.CpsHud", "cps", 50.0, 18.0),
    ("evergreenhud.client.hud.PingHud", "ping", 60.0, 18.0),
    ("evergreenhud.client.hud.PositionHud", "coordinates", 80.0, 40.0),
    ("evergreenhud.client.hud.clock.DigitalClockHud", "clock", 60.0, 18.0),
    ("evergreenhud.client.hud.MemoryHud", "memory", 80.0, 18.0),
    ("evergreenhud.client.hud.FacingHud", "direction", 60.0, 18.0),
    ("evergreenhud.client.hud.direction.DirectionHud", "compass", 180.0, 24.0),
    ("evergreenhud.client.hud.keystrokes.KeystrokesHud", "keystrokes", 70.0, 90.0),
    ("evergreenhud.client.hud.mouse.MouseStrokesHud", "mouse_strokes", 60.0, 60.0),
    ("evergreenhud.client.hud.SpeedHud", "speed", 70.0, 18.0),
    ("evergreenhud.client.hud.TpsHud", "tps", 50.0, 18.0),
    ("evergreenhud.client.hud.ServerAddressHud", "server_address", 100.0, 18.0),
    ("evergreenhud.client.hud.ItemCounterHud", "item_counter", 40.0, 20.0),
    ("evergreenhud.client.hud.ReachHud", "reach_display", 70.0, 18.0),
    ("evergreenhud.client.hud.ArmorHud", "armor_status", 50.0, 80.0),
    ("evergreenhud.client.hud.InventoryHud", "inventory", 170.0, 62.0),
    ("evergreenhud.client.hud.potion.PotionEffectsHud", "potion_status", 100.0, 60.0),
    ("evergreenhud.client.hud.ComboHud", "combo_counter", 60.0, 18.0),
    ("evergreenhud.client.hud.ResourcePackHud", "pack_display", 120.0, 34.0),
    ("evergreenhud.client.hud.BlockAboveHud", "block_above", 60.0, 18.0),
    ("evergreenhud.client.hud.SaturationHud", "saturation", 70.0, 18.0),
    ("evergreenhud.client.hud.PlayTimeHud", "play_time", 90.0, 18.0),
    ("evergreenhud.client.hud.media.MediaHud", "spotify", 160.0, 50.0),
    ("vanillahud.hud.ScoreboardHud", "scoreboard", 100.0, SCOREBOARD_TYPICAL_HEIGHT as f64),
];

/// 0 = the element's left / top edge, 0.5 = its middle, 1 = its right / bottom edge. The two axes are read alike.
fn oneclient_part(name: &str, low: &str, high: &str) -> f64 {
    if name.contains(low) {
        0.0
    } else if name.contains(high) {
        1.0
    } else {
        0.5
    }
}

/// One axis: {far corner?, fraction of the screen, pixels from that corner or nudge after the fraction}.
fn oneclient_axis(section: f64, relative: f64, point: f64, size: f64) -> (bool, Option<f64>, i32) {
    let px = |v: f64| java_round(v) as i32;
    if section == 0.5 {
        // from the middle of the screen: keep the edge the point is on, so the element grows the same way
        return if point == 1.0 { (true, Some(0.5), px(-relative)) } else { (false, Some(0.5), px(relative - point * size)) };
    }
    let into = if section == 1.0 { 1.0 - point } else { point };
    (section == 1.0, None, px(jmax(0.0, relative - into * size)))
}

fn oneclient_colour(raw: Option<&J>) -> Option<String> {
    if let Some(argb) = raw.and_then(J::int_value) {
        return Some(format!("#{:08X}", argb as u32));
    }
    let Some(J::List(c)) = raw?.get("value") else { return None };
    let ch = |i: usize| c.get(i).and_then(J::int_value).map(|v| v & 0xFF);
    Some(format!("#{:02X}{:02X}{:02X}{:02X}", ch(3)?, ch(0)?, ch(1)?, ch(2)?))
}

fn read_oneclient(root: &Path, result: &mut Layout) -> Result<(), String> {
    let config = root.join("config");
    let huds = config.join("huds");
    let mut by = ByModule::default();
    let mut unread = Vec::new();
    let files: Vec<PathBuf> = sorted_paths(list(&huds).unwrap_or_default()).into_iter().filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    for file in &files {
        let Ok(h) = read_text(file).and_then(|t| jjson::parse(&t)) else {
            unread.push(file_name(file)); // one broken file is not the whole layout
            continue;
        };
        let class = h.get("hudClass").and_then(J::str).unwrap_or("");
        let Some((_, sour, w, hh)) = ONECLIENT_HUDS.iter().find(|(c, ..)| class.ends_with(c)) else { continue };
        if by.0.iter().any(|e| e.id == *sour) {
            continue; // a second copy of the same element: we have one of each
        }
        let word = |key: &str| h.get(key).and_then(|v| v.get("value")).and_then(J::str).unwrap_or("").to_string();
        let on = h.get("hidden").and_then(J::bool).map(|hidden| !hidden).or(Some(true));
        let mut e = Elem::state(sour, on);
        let section = word("section");
        if let (false, Some(rx), Some(ry)) = (section.is_empty(), h.get("relativeX").and_then(J::num), h.get("relativeY").and_then(J::num)) {
            let scale = h.get("customScale").and_then(J::num).filter(|s| *s > 0.0).unwrap_or(1.0);
            let (sx, sy) = (oneclient_part(&section, "Left", "Right"), oneclient_part(&section, "Top", "Bottom"));
            let grow = word("growthAnchor");
            let point = |snap: &str, low: &str, high: &str, own: f64| match word(snap).as_str() {
                "Start" => 0.0,
                "Center" => 0.5,
                "End" => 1.0,
                _ if grow.is_empty() || grow == "Auto" => own,
                _ => oneclient_part(&grow, low, high),
            };
            let (right, fx, x) = oneclient_axis(sx, rx, point("snapEdgeX", "Left", "Right", sx), w * scale);
            let (bottom, fy, y) = oneclient_axis(sy, ry, point("snapEdgeY", "Top", "Bottom", sy), hh * scale);
            e.anchor = Some(format!("{}_{}", if bottom { "BOTTOM" } else { "TOP" }, if right { "RIGHT" } else { "LEFT" }));
            (e.fx, e.px, e.dx) = if fx.is_some() { (fx, None, Some(x)) } else { (None, Some(x), None) };
            (e.fy, e.py, e.dy) = if fy.is_some() { (fy, None, Some(y)) } else { (None, Some(y), None) };
        }
        by.fold(e);
        if on == Some(true) && class.contains("evergreenhud") && !OWN_STYLE.contains(sour) {
            let out = &mut result.settings;
            let background = h.get("showBackground").and_then(J::bool);
            put_bool(out, &format!("{sour}.background"), background);
            if background == Some(true) {
                absent(out, &format!("{sour}.background_color"), oneclient_colour(h.get("bgColor")));
                if let Some(r) = h.get("bgRadius").and_then(J::num) {
                    put_bool(out, &format!("{sour}.rounded_box"), Some(r > 0.0));
                    absent(out, &format!("{sour}.box_corner_radius"), whole(Some(r).filter(|r| *r > 0.0), 1, 14));
                }
            }
            put_bool(out, &format!("{sour}.border"), h.get("borderEnabled").and_then(J::bool));
            absent(out, &format!("{sour}.border_color"), oneclient_colour(h.get("borderColor")));
            let text = oneclient_colour(h.get("textColor"));
            absent(out, &format!("{sour}.text_color"), text.clone());
            absent(out, &format!("{sour}.label_color"), text);
            put_bool(out, &format!("{sour}.brackets"), h.get("brackets").and_then(J::bool));
            absent(out, &format!("{sour}.scale"), hud_scale(h.get("customScale").and_then(J::num)));
        }
    }
    // An element that is not on their screen has no file, so ours is off too - but only where its HUD mod has run.
    if read_text(&config.join("hud-registry.json")).is_ok_and(|t| t.contains("evergreenhud")) {
        for (class, sour, ..) in ONECLIENT_HUDS {
            if class.starts_with("evergreenhud") && !by.0.iter().any(|e| e.id == *sour) {
                by.fold(Elem::state(sour, Some(false)));
            }
        }
    }
    let mut mod_file = |name: &str| -> Option<J> {
        let file = config.join(format!("{name}.json"));
        if !file.is_file() {
            return None;
        }
        let read = read_text(&file).and_then(|t| jjson::parse(&t));
        if read.is_err() {
            unread.push(format!("{name}.json"));
        }
        read.ok()
    };
    let out = &mut result.settings;
    let flag = |m: &J, key: &str| m.get(key).and_then(J::bool);
    let num = |m: &J, key: &str| m.get(key).and_then(J::num);
    for (file, key, sour) in [
        ("fullbright", "enable", "fullbright"),
        ("polyblur", "isEnabled", "motion_blur"),
        ("polyweather", "isEnabled", "weather_changer"),
        ("skinlayers", "enabled", "skin_layers_3d"),
        ("polyhitbox", "enabled", "hitboxes"),
    ] {
        if let Some(on) = mod_file(file).and_then(|m| flag(&m, key)) {
            by.fold(Elem::state(sour, Some(on)));
        }
    }
    if let Some(m) = mod_file("polytime") {
        let on = flag(&m, "isEnabled");
        by.fold(Elem::state("time_changer", on));
        if let Some(hour) = num(&m, "time").filter(|_| on == Some(true) && flag(&m, "isIrlTime") != Some(true)) {
            out.put("time_changer.mode", "custom".into());
            out.put("time_changer.custom_ticks", (java_round(hour * 1000.0) + 18000).rem_euclid(24000).to_string()); // 6:00 is tick 0
        }
    }
    if let Some(m) = mod_file("polysprint") {
        let on = flag(&m, "isEnabled") == Some(true);
        let (sprint, sneak) = (on && flag(&m, "toggleSprint") == Some(true), on && flag(&m, "toggleSneak") == Some(true));
        by.fold(Elem::state("toggle_movement", Some(sprint || sneak)));
        if sprint || sneak {
            put_bool(out, "toggle_movement.sprint", Some(sprint));
            put_bool(out, "toggle_movement.sneak", Some(sneak));
        }
    }
    if let Some(m) = mod_file("nametag") {
        let on = flag(&m, "isEnabled");
        by.fold(Elem::state("name_tags", on));
        if on == Some(true) {
            put_bool(out, "name_tags.show_in_f5", flag(&m, "isShowOwnNametag"));
            put_bool(out, "name_tags.background", flag(&m, "background"));
            absent(out, "name_tags.background_color", oneclient_colour(m.get("backgroundColor")));
            put_bool(out, "name_tags.text_color_override", flag(&m, "overrideTextColor"));
            absent(out, "name_tags.text_color", oneclient_colour(m.get("textColor")));
            let radius = if flag(&m, "rounded") == Some(true) { num(&m, "cornerRadius") } else { Some(0.0) };
            absent(out, "name_tags.rounding", whole(radius, 0, 5));
            absent(out, "name_tags.scale", hud_scale(num(&m, "scale")));
        }
    }
    if let Some(m) = mod_file("damagetint") {
        let on = flag(&m, "enabled");
        by.fold(Elem::state("hit_color", on));
        if on == Some(true) {
            absent(out, "hit_color.color", oneclient_colour(m.get("colorV2")));
        }
    }
    if let Some(m) = mod_file("chatting").filter(|m| flag(m, "modEnabled") != Some(false)) {
        put_bool(out, "chat_cleaner.smooth_chat", flag(&m, "smoothChat"));
        absent(out, "chat_cleaner.smooth_chat_ms", whole(num(&m, "smoothChatMs"), 40, 400));
        put_bool(out, "chat_cleaner.chat_heads", flag(&m, "showChatHeads"));
        put_bool(out, "chat_cleaner.chat_tabs", flag(&m, "chatTabs"));
        put_bool(out, "chat_cleaner.rounded_box", flag(&m, "roundedChatCorners"));
    }
    if let Some(m) = mod_file("overflowparticles").filter(|m| flag(m, "modEnabled") == Some(true)) {
        let size = m.get("minecraft:crit").and_then(|c| num(c, "size"));
        absent(out, "particles.crit_scale", clamped(size.filter(|s| *s != 1.0), 0.5, 2.5));
    }
    result.elements.extend(by.0);
    if !unread.is_empty() {
        result.skipped.push(format!("OneClient settings that could not be read: {}", unread.join(", ")));
    }
    if result.elements.is_empty() {
        result.skipped.push("HUD layout — no OneClient HUD or mod settings found".into());
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Lunar

fn lunar_game_settings_dir(root: &Path, home: &Path) -> Option<PathBuf> {
    for dir in root.ancestors() {
        let game = dir.join("settings").join("game");
        if game.is_dir() {
            return Some(game);
        }
    }
    let fallback = home.join(".lunarclient").join("settings").join("game");
    fallback.is_dir().then_some(fallback)
}

fn lunar_active_profile_name(game: &Path) -> Option<String> {
    let manager = game.join("profile_manager.json");
    if !manager.is_file() {
        return None;
    }
    let J::List(entries) = read_text(&manager).and_then(|t| jjson::parse(&t)).ok()? else { return None };
    entries.iter().find_map(|row| {
        let name = row.get("name").and_then(J::str)?;
        (row.get("active") == Some(&J::Bool(true)) && !java_blank(name)).then(|| name.to_string())
    })
}

fn newest_mods_in(game: &Path) -> Option<PathBuf> {
    if !game.is_dir() {
        return None;
    }
    let mods = list(game)?.into_iter().filter(|p| p.is_dir()).map(|p| p.join("mods.json")).filter(|p| p.is_file());
    max_by(mods, |p| mtime(p))
}

fn mods_for_active_profile(game: &Path, result: &mut Layout) -> Option<PathBuf> {
    if !game.is_dir() {
        return None;
    }
    if let Some(active) = lunar_active_profile_name(game) {
        let mods = game.join(&active).join("mods.json");
        if mods.is_file() {
            result.source_profile = active;
            return Some(mods);
        }
    }
    let newest = newest_mods_in(game);
    if let Some(n) = &newest {
        if result.source_profile.is_empty() {
            result.source_profile = n.parent().map(file_name).unwrap_or_else(|| "null".into());
        }
    }
    newest
}

fn lunar_settings_mods(root: &Path, result: &mut Layout, home: &Path) -> Option<PathBuf> {
    for dir in root.ancestors() {
        if let Some(found) = mods_for_active_profile(&dir.join("settings").join("game"), result) {
            return Some(found);
        }
    }
    mods_for_active_profile(&home.join(".lunarclient").join("settings").join("game"), result)
}

fn lunar_anchor(position: &str) -> Option<String> {
    if position.is_empty() {
        return None;
    }
    let right = position.contains("right");
    let bottom = position.starts_with("bottom");
    Some(format!("{}{}", if bottom { "BOTTOM_" } else { "TOP_" }, if right { "RIGHT" } else { "LEFT" }))
}

fn lunar_placement_holder(m: &J) -> Option<&J> {
    if m.get("position").and_then(J::str).is_some() {
        return Some(m);
    }
    m.entries()?.iter().map(|(_, v)| v).find(|v| v.is_map() && v.get("position").and_then(J::str).is_some())
}

/// Lunar's armour status can be split: each piece (`ARMORSTATUS_HELMET_CHILD`, `..._BOOTS_CHILD`, the
/// protection line) carries its OWN screen position and the mod itself has none. Sour draws the set as one
/// widget, so it goes where the pieces are: the corner most of them use, and the smallest offset from that
/// corner on each axis - the piece nearest the corner is the widget's edge. Taking the first child (as every
/// other mod does) put it wherever the protection line happened to be. Keystrokes is NOT this shape: its
/// children are key cells laid out inside the group, so it keeps the first-child rule.
fn lunar_split_pieces(m: &J) -> Option<(String, f64, f64)> {
    let mut pieces: Vec<(String, f64, f64)> = Vec::new();
    for (key, v) in m.entries()? {
        if !key.ends_with("_CHILD") || !v.is_map() {
            continue;
        }
        let Some(pos) = v.get("position").and_then(J::str) else { continue };
        let pos = lower(pos);
        if pos.contains("center") || pos.starts_with("middle") {
            continue;
        }
        pieces.push((pos, to_double(v.get("x")).abs(), to_double(v.get("y")).abs()));
    }
    let corner = max_by(pieces.iter().map(|p| p.0.clone()), |c| pieces.iter().filter(|p| &p.0 == c).count())?;
    let same: Vec<&(String, f64, f64)> = pieces.iter().filter(|p| p.0 == corner).collect();
    let x = same.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let y = same.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    Some((corner, x, y))
}

/// About how tall Sour's scoreboard is in GUI pixels with a typical server sidebar (title + 12 rows at
/// `SCOREBOARD_ROW_PITCH` 10, default padding). Only used to turn a CENTRE height into the top-edge offset
/// Sour stores; the real board grows from there.
const SCOREBOARD_TYPICAL_HEIGHT: i32 = 140;

/// Vanilla's sidebar spot - flush right, centred on the screen's height - which is where Lunar and Badlion
/// leave an unmoved scoreboard.
fn place_vanilla_scoreboard(e: &mut Elem) {
    e.anchor = Some("TOP_RIGHT".into());
    e.fx = Some(0.0);
    e.fy = Some(0.5);
    e.px = None;
    e.py = None;
    e.dy = Some(-SCOREBOARD_TYPICAL_HEIGHT / 2);
}

fn read_lunar(root: &Path, result: &mut Layout, wanted: Option<&str>, home: &Path) -> Result<(), String> {
    let mut mods: Option<PathBuf> = None;
    if let Some(w) = wanted {
        let picked = lunar_game_settings_dir(root, home).map(|g| g.join(w).join("mods.json"));
        match picked {
            Some(p) if p.is_file() => {
                mods = Some(p);
                result.source_profile = w.to_string();
            }
            _ => {
                result.skipped.push(format!("HUD layout — Lunar profile \"{w}\" has no mods.json"));
                return Ok(());
            }
        }
    }
    if mods.is_none() {
        mods = lunar_settings_mods(root, result, home);
    }
    let mods = mods.unwrap_or_else(|| root.join("mods.json"));
    if !mods.is_file() {
        result.skipped.push("HUD layout — no Lunar mods.json found for the active profile".into());
        return Ok(());
    }
    let parsed = jjson::parse(&read_text(&mods)?)?;
    let Some(top) = parsed.entries() else {
        result.skipped.push("HUD layout — Lunar mods.json was not in the expected shape".into());
        return Ok(());
    };
    let mut by = ByModule::default();
    for (lunar_id, m) in top {
        if lunar_id == "version" || !m.is_map() {
            continue;
        }
        let Some(sour) = mod_id(lunar_id) else { continue };
        let norm = normalize_id(lunar_id);
        let mut enabled = m.get("enabled").and_then(J::bool);
        if norm == "lighting" {
            if let Some(l) = m.get("options").filter(|o| o.is_map()) {
                if unwrap(l.get("fullBright")) == Some(&J::Bool(false)) {
                    enabled = Some(false);
                }
            }
        }
        read_lunar_settings(&norm, sour, m, enabled, &mut by, &mut result.settings);
        if sour == "armor_status" && m.get("position").and_then(J::str).is_none() {
            if let Some((pos, x, y)) = lunar_split_pieces(m) {
                let anchor = lunar_anchor(&pos);
                let (px, py) = (Some(java_round(x) as i32), Some(java_round(y) as i32));
                by.fold(Elem { id: sour.into(), enabled, anchor, px, py, ..Default::default() });
                continue;
            }
        }
        let placed = if hud(sour) { lunar_placement_holder(m) } else { None };
        let Some(placed) = placed else {
            by.fold(Elem::state(sour, enabled));
            continue;
        };
        let position = placed.get("position").and_then(J::str).map(lower).unwrap_or_default();
        let Some(anchor) = lunar_anchor(&position) else {
            by.fold(Elem::state(sour, enabled));
            continue;
        };
        let mut px = Some(java_round(to_double(placed.get("x")).abs()) as i32);
        let mut py = Some(java_round(to_double(placed.get("y")).abs()) as i32);
        let fx = (position.contains("center") && !position.starts_with("middle")).then_some(0.5);
        let fy = position.starts_with("middle").then_some(0.5);
        if fx.is_some() {
            px = None;
        }
        if fy.is_some() {
            py = None;
        }
        by.fold(Elem { id: sour.into(), enabled, anchor: Some(anchor), fx, fy, px, py, ..Default::default() });
    }
    // Lunar never writes a position for a widget the player did not move, and its unmoved scoreboard is
    // vanilla's: right edge, middle height. Sour's own default is the top-right corner, so without this an
    // untouched scoreboard "moved" on import.
    if let Some(sb) = by.0.iter_mut().find(|e| e.id == "scoreboard" && !e.has_placement()) {
        place_vanilla_scoreboard(sb);
    }
    result.elements.extend(by.0);
    if result.elements.is_empty() {
        result.skipped.push("HUD layout — Lunar mods.json had nothing SourClient has an equivalent for".into());
    }
    Ok(())
}

fn read_lunar_settings(lunar_id: &str, sour: &str, m: &J, enabled: Option<bool>, by: &mut ByModule, out: &mut OMap) {
    if enabled != Some(true) {
        return;
    }
    let mut options: Vec<&J> = Vec::new();
    if let Some(own) = m.get("options").filter(|o| o.is_map()) {
        options.push(own);
    }
    for (_, child) in m.entries().into_iter().flatten() {
        if child.is_map() {
            if let Some(co) = child.get("options").filter(|o| o.is_map()) {
                options.push(co);
            }
        }
    }
    let o = &options[..];
    if lunar_id == "hypixelmod" {
        if let Some(on) = option(o, "autoGG").and_then(J::bool) {
            by.fold(Elem::state("auto_gg", Some(on)));
        }
        if let Some(on) = option(o, "levelHead").and_then(J::bool) {
            by.fold(Elem::state("level_head", Some(on)));
        }
        return;
    }
    if lunar_id == "blockoutline" {
        absent_bool(out, "block_overlay.show_outline", obool(o, "blockOutline"));
        absent_bool(out, "block_overlay.show_fill", obool(o, "blockOverlay"));
        absent(out, "block_overlay.color", lunar_colour(option(o, "blockOutlineColor")));
        absent(out, "block_overlay.fill_color", lunar_colour(option(o, "blockOverlayColor")));
        if let Some(w) = onumber(o, "blockOutlineWidth") {
            absent(out, "block_overlay.line_width", Some(java_double(jmax(1.0, jmin(15.0, w)))));
        }
        return;
    }
    read_lunar_mod_settings(lunar_id, m, o, out);
    if !hud(sour) || OWN_STYLE.contains(&sour) {
        return;
    }
    let mut background = obool(o, "background");
    if background.is_none() && LUNAR_PANEL_BY_DEFAULT.contains(&sour) {
        background = Some(true);
    }
    absent_bool(out, &format!("{sour}.background"), background);
    if background == Some(true) {
        absent(out, &format!("{sour}.rounded_box"), Some("false".into()));
        let fill = lunar_colour(option(o, "backgroundColor"));
        let fill = fill.or_else(|| LUNAR_PANEL_BY_DEFAULT.contains(&sour).then(|| LUNAR_PANEL_COLOUR.to_string()));
        absent(out, &format!("{sour}.background_color"), fill);
    }
    absent_bool(out, &format!("{sour}.border"), obool(o, "border"));
    absent(out, &format!("{sour}.border_color"), lunar_colour(option(o, "borderColor")));
    let text = lunar_colour(option(o, "textColor"));
    absent(out, &format!("{sour}.text_color"), text.clone());
    absent(out, &format!("{sour}.label_color"), text);
    absent_bool(out, &format!("{sour}.text_shadow"), obool(o, "textShadow"));
    absent_bool(out, &format!("{sour}.brackets"), obool(o, "brackets"));
    absent(out, &format!("{sour}.scale"), hud_scale(onumber(o, "scale")));
}

fn absent_key(out: &mut OMap, key: &str, raw: Option<&J>) {
    let Some(name) = unwrap(raw).and_then(J::str) else { return };
    let wanted = java_trim(name).to_uppercase();
    let code = if wanted == "KEY_NONE" { Some(-1) } else { lwjgl_key(&wanted) };
    if let Some(c) = code {
        out.put_if_absent(key, c.to_string());
    }
}

fn child_bool(m: &J, child: &str, key: &str) -> Option<bool> {
    let co = m.get(child).filter(|c| c.is_map())?.get("options").filter(|c| c.is_map())?;
    unwrap(co.get(key)).and_then(J::bool)
}

fn read_lunar_mod_settings(lunar_id: &str, m: &J, o: &[&J], out: &mut OMap) {
    match lunar_id {
        "zoom" => {
            absent_key(out, "camera.zoom_key", option(o, "zoomKeybind"));
            absent_bool(out, "camera.smooth", obool(o, "smoothZoom"));
            if obool(o, "scrollZoom") == Some(false) {
                absent(out, "camera.scroll_step", Some("0".into()));
            }
        }
        "waypoints" => {
            absent_key(out, "waypoints.add_key", option(o, "addWaypoint"));
            absent_key(out, "waypoints.visibility_key", option(o, "toggleWaypoints"));
        }
        "togglesneak" => {
            absent_bool(out, "toggle_movement.sprint", obool(o, "toggleSprint"));
            absent_bool(out, "toggle_movement.sneak", obool(o, "toggleSneak"));
        }
        "crosshair" => read_lunar_crosshair(m, o, out),
        "hitbox" => {
            absent_bool(out, "hitboxes.players_enabled", obool(o, "hitboxPlayerShow"));
            absent_bool(out, "hitboxes.hostile_mobs_enabled", obool(o, "hitboxMonsterShow"));
            absent_bool(out, "hitboxes.passive_mobs_enabled", obool(o, "hitboxAnimalShow"));
            absent_bool(out, "hitboxes.dropped_items_enabled", obool(o, "hitboxItemShow"));
            absent_bool(out, "hitboxes.projectiles_enabled", obool(o, "hitboxProjectileShow"));
            absent(out, "hitboxes.players_color", lunar_colour(option(o, "hitboxPlayerColor")));
            absent(out, "hitboxes.hostile_mobs_color", lunar_colour(option(o, "hitboxMonsterColor")));
            absent(out, "hitboxes.passive_mobs_color", lunar_colour(option(o, "hitboxAnimalColor")));
            absent(out, "hitboxes.line_width", clamped(onumber(o, "hitboxLineWidth"), 1.0, 4.0));
        }
        "hitcolor" => absent(out, "hit_color.color", lunar_colour(option(o, "hitColor"))),
        "fov" => {
            absent(out, "fov_changer.fov", whole(onumber(o, "defaultFov"), 30, 120));
            absent(out, "fov_changer.sprint_fov_to", whole(onumber(o, "sprintingFOV"), 30, 150));
            absent(out, "fov_changer.speed_fov_to", whole(onumber(o, "speedFOV"), 30, 150));
            absent(out, "fov_changer.slowness_fov_to", whole(onumber(o, "slownessFOV"), 10, 150));
            absent(out, "fov_changer.flying_fov_to", whole(onumber(o, "flyingFov"), 30, 150));
        }
        "motionblur" => {
            let amount = onumber(&[m], "options").or_else(|| onumber(o, "amount"));
            if let Some(a) = amount {
                absent(out, "motion_blur.strength", whole(Some(a * 10.0), 10, 95));
            }
        }
        "scoreboard" => absent_bool(out, "scoreboard.hide_numbers", not(obool(o, "numbers"))),
        "nametag" => {
            absent_bool(out, "name_tags.text_shadow", obool(o, "nametagShadow"));
            if let Some(op) = onumber(o, "nametagBackgroundOpacity") {
                absent(out, "name_tags.background", Some((op > 0.0).to_string()));
                if op > 0.0 {
                    let a = java_round(jmax(0.0, jmin(1.0, op)) * 255.0) as i32;
                    absent(out, "name_tags.background_color", Some(format!("#{:02X}000000", a as u32)));
                }
            }
        }
        "chat" => {
            if let Some(op) = onumber(o, "chatBackgroundOpacity") {
                absent(out, "chat_cleaner.background", Some((op > 0.0).to_string()));
            }
            absent_bool(out, "chat_cleaner.filter_repeats", obool(o, "stackMessages"));
        }
        "cps" => {
            absent_bool(out, "cps.right", obool(o, "rightClick"));
            absent_bool(out, "cps.show_labels", obool(o, "showCPSText"));
        }
        "coordinates" => {
            if let Some(layout) = unwrap(option(o, "mode")).and_then(J::str) {
                absent(out, "coordinates.multiline", Some(java_eq_ignore_case("vertical", layout).to_string()));
            }
            absent_bool(out, "coordinates.show_facing", obool(o, "showDirection"));
        }
        "particlechanger" => {
            absent_bool(out, "particles.hide_block_break", child_bool(m, "PARTICLE_CHANGER_BLOCK_CHILD", "hideParticle"));
            absent_bool(out, "particles.hide_explosion_particles", child_bool(m, "PARTICLE_CHANGER_EXPLOSION_CHILD", "hideParticle"));
            absent_bool(out, "particles.hide_sharpness_particles", child_bool(m, "PARTICLE_CHANGER_SHARPNESS_CHILD", "hideParticle"));
            absent_bool(out, "particles.hide_smoke_particles", child_bool(m, "PARTICLE_CHANGER_SMOKE_CHILD", "hideParticle"));
        }
        "keystrokes" => {
            absent(out, "keystrokes.idle_color", lunar_colour(option(o, "backgroundColor")));
            absent(out, "keystrokes.press_color", lunar_colour(option(o, "backgroundPressedColor")));
            absent(out, "keystrokes.text_color", lunar_colour(option(o, "textColor")));
            absent(out, "keystrokes.press_text_color", lunar_colour(option(o, "textPressedColor")));
            absent(out, "keystrokes.border_color", lunar_colour(option(o, "borderColor")));
            if let Some(b) = onumber(o, "borderThickness") {
                absent(out, "keystrokes.border", Some((b > 0.0).to_string()));
            }
            absent_bool(out, "keystrokes.mouse", obool(o, "keyStrokesClicks"));
            absent_bool(out, "keystrokes.space", obool(o, "keyStrokesSpacebar"));
            absent(out, "keystrokes.scale", hud_scale(onumber(o, "scale")));
            absent(out, "keystrokes.corner_radius", Some("0".into()));
        }
        _ => {}
    }
}

fn read_lunar_crosshair(m: &J, o: &[&J], out: &mut OMap) {
    absent_bool(out, "crosshair.outline", obool(o, "crosshairOutline"));
    absent(out, "crosshair.gap", whole(onumber(o, "crosshairGap"), 0, 12));
    absent(out, "crosshair.length", whole(onumber(o, "crosshairSize"), 1, 16));
    absent(out, "crosshair.thickness", whole(onumber(o, "crosshairWidth"), 1, 5));
    absent(out, "crosshair.color", lunar_colour(option(o, "crosshairColor")));
    let mut shape = m.get("CROSSHAIR_NORMAL").filter(|n| n.is_map()).and_then(|n| n.get("customCrosshair"));
    if shape.and_then(J::str).is_none() {
        shape = m.get("custom_crosshair");
    }
    if let Some(pixels) = shape.and_then(J::str).and_then(lunar_crosshair_pixels) {
        let (grid, cells) = pixels.split_once('|').unwrap_or((&pixels, ""));
        out.put_if_absent("crosshair.mode", "custom".into());
        out.put_if_absent("crosshair.custom_grid", grid.into());
        out.put_if_absent("crosshair.custom_pixels", cells.into());
        out.put_if_absent("crosshair.custom_name", "Lunar".into());
    }
}

/// Lunar's `LCCH-<n>-<base64 bitmap>` custom crosshair, as Sour's `grid|x:y,...` cells.
pub fn lunar_crosshair_pixels(code: &str) -> Option<String> {
    use base64::engine::{general_purpose::GeneralPurpose, DecodePaddingMode, GeneralPurposeConfig};
    use base64::Engine;
    let parts: Vec<&str> = java_trim(code).splitn(3, '-').collect();
    if parts.len() != 3 || parts[0] != "LCCH" {
        return None;
    }
    let n: i32 = parts[1].parse().ok()?;
    // Basic base64: padding optional, unused trailing bits ignored.
    let engine = GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent).with_decode_allow_trailing_bits(true),
    );
    let bits = engine.decode(parts[2]).ok()?;
    if !(1..=48).contains(&n) || (bits.len() as i64) * 8 < (n as i64) * (n as i64) {
        return None;
    }
    let grid = if n <= 16 { 16 } else if n <= 32 { 32 } else { 48 };
    let offset = grid / 2 - 1 - (n - 1) / 2;
    let mut cells = String::new();
    for i in 0..n * n {
        if (bits[(i / 8) as usize] >> (i % 8)) & 1 != 0 {
            if !cells.is_empty() {
                cells.push(',');
            }
            cells.push_str(&format!("{}:{}", offset + i % n, offset + i / n));
        }
    }
    (!cells.is_empty()).then(|| format!("{grid}|{cells}"))
}

// ---------------------------------------------------------------------------------------------
// Badlion

fn zip_entry(zip: &Path, name: &str) -> Result<Option<Vec<u8>>, String> {
    use std::io::Read;
    let file = std::fs::File::open(zip).map_err(|e| io_error(zip, &e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("java.util.zip.ZipException: {e}"))?;
    let mut entry = match archive.by_name(name) {
        Ok(e) => e,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(format!("java.util.zip.ZipException: {e}")),
    };
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).map_err(|e| format!("java.util.zip.ZipException: {e}"))?;
    Ok(Some(bytes))
}

fn badlion_info(zip: &Path) -> Option<J> {
    let bytes = zip_entry(zip, "info.json").ok()??;
    jjson::parse(&jjson::decode(&bytes)).ok()
}
fn badlion_profile_name(zip: &Path) -> Option<String> {
    badlion_info(zip)?.get("name").and_then(J::str).map(String::from)
}
fn badlion_profile_is_active(zip: &Path) -> bool {
    badlion_info(zip).is_some_and(|i| i.get("active") == Some(&J::Bool(true)))
}
fn badlion_active_profile_name(mc: &Path) -> Option<String> {
    let settings = mc.join("badlion_settings.json");
    if !settings.is_file() {
        return None;
    }
    let top = read_text(&settings).and_then(|t| jjson::parse(&t)).ok()?;
    let name = top.get("activeProfile").and_then(J::str)?;
    (!java_blank(name)).then(|| name.to_string())
}

fn badlion_gui_scale(zip: &Path) -> i32 {
    let Some(scale) = badlion_info(zip).and_then(|i| i.get("guiScale").and_then(J::str).map(String::from)) else {
        return -1;
    };
    match java_trim(&scale).to_uppercase().as_str() {
        "AUTO" => 0,
        "SMALL" => 1,
        "NORMAL" => 2,
        "LARGE" => 3,
        _ => -1,
    }
}

fn badlion_profile_zip(mc: &Path, profiles: &Path, result: &mut Layout) -> Option<PathBuf> {
    if !profiles.is_dir() {
        return None;
    }
    let active = badlion_active_profile_name(mc);
    let zips = zips_in(profiles)?;
    let mut self_declared: Option<&PathBuf> = None;
    for zip in &zips {
        let Some(name) = badlion_profile_name(zip) else { continue };
        if active.as_deref().is_some_and(|a| java_eq_ignore_case(a, &name)) {
            result.source_profile = name;
            return Some(zip.clone());
        }
        if self_declared.is_none() && badlion_profile_is_active(zip) {
            self_declared = Some(zip);
        }
    }
    if let Some(z) = self_declared {
        result.source_profile = badlion_profile_name(z).unwrap_or_else(|| "null".into());
        return Some(z.clone());
    }
    let fallback = max_by(zips.iter(), |p| (file_name(p).contains("1.8") as i32, mtime(p)))?.clone();
    result.source_profile = badlion_profile_name(&fallback).unwrap_or_else(|| file_name(&fallback));
    Some(fallback)
}

fn badlion_zip_named(profiles: &Path, wanted: &str) -> Option<PathBuf> {
    if !profiles.is_dir() {
        return None;
    }
    sorted_paths(zips_in(profiles)?)
        .into_iter()
        .find(|p| java_eq_ignore_case(wanted, &badlion_profile_name(p).unwrap_or_else(|| "null".into())))
}

/// Where on a box Badlion's `xPosition`/`yPosition` point, from its `quadrant`:
/// the LEFT/TOP edge for a LEFT/TOP quadrant, the RIGHT/BOTTOM edge for RIGHT/BOTTOM, and the CENTRE for
/// CENTER/MIDDLE - a fresh 1.21 profile has the scoreboard at `MIDDLE_RIGHT 1.0, 0.5` and the boss bar at
/// `TOP_CENTER 0.5, 0.0`. Returns (fraction of the box's width, of its height) to step back to its top-left.
/// None without a quadrant: the old reading (the edge nearest the point's side of the screen).
fn badlion_quadrant(q: Option<&str>) -> Option<(f64, f64)> {
    let q = q?.trim().to_uppercase();
    let (v, h) = q.split_once('_')?;
    let hy = match v {
        "TOP" => 0.0,
        "MIDDLE" | "CENTER" => 0.5,
        "BOTTOM" => 1.0,
        _ => return None,
    };
    let hx = match h {
        "LEFT" => 0.0,
        "CENTER" | "MIDDLE" => 0.5,
        "RIGHT" => 1.0,
        _ => return None,
    };
    Some((hx, hy))
}

/// The box's size as a fraction of the screen it was recorded on, 0 when Badlion did not say.
fn badlion_size(b: &J, size: &str, screen: &str) -> f64 {
    let (Some(s), Some(n)) = (b.get(size).and_then(J::num), b.get(screen).and_then(J::num)) else { return 0.0 };
    if s.is_nan() || n.is_nan() || s <= 0.0 || n <= 0.0 { 0.0 } else { jmin(1.0, s / n) }
}

fn read_badlion_boxes(top: &J) -> ByModule {
    let mut out = ByModule::default();
    let Some(J::List(boxes)) = top.get("boxes") else { return out };
    for b in boxes {
        let Some(identifier) = b.get("identifier").and_then(J::str) else { continue };
        let Some(sour) = lookup(BOX_ROWS, &normalize_id(identifier)).filter(|s| hud(s)) else { continue };
        let (x, y) = (to_double(b.get("xPosition")), to_double(b.get("yPosition")));
        if x.is_nan() || y.is_nan() || b.get("xPosition").and_then(J::num).is_none() || b.get("yPosition").and_then(J::num).is_none() {
            continue;
        }
        let scoreboard = sour == "scoreboard";
        let w = badlion_size(b, "width", "screenWidth");
        // The scoreboard's box is a fixed 200x200 stand-in in every profile (it is sized to the live board),
        // so its height says nothing: its centre is used with Sour's own typical height instead (`dy`).
        let h = if scoreboard { 0.0 } else { badlion_size(b, "height", "screenHeight") };
        let quadrant = badlion_quadrant(b.get("quadrant").and_then(J::str));
        let (hx, hy) = quadrant.unwrap_or((if x > 0.5 { 1.0 } else { 0.0 }, if y > 0.5 { 1.0 } else { 0.0 }));
        let (left, topy) = (x - w * hx, y - h * hy);
        let (right, bottom) = (left + w / 2.0 > 0.5, topy + h / 2.0 > 0.5);
        let anchor = format!("{}{}", if bottom { "BOTTOM_" } else { "TOP_" }, if right { "RIGHT" } else { "LEFT" });
        let fx = clamp_fraction(if right { 1.0 - (left + w) } else { left });
        let fy = clamp_fraction(if bottom { 1.0 - (topy + h) } else { topy });
        let dy = (scoreboard && hy == 0.5).then_some(-SCOREBOARD_TYPICAL_HEIGHT / 2);
        out.put(Elem { id: sour.into(), enabled: None, anchor: Some(anchor), fx: Some(fx), fy: Some(fy), dy, ..Default::default() });
    }
    out
}

fn read_badlion(root: &Path, result: &mut Layout, wanted: Option<&str>) -> Result<(), String> {
    let profiles = root.join("BLClient-Mod-Profiles");
    let chosen = match wanted {
        None => badlion_profile_zip(root, &profiles, result),
        Some(w) => badlion_zip_named(&profiles, w),
    };
    if let Some(w) = wanted {
        if chosen.is_none() {
            result.skipped.push(format!("HUD layout — Badlion profile \"{w}\" was not found"));
            return Ok(());
        }
        result.source_profile = w.to_string();
    }
    let Some(chosen) = chosen else {
        result.skipped.push("HUD layout — no Badlion mod profile found under BLClient-Mod-Profiles".into());
        return Ok(());
    };
    let Some(bytes) = zip_entry(&chosen, "data.json")? else {
        result.skipped.push(format!("HUD layout — Badlion profile {} has no data.json", file_name(&chosen)));
        return Ok(());
    };
    let parsed = jjson::parse(&jjson::decode(&bytes))?;
    let Some(entries) = parsed.entries() else {
        result.skipped.push("HUD layout — Badlion data.json was not in the expected shape".into());
        return Ok(());
    };
    let placements = read_badlion_boxes(&parsed);
    let no_placements = placements.0.is_empty();
    let mut by = placements;
    let mut no_equivalent: Vec<&str> = Vec::new();
    for (key, m) in entries {
        if !m.is_map() {
            continue;
        }
        let Some(enabled) = m.get("enabled").and_then(J::bool) else { continue };
        match mod_id(key) {
            None => {
                if enabled {
                    no_equivalent.push(key);
                }
            }
            Some(sour) => by.fold(Elem::state(sour, Some(enabled))),
        }
    }
    // A profile that never recorded a scoreboard box still shows it in Badlion's default spot (vanilla's).
    if let Some(sb) = by.0.iter_mut().find(|e| e.id == "scoreboard" && !e.has_placement()) {
        place_vanilla_scoreboard(sb);
    }
    result.elements.extend(by.0);
    read_badlion_settings(&parsed, &mut result.settings);
    result.gui_scale = badlion_gui_scale(&chosen);
    if !no_equivalent.is_empty() {
        result.skipped.push(format!(
            "No SourClient equivalent for these Badlion mods, so they were left out: {}",
            no_equivalent.join(", ")
        ));
    }
    if result.elements.is_empty() {
        result.skipped.push("HUD layout — Badlion profile had nothing SourClient has an equivalent for".into());
    } else if no_placements {
        result.skipped.push(
            "HUD positions — this Badlion profile has none recorded, so only which mods were on came across. Place them in the HUD editor."
                .into(),
        );
    }
    Ok(())
}

fn badlion_style<'a>(own: &'a J, global: Option<&'a J>, key: &str) -> Option<&'a J> {
    let global_v = global.and_then(|g| g.get(key));
    let mine = own.get(key);
    if let Some(o) = mine {
        if o.is_map() && o.get("set") == Some(&J::Bool(false)) && global_v.is_some() {
            return global_v;
        }
    }
    mine.or(global_v)
}

fn read_badlion_hud_style(top: &J, out: &mut OMap) {
    let default_mode = top.get("defaultModMode").and_then(J::str).unwrap_or("GRAPHICS");
    let global_graphic = top.get("graphicModeSettings").filter(|g| g.is_map());
    let global_text = top.get("textModeSettings").filter(|g| g.is_map());
    for (key, m) in top.entries().into_iter().flatten() {
        if !m.is_map() || m.get("enabled") != Some(&J::Bool(true)) {
            continue;
        }
        let Some(sour) = mod_id(key).filter(|s| hud(s) && !OWN_STYLE.contains(s)) else { continue };
        let mode = m.get("selectedRenderMode").and_then(J::str).unwrap_or(default_mode);
        if java_eq_ignore_case("TEXT", mode) {
            let Some(own) = m.get("textModeSettings").filter(|o| o.is_map()) else { continue };
            absent(out, &format!("{sour}.background"), Some("false".into()));
            absent(out, &format!("{sour}.text_color"), badlion_colour(badlion_style(own, global_text, "valueColor")));
            absent(out, &format!("{sour}.label_color"), badlion_colour(badlion_style(own, global_text, "prefixColor")));
            absent_bool(out, &format!("{sour}.text_shadow"), badlion_flag(badlion_style(own, global_text, "textShadow")));
            continue;
        }
        let Some(own) = m.get("graphicModeSettings").filter(|o| o.is_map()) else { continue };
        let g = global_graphic;
        let fill = badlion_style(own, g, "backgroundColor");
        absent_bool(out, &format!("{sour}.background"), colour_enabled(fill));
        absent(out, &format!("{sour}.background_color"), badlion_colour(fill));
        let border = badlion_style(own, g, "backgroundBorderColor");
        absent_bool(out, &format!("{sour}.border"), colour_enabled(border));
        absent(out, &format!("{sour}.border_color"), badlion_colour(border));
        let text = badlion_colour(badlion_style(own, g, "textColor"));
        absent(out, &format!("{sour}.text_color"), text.clone());
        absent(out, &format!("{sour}.label_color"), text);
        absent_bool(out, &format!("{sour}.brackets"), colour_enabled(badlion_style(own, g, "brackets")));
        absent_bool(out, &format!("{sour}.text_shadow"), badlion_flag(badlion_style(own, g, "textShadow")));
        absent_bool(out, &format!("{sour}.rounded_box"), badlion_flag(badlion_style(own, g, "roundedCorners")));
        if let Some(size) = badlion_style(own, g, "textSize").filter(|s| s.is_map()) {
            if let Some(n) = size.get("value").and_then(J::num) {
                absent(out, &format!("{sour}.scale"), hud_scale(Some(n)));
            }
        }
    }
}

fn badlion_mod<'a>(top: &'a J, id: &str) -> Option<&'a J> {
    top.get(id).filter(|m| m.is_map() && m.get("enabled") == Some(&J::Bool(true)))
}

fn badlion_lwjgl_key(raw: Option<&J>) -> Option<i32> {
    let bind = raw.filter(|r| r.is_map())?;
    let name = bind.get("keyCode").and_then(J::str)?;
    for modifier in ["ctrlDown", "altDown", "shiftDown"] {
        if unwrap(bind.get(modifier)) == Some(&J::Bool(true)) {
            return None;
        }
    }
    lwjgl_key(&name.to_uppercase())
}

fn read_badlion_settings(top: &J, out: &mut OMap) {
    read_badlion_hud_style(top, out);
    if let Some(m) = badlion_mod(top, "nickHider") {
        put_bool(out, "nick_hider.own_skin", mbool(m, "useRealSkinForSelf"));
        if let Some(name) = m.get("selfName").and_then(J::str) {
            if !java_blank(name) {
                out.put("nick_hider.replacement", java_trim(name).to_string());
            }
        }
    }
    if let Some(m) = badlion_mod(top, "keyStroke") {
        absent(out, "keystrokes.idle_color", enabled_badlion_colour(m.get("keystrokeBackgroundColor")));
        absent(out, "keystrokes.press_color", enabled_badlion_colour(m.get("keystrokeColorClicked")));
        absent(out, "keystrokes.text_color", enabled_badlion_colour(m.get("fontColor")));
        absent(out, "keystrokes.press_text_color", enabled_badlion_colour(m.get("fontColorClicked")));
        absent_bool(out, "keystrokes.border", colour_enabled(m.get("outlineColor")));
        absent(out, "keystrokes.border_color", enabled_badlion_colour(m.get("outlineColor")));
        if let Some(look) = m.get("graphicModeSettings").filter(|l| l.is_map()) {
            if let Some(rounded) = badlion_flag(look.get("roundedCorners")) {
                absent(out, "keystrokes.corner_radius", Some(if rounded { "3" } else { "0" }.into()));
            }
        }
    }
    if let Some(m) = badlion_mod(top, "crosshair") {
        absent(out, "crosshair.gap", whole(mnumber(m, "gap"), 0, 12));
        absent(out, "crosshair.length", whole(mnumber(m, "width"), 1, 16));
        absent(out, "crosshair.thickness", whole(mnumber(m, "thickness"), 1, 5));
        absent_bool(out, "crosshair.outline", mbool(m, "outline"));
        absent(out, "crosshair.outline_thickness", whole(mnumber(m, "outlineThickness"), 1, 4));
        absent(out, "crosshair.color", enabled_badlion_colour(m.get("crosshairColor")));
        absent(out, "crosshair.outline_color", enabled_badlion_colour(m.get("outlineColor")));
        absent_bool(out, "crosshair.target_highlight", mbool(m, "highlightPlayer"));
    }
    if let Some(m) = badlion_mod(top, "motionBlur") {
        put_number(out, "motion_blur.strength", scaled(mnumber(m, "blurS"), 100.0, 10.0, 95.0));
    }
    if let Some(m) = badlion_mod(top, "inventoryBlur") {
        put_number(out, "gui_blur.strength", scaled(mnumber(m, "blurAmount"), 24.0, 0.0, 24.0));
    }
    if let Some(m) = badlion_mod(top, "timeChanger") {
        if let Some(time) = mnumber(m, "time") {
            out.put("time_changer.mode", "custom".into());
            let ticks = java_round(time / 250.0).wrapping_mul(250);
            out.put("time_changer.custom_ticks", ticks.clamp(0, 24000).to_string());
        }
        put_bool(out, "time_changer.freeze", mbool(m, "timeFrozen"));
    }
    if let Some(m) = badlion_mod(top, "zoom") {
        if let Some(key) = badlion_lwjgl_key(m.get("zoomKeybind")) {
            out.put("camera.zoom_key", key.to_string());
        }
        put_bool(out, "camera.smooth", mbool(m, "smoothZoom"));
        if let Some(toggle) = mbool(m, "zoomKeybindToggle") {
            out.put("camera.zoom_activation", if toggle { "toggle" } else { "hold" }.into());
        }
        if mbool(m, "scrollToZoomIn") == Some(false) {
            out.put("camera.scroll_step", "0".into());
        }
        if let Some(f) = mnumber(m, "defaultZoomFactor") {
            if f > 1.0 {
                out.put("camera.zoom_fov", java_round(jmax(5.0, jmin(60.0, 70.0 / f))).to_string());
            }
        }
    }
    if let Some(m) = badlion_mod(top, "blockOverlay") {
        put_bool(out, "block_overlay.show_outline", mbool(m, "outline"));
        put_bool(out, "block_overlay.show_fill", mbool(m, "fill"));
        put_bool(out, "block_overlay.single_face", mbool(m, "oneSideOnly"));
        put_number(out, "block_overlay.line_width", mnumber(m, "thickness"));
        put_colour(out, "block_overlay.color", m.get("outlineColor"));
        put_colour(out, "block_overlay.fill_color", m.get("fillColor"));
    }
    if let Some(m) = badlion_mod(top, "hitboxes") {
        put_bool(out, "hitboxes.players_enabled", mbool(m, "playerHitboxesEnabled"));
        put_bool(out, "hitboxes.hostile_mobs_enabled", mbool(m, "monsterHitboxesEnabled"));
        put_bool(out, "hitboxes.passive_mobs_enabled", mbool(m, "animalHitBoxesEnabled"));
        put_bool(out, "hitboxes.dropped_items_enabled", mbool(m, "itemDropHitboxesEnabled"));
        let mut projectiles: Option<bool> = None;
        for key in ["projectileHitboxesEnabled", "arrowHitboxesEnabled", "fireballHitboxesEnabled", "snowballHitboxesEnabled", "witherskullHitboxesEnabled"] {
            if let Some(one) = mbool(m, key) {
                projectiles = Some(projectiles == Some(true) || one);
            }
        }
        put_bool(out, "hitboxes.projectiles_enabled", projectiles);
        if put_colour(out, "hitboxes.players_color", m.get("playerHitboxColor")) {
            out.put("hitboxes.players_custom_color", "true".into());
        }
        put_colour(out, "hitboxes.hostile_mobs_color", m.get("monsterHitboxColor"));
        put_colour(out, "hitboxes.passive_mobs_color", m.get("animalHitboxColor"));
        put_colour(out, "hitboxes.dropped_items_color", m.get("itemDropHitboxColor"));
        put_colour(out, "hitboxes.projectiles_color", m.get("projectileHitboxColor"));
        if mbool(m, "requireMaxDistanceForRendering") == Some(true) {
            put_number(out, "hitboxes.range", mnumber(m, "maxDistanceForRendering"));
        }
    }
    if let Some(m) = badlion_mod(top, "hitColor") {
        put_colour(out, "hit_color.color", m.get("damageColor"));
    }
    if let Some(m) = badlion_mod(top, "fullbright") {
        put_number(out, "fullbright.brightness", scaled(mnumber(m, "brightness"), 0.16, 1.0, 16.0));
    }
    if let Some(m) = badlion_mod(top, "tntTime") {
        put_colour(out, "tnt_timer.text_color", m.get("tagTextColor"));
        put_bool(out, "tnt_timer.background", mbool(m, "showBackgroundColor"));
    }
    if let Some(m) = badlion_mod(top, "itemPhysic") {
        put_number(out, "item_physics.fall_rotation_speed", mnumber(m, "rotateSpeed"));
    }
    if let Some(m) = badlion_mod(top, "nameTags") {
        put_bool(out, "name_tags.show_in_f5", mbool(m, "showInF5"));
        put_bool(out, "name_tags.text_shadow", mbool(m, "textShadow"));
    }
    if let Some(m) = badlion_mod(top, "playerList") {
        put_bool(out, "tab_overlay.self_at_top", mbool(m, "moveSelfToTop"));
        put_bool(out, "tab_overlay.show_title", not(mbool(m, "disableHeader")));
        put_bool(out, "tab_overlay.show_footer", not(mbool(m, "disableFooter")));
        put_bool(out, "tab_overlay.show_heads", not(mbool(m, "disablePlayerHeads")));
        put_bool(out, "tab_overlay.show_ping", not(mbool(m, "hidePing")));
        put_bool(out, "tab_overlay.ping_color_dynamic", mbool(m, "dynamicPingColor"));
        put_bool(out, "tab_overlay.hide_npcs", mbool(m, "removeNPCs"));
        put_bool(out, "tab_overlay.background", colour_enabled(m.get("backgroundColor")));
        put_colour(out, "tab_overlay.background_color", m.get("backgroundColor"));
        put_bool(out, "tab_overlay.border", colour_enabled(m.get("borderColor")));
        put_colour(out, "tab_overlay.border_color", m.get("borderColor"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_and_crosshair() {
        assert_eq!(mod_id("Show FPS"), Some("fps"));
        assert_eq!(mod_id("heightLimit"), Some("build_limits"));
        assert_eq!(lwjgl_key("KEY_C"), Some(46));
        assert_eq!(lwjgl_key("KEY_0"), Some(11));
        assert_eq!(lwjgl_key("KEY_F11"), Some(87));
        assert_eq!(lwjgl_key("KEY_F01"), None);
        assert_eq!(lwjgl_key("KEY_LMENU"), Some(56));
        // a 3x3 plus: bits 1,3,4,5,7 -> 0b1011_1010 = 0xBA, then bit 8 empty
        let code = format!("LCCH-3-{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [0xBAu8, 0]));
        assert_eq!(lunar_crosshair_pixels(&code).as_deref(), Some("16|7:6,6:7,7:7,8:7,7:8"));
        assert_eq!(hud_scale(Some(1.25)).as_deref(), Some("1.2"));
        assert_eq!(hud_scale(Some(f64::NAN)).as_deref(), Some("NaN"));
    }

    fn near(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-6)
    }

    fn badlion_box(id: &str) -> Elem {
        // Real boxes, copied out of real Badlion profiles: a fresh 1.21 PVP profile and Bedwars.
        let data = r#"{"boxes":[
          {"identifier":"scoreboard","quadrant":"MIDDLE_RIGHT","xPosition":1.0,"yPosition":0.5,"width":200.0,"height":200.0,"screenWidth":1920,"screenHeight":1080,"type":"box"},
          {"identifier":"armor status","quadrant":"BOTTOM_RIGHT","xPosition":0.9875,"yPosition":0.98333335,"width":59.0,"height":172.0,"screenWidth":1920,"screenHeight":1080,"type":"grouped"},
          {"identifier":"direction","quadrant":"TOP_CENTER","xPosition":0.5,"yPosition":0.0,"width":415.0,"height":56.0,"screenWidth":1920,"screenHeight":1080,"type":"box"},
          {"identifier":"cps","quadrant":"TOP_RIGHT","xPosition":0.9875,"yPosition":0.016666668,"width":130.0,"height":30.0,"screenWidth":1920,"screenHeight":1080,"type":"box"},
          {"identifier":"potion status","quadrant":"MIDDLE_LEFT","xPosition":0.0,"yPosition":0.36944443,"width":184.0,"height":256.0,"screenWidth":1920,"screenHeight":1080,"type":"box"},
          {"identifier":"fps","xPosition":0.009375,"yPosition":0.016666668}
        ]}"#;
        let top = jjson::parse(data).unwrap();
        read_badlion_boxes(&top).0.into_iter().find(|e| e.id == id).unwrap_or_else(|| panic!("no {id}"))
    }

    #[test]
    fn badlion_middle_and_centre_quadrants_are_centres() {
        // Badlion's default scoreboard: flush right, CENTRED on the height. It used to come across as a top edge
        // at half height. Now: top-right corner, top edge at the middle less half a typical board.
        let sb = badlion_box("scoreboard");
        assert_eq!(sb.anchor.as_deref(), Some("TOP_RIGHT"));
        assert!(near(sb.fx, 0.0) && near(sb.fy, 0.5), "{sb:?}");
        assert_eq!(sb.dy, Some(-SCOREBOARD_TYPICAL_HEIGHT / 2));
        // armour status: bottom-right, measured from its bottom-right corner (unchanged reading, now checked)
        let ar = badlion_box("armor_status");
        assert_eq!(ar.anchor.as_deref(), Some("BOTTOM_RIGHT"));
        assert!(near(ar.fx, 1.0 - 0.9875) && near(ar.fy, 1.0 - 0.98333335), "{ar:?}");
        assert_eq!(ar.dy, None);
        // a centred box: its LEFT edge is half its width left of the point
        let d = badlion_box("direction");
        assert_eq!(d.anchor.as_deref(), Some("TOP_LEFT"));
        assert!(near(d.fx, 0.5 - 415.0 / 1920.0 / 2.0) && near(d.fy, 0.0), "{d:?}");
        // MIDDLE_LEFT: the point is the box's vertical centre
        let p = badlion_box("potion_status");
        assert_eq!(p.anchor.as_deref(), Some("TOP_LEFT"));
        assert!(near(p.fy, 0.36944443 - 256.0 / 1080.0 / 2.0), "{p:?}");
        let c = badlion_box("cps");
        assert_eq!(c.anchor.as_deref(), Some("TOP_RIGHT"));
        assert!(near(c.fx, 1.0 - 0.9875) && near(c.fy, 0.016666668));
        // no quadrant: the old reading
        let f = badlion_box("fps");
        assert_eq!(f.anchor.as_deref(), Some("TOP_LEFT"));
        assert!(near(f.fx, 0.009375));
    }

    #[test]
    fn lunar_split_armour_and_unmoved_scoreboard() {
        let dir = std::env::temp_dir().join(format!("sour-layout-test-{}", std::process::id()));
        let game = dir.join("settings").join("game").join("Default");
        std::fs::create_dir_all(&game).unwrap();
        // Lunar's split armour status, as in a real profile; an untouched scoreboard.
        std::fs::write(game.join("mods.json"), r#"{
          "ARMORSTATUS": {"enabled": true, "panelIndex": 9,
            "ARMORSTATUS_PROTECTION_CHILD": {"y": -90.0, "position": "bottomRight"},
            "ARMORSTATUS_HELD_ITEM_CHILD": {"options": {"durabilityPosition": "left"}},
            "ARMORSTATUS_HELMET_CHILD": {"y": -60.0, "position": "bottomRight"},
            "ARMORSTATUS_CHESTPLATE_CHILD": {"y": -45.0, "position": "bottomRight"},
            "ARMORSTATUS_LEGGINGS_CHILD": {"x": -3.0, "y": -30.0, "position": "bottomRight"},
            "ARMORSTATUS_BOOTS_CHILD": {"x": -2.0, "y": -15.0, "position": "bottomRight"}},
          "SCOREBOARD": {"enabled": true, "panelIndex": 19},
          "FPS": {"enabled": true, "x": 7.0, "y": 7.0, "position": "topLeft"}
        }"#).unwrap();
        let layout = read_layout("Lunar", &dir, "Default", &dir);
        let get = |id: &str| layout.elements.iter().find(|e| e.id == id).cloned().unwrap();
        let ar = get("armor_status");
        // the pieces' corner, and the piece nearest it on each axis (boots at 15 up; x 0 from the pieces with none)
        assert_eq!(ar.anchor.as_deref(), Some("BOTTOM_RIGHT"));
        assert_eq!((ar.px, ar.py), (Some(0), Some(15)));
        let sb = get("scoreboard");
        assert_eq!(sb.anchor.as_deref(), Some("TOP_RIGHT"));
        assert!(near(sb.fx, 0.0) && near(sb.fy, 0.5));
        assert_eq!(sb.dy, Some(-SCOREBOARD_TYPICAL_HEIGHT / 2));
        let fps = get("fps");
        assert_eq!((fps.anchor.as_deref(), fps.px, fps.py), (Some("TOP_LEFT"), Some(7), Some(7)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
