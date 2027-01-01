// The cloak pipeline's files; the page actions that drive them are cloak.rs.
#![allow(dead_code)]

//! The cloak pipeline's files and state (the pictures are cloakimg.rs). Everything here works on the
//! `cosmetics` object of state.json and on folders under the data directory, so it is tested on temp folders
//! with no launcher running.
//!
//! The folders, shared with the game:
//! - `<data>/cosmetics/cloak/stored/`      the library: the pictures the player added, as they added them
//! - `<data>/cosmetics/cloak/processed/`   `current-cloak.png` (+ `.gif`): the game's input, RAW (the game
//!   applies zoom and offset itself); `selection.properties`: the durable pick both sides write
//! - `<instance>/sourclient/cosmetics/`    what a launch reads: the same files + `cloak.properties`
//! - `<data>/cosmetics/gold-cloaks/`, `<data>/cosmetics/store-cloaks/`  built-in sheets and downloaded art

use crate::cloakimg::Pic;
use crate::layout::OMap;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const GOLD_PREFIX: &str = "gold:";
pub const STORE_PREFIX: &str = "store:";
pub const GOLD_DESIGNS: [(&str, &str); 4] = [("minimal", "Minimal"), ("classic", "Classic"), ("medallion", "Medallion"), ("prism", "Prism")];
/// (id, name, swatch).
pub const GOLD_COLOURS: [(&str, &str, &str); 6] = [
    ("gold", "Gold", "#C08A26"),
    ("rose", "Rose Gold", "#BD7668"),
    ("platinum", "Platinum", "#8995A0"),
    ("zest", "Zest", "#469E1E"),
    ("beta", "Beta Tester", "#2AA9A0"),
    ("developer", "Developer", "#81081E"),
];
pub const GOLD_EDGES: [(&str, &str); 2] = [("solid", "Solid edges"), ("wrap", "Wrap around")];
/// A role's own design, and the one colour it comes in.
const ROLE_DESIGNS: [(&str, &str); 1] = [("tester", "beta")];
pub const CLOAK_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

// ---- the cosmetics object ----------------------------------------------------------------------------

pub fn text(cos: &Value, key: &str) -> String {
    cos[key].as_str().unwrap_or("").to_string()
}

pub fn flag(cos: &Value, key: &str) -> bool {
    cos[key].as_bool().unwrap_or(false)
}

pub fn zoom(cos: &Value) -> i64 {
    let z = cos["cloakZoomPercent"].as_i64().unwrap_or(100);
    if z <= 0 { 100 } else { z }
}

pub fn offset(cos: &Value, key: &str) -> i64 {
    cos[key].as_i64().unwrap_or(0)
}

/// `getCustomCloakFormat`: "gif" or "png", nothing else.
pub fn format(cos: &Value) -> &'static str {
    if text(cos, "customCloakFormat").eq_ignore_ascii_case("gif") { "gif" } else { "png" }
}

fn set(cos: &mut Value, key: &str, value: Value) {
    if !cos.is_object() {
        *cos = json!({});
    }
    cos[key] = value;
}

/// This framing belongs to THIS cloak: kept by stored path as `[zoom, x, y]`.
pub fn remember_transform(cos: &mut Value, stored: &str) {
    if blank(stored) {
        return;
    }
    let triple = json!([zoom(cos), offset(cos, "cloakOffsetX"), offset(cos, "cloakOffsetY")]);
    if !cos["cloakTransforms"].is_object() {
        set(cos, "cloakTransforms", json!({}));
    }
    cos["cloakTransforms"][stored] = triple;
}

/// The incoming cloak's own framing, or a true cover fit (100 / 0 / 0) when it has none.
pub fn apply_transform(cos: &mut Value, stored: &str) {
    let saved = cos["cloakTransforms"][stored].as_array().filter(|t| t.len() == 3).map(|t| (t[0].as_i64().unwrap_or(100), t[1].as_i64().unwrap_or(0), t[2].as_i64().unwrap_or(0)));
    let (z, x, y) = saved.unwrap_or((100, 0, 0));
    set(cos, "cloakZoomPercent", json!(z));
    set(cos, "cloakOffsetX", json!(x));
    set(cos, "cloakOffsetY", json!(y));
}

pub fn forget_transform(cos: &mut Value, stored: &str) {
    if let Some(map) = cos["cloakTransforms"].as_object_mut() {
        map.shift_remove(stored);
    }
}

/// What the page shows as selected: the stored path, else the source path.
pub fn preview_path(cos: &Value) -> String {
    let stored = text(cos, "customCloakStoredPath");
    if blank(&stored) { text(cos, "customCloakSourcePath") } else { stored }
}

/// Wearing a CUSTOM cloak - the only thing that grandfathers the Gold gate (a role's Gold cloak does not).
pub fn wearing_custom(cos: &Value) -> bool {
    flag(cos, "customCloakEnabled") && !is_built_in(&text(cos, "customCloakStoredPath"))
}

/// Take the current cloak off, keeping the library (and, unless asked, the feature switch).
pub fn reset_state(cos: &mut Value, also_disable: bool) {
    if also_disable {
        set(cos, "customCloakEnabled", json!(false));
    }
    for key in ["customCloakSourcePath", "customCloakStoredPath", "customCloakProcessedPath", "capeImagePath"] {
        set(cos, key, json!(""));
    }
    set(cos, "capeEnabled", json!(false));
    set(cos, "cloakZoomPercent", json!(100));
    set(cos, "cloakOffsetX", json!(0));
    set(cos, "cloakOffsetY", json!(0));
}

/// Point the cloak at a stored file. Ok(false) = it already was. Err = the refusal for the page.
pub fn select_stored(cos: &mut Value, path: &str, gold: bool) -> Result<bool, String> {
    if blank(path) {
        return Err("No cloak file was given.".into());
    }
    // Taken off keeps the path, so the same cloak still has to be switched back on.
    if flag(cos, "customCloakEnabled") && same_path(path, &text(cos, "customCloakStoredPath")) {
        return Ok(false);
    }
    if !wearing_custom(cos) && !gold {
        return Err(gold_message("Custom cloaks"));
    }
    // Remember the outgoing cloak's framing BEFORE the path changes, then restore the incoming one's.
    let outgoing = text(cos, "customCloakStoredPath");
    remember_transform(cos, &outgoing);
    set(cos, "customCloakEnabled", json!(true));
    set(cos, "customCloakStoredPath", json!(path));
    set(cos, "customCloakSourcePath", json!(path));
    apply_transform(cos, path);
    let processed = text(cos, "customCloakProcessedPath");
    set(cos, "capeImagePath", json!(processed));
    set(cos, "capeEnabled", json!(true));
    Ok(true)
}

/// Wear a built-in cloak (a Gold sheet or a store cloak): its art is laid out already, so a custom cloak's
/// zoom and offset must not ride along.
pub fn wear_built_in(cos: &mut Value, id: &str) {
    let outgoing = text(cos, "customCloakStoredPath");
    if !is_built_in(&outgoing) {
        remember_transform(cos, &outgoing);
    }
    set(cos, "customCloakEnabled", json!(true));
    set(cos, "customCloakStoredPath", json!(id));
    set(cos, "customCloakSourcePath", json!(id));
    set(cos, "cloakZoomPercent", json!(100));
    set(cos, "cloakOffsetX", json!(0));
    set(cos, "cloakOffsetY", json!(0));
    set(cos, "capeEnabled", json!(true));
}

pub fn gold_message(feature: &str) -> String {
    format!("{feature} need Sour Gold.")
}

// ---- Gold and store cloak ids -----------------------------------------------------------------------

pub fn is_gold(stored: &str) -> bool {
    stored.starts_with(GOLD_PREFIX)
}

pub fn is_store(stored: &str) -> bool {
    stored.starts_with(STORE_PREFIX)
}

pub fn is_built_in(stored: &str) -> bool {
    is_gold(stored) || is_store(stored)
}

pub fn gold_id(design: &str, colour: &str, edge: &str) -> String {
    format!("{GOLD_PREFIX}{design}:{colour}:{edge}")
}

/// `gold:<design>:<colour>:<edge>` as (design, colour, edge), or None when it names no real cloak.
pub fn gold_parse(stored: &str) -> Option<(String, String, String)> {
    let rest = stored.strip_prefix(GOLD_PREFIX)?;
    // String.split drops trailing empty parts.
    let mut parts: Vec<&str> = rest.split(':').collect();
    while parts.last() == Some(&"") {
        parts.pop();
    }
    let [design, colour, edge] = parts[..] else { return None };
    if !GOLD_COLOURS.iter().any(|c| c.0 == colour) || !GOLD_EDGES.iter().any(|e| e.0 == edge) {
        return None;
    }
    let known = match ROLE_DESIGNS.iter().find(|r| r.0 == design) {
        Some(role) => role.1 == colour,
        None => GOLD_DESIGNS.iter().any(|d| d.0 == design),
    };
    known.then(|| (design.to_string(), colour.to_string(), edge.to_string()))
}

pub fn is_role_colour(colour: &str) -> bool {
    colour == "beta" || colour == "developer"
}

/// May this account wear the colour? Developer and Beta are role colours; the rest are Gold's.
pub fn colour_allowed(colour: &str, gold: bool, standing: &str) -> bool {
    match colour {
        "developer" => standing == "developer",
        "beta" => matches!(standing, "beta" | "staff" | "developer"),
        _ => gold && GOLD_COLOURS.iter().any(|c| c.0 == colour),
    }
}

pub fn any_gold_allowed(gold: bool, standing: &str) -> bool {
    gold || standing == "developer" || standing == "beta"
}

pub fn gold_dir(data: &Path) -> PathBuf {
    data.join("cosmetics").join("gold-cloaks")
}

pub fn gold_sheet(data: &Path, design: &str, colour: &str, edge: &str) -> PathBuf {
    gold_dir(data).join(format!("{design}-{colour}-{edge}.png"))
}

pub fn gold_sheet_of(data: &Path, stored: &str) -> Option<PathBuf> {
    gold_parse(stored).map(|(d, c, e)| gold_sheet(data, &d, &c, &e))
}

/// "Classic · Rose Gold", or "Gold cloak" for an id that does not parse (a role design has no display name,
/// so it reads as the generic name).
pub fn gold_name(stored: &str) -> String {
    let named = gold_parse(stored).and_then(|(d, c, _)| {
        let design = GOLD_DESIGNS.iter().find(|x| x.0 == d)?.1;
        let colour = GOLD_COLOURS.iter().find(|x| x.0 == c)?.1;
        Some(format!("{design} \u{b7} {colour}"))
    });
    named.unwrap_or_else(|| "Gold cloak".into())
}

/// `store:<item>` -> the item id, when it is a well-formed one (`cloak_[a-z0-9_]{1,42}`).
pub fn store_item(stored: &str) -> Option<String> {
    let item = stored.strip_prefix(STORE_PREFIX)?;
    valid_store_item(item).then(|| item.to_string())
}

pub fn valid_store_item(item: &str) -> bool {
    item.strip_prefix("cloak_").is_some_and(|rest| (1..=42).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))
}

pub fn store_dir(data: &Path) -> PathBuf {
    data.join("cosmetics").join("store-cloaks")
}

pub fn store_gif(data: &Path, item: &str) -> PathBuf {
    store_dir(data).join(format!("{item}.gif"))
}

pub fn store_face(data: &Path, item: &str) -> PathBuf {
    store_dir(data).join(format!("{item}.face.png"))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Write downloaded art, refusing bytes that do not match the catalogue's hash (None = no hash to check).
pub fn store_verified(target: &Path, bytes: &[u8], expected_sha256: Option<&str>) -> Result<(), String> {
    if let Some(expected) = expected_sha256.filter(|e| !blank(e)) {
        if expected.to_lowercase() != sha256_hex(bytes) {
            return Err(format!("store cloak art did not match its catalogue hash: {}", file_name(target)));
        }
    }
    let parent = target.parent().ok_or("no folder")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let tmp = parent.join(format!("{}.tmp", file_name(target)));
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(target);
    std::fs::rename(&tmp, target).map_err(|e| e.to_string())
}

// ---- the library ------------------------------------------------------------------------------------

pub fn source_dir(data: &Path) -> PathBuf {
    data.join("cosmetics").join("cloak").join("stored")
}

pub fn processed_dir(data: &Path) -> PathBuf {
    data.join("cosmetics").join("cloak").join("processed")
}

/// Copy a picked image into the library - unless the same PICTURE is already there (the raw bytes first,
/// then the decoded pixels, which catches a re-encode; GIFs by bytes only). (the library file, already there)
pub fn store_source(data: &Path, source: &Path, now_ms: i64) -> Result<(PathBuf, bool), String> {
    let dir = source_dir(data);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if let Some(existing) = find_same_image(&dir, source) {
        return Ok((existing, true));
    }
    let name = file_name(source);
    let mut target = dir.join(&name);
    if target.exists() {
        target = dir.join(format!("{now_ms}-{name}"));
    }
    std::fs::copy(source, &target).map_err(|e| e.to_string())?;
    Ok((target, false))
}

fn find_same_image(dir: &Path, source: &Path) -> Option<PathBuf> {
    // Cannot read it: treat it as new. A duplicate that slips through is a tidiness bug.
    let incoming = std::fs::read(source).ok()?;
    let incoming_hash = sha256_hex(&incoming);
    let incoming_size = if is_gif(source) { None } else { header_size(&incoming) };
    let mut incoming_pixels: Option<Option<String>> = None;
    for candidate in std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file()) {
        let Ok(bytes) = std::fs::read(&candidate) else { continue };
        if sha256_hex(&bytes) == incoming_hash {
            return Some(candidate);
        }
        // Two pictures of different sizes are never the same picture, and a header costs nothing to read.
        if is_gif(source) || is_gif(&candidate) || header_size(&bytes) != incoming_size {
            continue;
        }
        let ours = incoming_pixels.get_or_insert_with(|| pixel_digest(&incoming));
        if ours.is_some() && pixel_digest(&bytes) == *ours {
            return Some(candidate);
        }
    }
    None
}

fn is_gif(file: &Path) -> bool {
    file_name(file).to_lowercase().ends_with(".gif")
}

/// (width, height) from the header alone: PNG, GIF, BMP and JPEG. None = not one of those.
pub fn header_size(b: &[u8]) -> Option<(u32, u32)> {
    let be32 = |at: usize| b.get(at..at + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]));
    let le16 = |at: usize| b.get(at..at + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as u32);
    let be16 = |at: usize| b.get(at..at + 2).map(|s| u16::from_be_bytes([s[0], s[1]]) as u32);
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Some((be32(16)?, be32(20)?));
    }
    if b.starts_with(b"GIF8") {
        return Some((le16(6)?, le16(8)?));
    }
    if b.starts_with(b"BM") {
        let (w, h) = (b.get(18..22)?, b.get(22..26)?);
        return Some((u32::from_le_bytes([w[0], w[1], w[2], w[3]]), i32::from_le_bytes([h[0], h[1], h[2], h[3]]).unsigned_abs()));
    }
    if b.starts_with(&[0xFF, 0xD8]) {
        let mut p = 2;
        while p + 4 <= b.len() {
            if b[p] != 0xFF {
                return None;
            }
            let marker = b[p + 1];
            if marker == 0xFF {
                p += 1;
                continue;
            }
            if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
                p += 2;
                continue;
            }
            let len = be16(p + 2)? as usize;
            // SOF0..SOF15, minus the three that are not frame headers (DHT, JPG, DAC).
            if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                return Some((be16(p + 7)?, be16(p + 5)?));
            }
            p += 2 + len;
        }
    }
    None
}

/// SHA-256 of the decoded, upright-agnostic pixels at the size the picture is kept at.
fn pixel_digest(encoded: &[u8]) -> Option<String> {
    let pic = crate::cloakimg::read_bounded(encoded, crate::cloakimg::MAX_SIDE)?;
    let mut sha = Sha256::new();
    sha.update([(pic.w >> 8) as u8, pic.w as u8, (pic.h >> 8) as u8, pic.h as u8]);
    for p in &pic.px {
        sha.update(p.to_be_bytes());
    }
    Some(sha.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

// ---- processing and the game's files ------------------------------------------------------------------

/// Build the launcher's own processed copy for the picked cloak. Nothing here is visible in game yet. The
/// processed PNG is the RAW source (upright), never framed: the game applies zoom and offset itself.
pub fn process_and_persist(cos: &mut Value, data: &Path) -> Result<PathBuf, String> {
    let stored = text(cos, "customCloakStoredPath");
    if blank(&stored) {
        return Err("No stored cloak image is selected.".into());
    }
    let dir = processed_dir(data);
    let (png, gif) = (dir.join("current-cloak.png"), dir.join("current-cloak.gif"));
    let make_dir = || std::fs::create_dir_all(&dir).map_err(|e| e.to_string());
    let done = |cos: &mut Value, fmt: &str| {
        set(cos, "customCloakFormat", json!(fmt));
        set(cos, "customCloakProcessedPath", json!(png.to_string_lossy()));
        set(cos, "capeImagePath", json!(png.to_string_lossy()));
    };
    if is_gold(&stored) {
        // A built-in Gold cloak: its sheet IS the processed file.
        let sheet = gold_sheet_of(data, &stored).filter(|s| s.is_file()).ok_or_else(|| format!("Unknown Gold cloak: {stored}"))?;
        make_dir()?;
        let _ = std::fs::remove_file(&gif);
        std::fs::copy(&sheet, &png).map_err(|e| e.to_string())?;
        done(cos, "png");
        return Ok(png);
    }
    if is_store(&stored) {
        // A store cloak: its GIF IS the cloak (every frame a finished atlas); the first frame is the still.
        let art = store_item(&stored).map(|item| store_gif(data, &item)).filter(|g| g.is_file()).ok_or_else(|| format!("Store cloak art is not downloaded: {stored}"))?;
        let bytes = std::fs::read(&art).map_err(|e| e.to_string())?;
        let first = crate::gif::first_frame(&bytes).map_err(|_| format!("Could not decode store cloak: {}", file_name(&art)))?;
        make_dir()?;
        std::fs::write(&gif, &bytes).map_err(|e| e.to_string())?;
        std::fs::write(&png, first.png()).map_err(|e| e.to_string())?;
        done(cos, "gif");
        return Ok(png);
    }
    let source = PathBuf::from(&stored);
    if !source.is_file() {
        return Err(format!("Stored cloak image is missing: {stored}"));
    }
    make_dir()?;
    let bytes = std::fs::read(&source).map_err(|e| e.to_string())?;
    if is_gif(&source) {
        let first = crate::gif::first_frame(&bytes).map_err(|_| format!("Could not decode GIF first frame: {}", file_name(&source)))?;
        std::fs::write(&gif, &bytes).map_err(|e| e.to_string())?;
        std::fs::write(&png, first.png()).map_err(|e| e.to_string())?;
        done(cos, "gif");
        return Ok(png);
    }
    let upright = crate::cloakimg::read_upright(&bytes).ok_or_else(|| format!("Unsupported cloak image format: {}", file_name(&source)))?;
    let _ = std::fs::remove_file(&gif);
    std::fs::write(&png, upright.png()).map_err(|e| e.to_string())?;
    done(cos, "png");
    Ok(png)
}

/// Make the processed cloak live for one instance: the files a launch reads, and `cloak.properties`.
pub fn export_to_instance(cos: &Value, data: &Path, instance: &Path) -> Result<(), String> {
    let dir = instance.join("sourclient").join("cosmetics");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let processed = text(cos, "customCloakProcessedPath");
    if !blank(&processed) && Path::new(&processed).is_file() {
        std::fs::copy(&processed, dir.join("current-cloak.png")).map_err(|e| e.to_string())?;
    }
    if format(cos) == "gif" {
        let gif = processed_dir(data).join("current-cloak.gif");
        if gif.is_file() {
            std::fs::copy(&gif, dir.join("current-cloak.gif")).map_err(|e| e.to_string())?;
        }
    } else {
        let _ = std::fs::remove_file(dir.join("current-cloak.gif"));
    }
    let mut props = OMap::default();
    props.put("enabled", flag(cos, "customCloakEnabled").to_string());
    props.put("sourcePath", text(cos, "customCloakSourcePath"));
    props.put("storedPath", text(cos, "customCloakStoredPath"));
    props.put("processedPath", processed);
    props.put("cloakFormat", format(cos).to_string());
    props.put("zoomPercent", zoom(cos).to_string());
    props.put("offsetX", offset(cos, "cloakOffsetX").to_string());
    props.put("offsetY", offset(cos, "cloakOffsetY").to_string());
    std::fs::write(dir.join("cloak.properties"), crate::imports::properties_store(&props, "Sour Client cloak runtime config")).map_err(|e| e.to_string())
}

/// Take the cloak out of an instance: no files, and a `cloak.properties` that says off.
pub fn clear_runtime_files(instance: &Path) -> Result<(), String> {
    let dir = instance.join("sourclient").join("cosmetics");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(dir.join("current-cloak.png"));
    let _ = std::fs::remove_file(dir.join("current-cloak.gif"));
    let mut props = OMap::default();
    props.put("enabled", "false".into());
    std::fs::write(dir.join("cloak.properties"), crate::imports::properties_store(&props, "Sour Client cloak runtime config")).map_err(|e| e.to_string())
}

const ACCOUNT_ART: [&str; 2] = ["current-cloak.png", "current-cloak.gif"];

fn selection(dir: &Path) -> OMap {
    std::fs::read(dir.join("selection.properties")).map(|b| crate::exports::properties_load(&b)).unwrap_or_default()
}

fn prop(props: &OMap, key: &str) -> String {
    props.0.iter().find(|(k, _)| k == key).map(|(_, v)| crate::jjson::java_trim(v).to_string()).unwrap_or_default()
}

/// Whose pick the shared folder holds; blank for one written before accounts were recorded.
pub fn owner(data: &Path) -> String {
    prop(&selection(&processed_dir(data)), "account")
}

/// The account never picked a cloak on this PC: nothing is known, which is not the same as "cloak off".
pub fn unset(data: &Path) -> bool {
    prop(&selection(&processed_dir(data)), "unset") == "true"
}

/// Make the processed folder hold `uuid`'s cloak (dashless lower-case hex): the current owner's files go away under
/// `accounts/<owner>/` and `uuid`'s come back. A selection with no owner becomes `uuid`'s. True = the files changed
/// hands. The game does the same in `CloakAccounts.java`: keep the two in step.
pub fn claim(data: &Path, uuid: &str, now_ms: i64) -> std::io::Result<bool> {
    let dir = processed_dir(data);
    let file = dir.join("selection.properties");
    if crate::bsession::normalize_uuid(uuid).as_deref() != Some(uuid) || !file.is_file() {
        return Ok(false);
    }
    let save = |props: &OMap| std::fs::write(&file, crate::imports::properties_store(props, "Sour Client durable cloak selection"));
    let mut now = selection(&dir);
    let owner = prop(&now, "account");
    if owner == uuid {
        return Ok(false);
    }
    if crate::bsession::normalize_uuid(&owner).as_deref() != Some(owner.as_str()) {
        now.put("account", uuid.to_string());
        save(&now)?;
        return Ok(false);
    }
    let away = dir.join("accounts").join(&owner);
    let back = dir.join("accounts").join(uuid);
    std::fs::create_dir_all(&away)?;
    let copy_or_delete = |from: PathBuf, to: PathBuf| -> std::io::Result<()> {
        if from.is_file() {
            std::fs::copy(from, to).map(|_| ())
        } else if to.is_file() {
            std::fs::remove_file(to)
        } else {
            Ok(())
        }
    };
    for art in ACCOUNT_ART {
        copy_or_delete(dir.join(art), away.join(art))?;
    }
    std::fs::copy(&file, away.join("selection.properties"))?;
    for art in ACCOUNT_ART {
        copy_or_delete(back.join(art), dir.join(art))?;
    }
    // The selection goes last: until it names the new owner, nobody treats these files as theirs.
    let mut next = selection(&back);
    if next.0.is_empty() {
        next.put("enabled", "false".into());
        next.put("storedPath", String::new());
        next.put("unset", "true".into());
    }
    next.put("account", uuid.to_string());
    next.put("updatedAt", now_ms.to_string());
    save(&next)?;
    Ok(true)
}

/// The durable, side-agnostic record of the latest pick. The in-game picker writes the same file; whoever
/// wrote last wins at launch. Best-effort.
pub fn write_durable_selection(data: &Path, enabled: bool, stored: &str, now_ms: i64) {
    let dir = processed_dir(data);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let account = owner(data);
    let mut props = OMap::default();
    if !account.is_empty() {
        props.put("account", account);
    }
    props.put("enabled", enabled.to_string());
    props.put("storedPath", stored.to_string());
    props.put("cloakFormat", if stored.to_lowercase().ends_with(".gif") || is_store(stored) { "gif" } else { "png" }.to_string());
    props.put("updatedAt", now_ms.to_string());
    let _ = std::fs::write(dir.join("selection.properties"), crate::imports::properties_store(&props, "Sour Client durable cloak selection"));
}

/// Bring the launcher's state in line with the durable pick (a cloak picked IN GAME). True = it changed.
pub fn adopt_durable_selection(cos: &mut Value, data: &Path) -> bool {
    let Ok(bytes) = std::fs::read(processed_dir(data).join("selection.properties")) else { return false };
    let props = crate::exports::properties_load(&bytes);
    let get = |key: &str, fallback: &str| props.0.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_else(|| fallback.to_string());
    let enabled = get("enabled", "false").eq_ignore_ascii_case("true");
    let stored = crate::jjson::java_trim(&get("storedPath", "")).to_string();
    // A Gold or store id is not a file; it is valid when it parses (store art is fetched at launch).
    let exists = if is_gold(&stored) {
        gold_parse(&stored).is_some()
    } else if is_store(&stored) {
        store_item(&stored).is_some()
    } else {
        !blank(&stored) && Path::new(&stored).is_file()
    };
    // A pick framed in game carries its own zoom; without these it was uploaded at the last cloak's.
    let framing: Vec<(&str, i64)> = [("cloakZoomPercent", "zoomPercent"), ("cloakOffsetX", "offsetX"), ("cloakOffsetY", "offsetY")]
        .into_iter()
        .filter_map(|(field, key)| get(key, "").trim().parse().ok().map(|n| (field, n)))
        .collect();
    let same_framing = framing.iter().all(|(field, n)| cos[*field].as_i64() == Some(*n));
    if enabled && !blank(&stored) && exists {
        if flag(cos, "customCloakEnabled") && crate::jjson::java_eq_ignore_case(&stored, &text(cos, "customCloakStoredPath")) && same_framing {
            return false;
        }
        for (field, n) in framing {
            set(cos, field, json!(n));
        }
        set(cos, "customCloakEnabled", json!(true));
        set(cos, "customCloakStoredPath", json!(stored));
        set(cos, "customCloakSourcePath", json!(stored));
        set(cos, "capeEnabled", json!(true));
        let fmt = crate::jjson::java_trim(&get("cloakFormat", "png")).to_lowercase();
        if !fmt.is_empty() {
            set(cos, "customCloakFormat", json!(if fmt == "gif" { "gif" } else { "png" }));
        }
        let processed = processed_dir(data).join("current-cloak.png");
        if processed.is_file() {
            set(cos, "customCloakProcessedPath", json!(processed.to_string_lossy()));
            set(cos, "capeImagePath", json!(processed.to_string_lossy()));
        }
        return true;
    }
    if !enabled && flag(cos, "customCloakEnabled") {
        set(cos, "customCloakEnabled", json!(false));
        set(cos, "capeEnabled", json!(false));
        return true;
    }
    false
}

// ---- small things -------------------------------------------------------------------------------------

/// `samePath`: the same file whatever the case or the slashes; blank is never the same as anything.
pub fn same_path(left: &str, right: &str) -> bool {
    if blank(left) || blank(right) {
        return false;
    }
    if is_built_in(left) || is_built_in(right) {
        // An id with a colon is not a path, so the two are compared as text.
        return left.eq_ignore_ascii_case(right);
    }
    let norm = |p: &str| {
        let absolute = if Path::new(p).is_absolute() { PathBuf::from(p) } else { std::env::current_dir().unwrap_or_default().join(p) };
        crate::launch::jpath(&absolute.to_string_lossy()).to_lowercase()
    };
    norm(left) == norm(right)
}

/// `Path.toUri().toString()` for a Windows path: `file:///C:/a/b%20c.png`.
pub fn file_url(path: &str) -> String {
    if blank(path) || is_built_in(path) {
        return String::new();
    }
    let mut out = String::from("file:///");
    // Quote what a URI path may not hold; letters past ASCII stay as they are.
    for c in crate::launch::jpath(path).replace('\\', "/").chars() {
        if c.is_ascii_alphanumeric() || "/:-._~!$&'()*+,;=@".contains(c) || (!c.is_ascii() && !c.is_control() && !c.is_whitespace()) {
            out.push(c);
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

pub fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, ext)| ext.to_lowercase()).unwrap_or_default()
}

pub fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

/// The back face cut out of a sheet (u 1..11, v 1..17 of the 64x32 layout).
pub fn sheet_face(sheet: &Pic) -> Pic {
    let (u, v) = (sheet.w / 64, sheet.h / 32);
    sheet.sub(u, v, u * 10, v * 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sour-cloak-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn pic(w: i32, h: i32, seed: u32) -> Pic {
        let mut p = Pic::new(w, h);
        for (i, px) in p.px.iter_mut().enumerate() {
            *px = 0xFF00_0000 | ((i as u32).wrapping_mul(2654435761).wrapping_add(seed) & 0xFF_FFFF);
        }
        p
    }

    #[test]
    fn ids_parse_like_java() {
        assert_eq!(gold_parse("gold:classic:rose:wrap"), Some(("classic".into(), "rose".into(), "wrap".into())));
        assert_eq!(gold_parse("gold:tester:beta:solid"), Some(("tester".into(), "beta".into(), "solid".into())));
        for bad in ["gold:tester:gold:solid", "gold:classic:pink:wrap", "gold:classic:rose", "gold:nope:rose:wrap", "gold:classic:rose:wrap:x", "store:cloak_x", "C:\\x.png"] {
            assert_eq!(gold_parse(bad), None, "{bad}");
        }
        assert_eq!(gold_name("gold:medallion:platinum:solid"), "Medallion \u{b7} Platinum");
        assert_eq!(gold_name("gold:broken"), "Gold cloak");
        assert_eq!(store_item("store:cloak_storm_caller2").as_deref(), Some("cloak_storm_caller2"));
        assert_eq!(store_item("store:cloak_"), None);
        assert_eq!(store_item("store:../x"), None);
        assert!(colour_allowed("rose", true, "") && !colour_allowed("rose", false, "developer"));
        assert!(colour_allowed("beta", false, "staff") && !colour_allowed("beta", true, ""));
        assert!(colour_allowed("developer", false, "developer") && !colour_allowed("developer", true, "beta"));
        assert!(any_gold_allowed(false, "beta") && !any_gold_allowed(false, "staff"));
        assert!(is_built_in("gold:x") && is_built_in("store:y") && !is_built_in("C:\\gold.png"));
    }

    #[test]
    fn each_cloak_keeps_its_own_framing_and_gold_gates_a_fresh_start() {
        let mut cos = json!({ "customCloakEnabled": false, "cloakZoomPercent": 0 });
        assert_eq!(zoom(&cos), 100, "a stored 0 reads as 100");
        assert_eq!(select_stored(&mut cos, " ", true).unwrap_err(), "No cloak file was given.");
        assert_eq!(select_stored(&mut cos, "C:\\a.png", false).unwrap_err(), "Custom cloaks need Sour Gold.");
        assert_eq!(select_stored(&mut cos, "C:\\a.png", true), Ok(true));
        assert!(flag(&cos, "customCloakEnabled") && flag(&cos, "capeEnabled"));
        cos["cloakZoomPercent"] = json!(140);
        cos["cloakOffsetX"] = json!(-12);
        // Already wearing a custom cloak: switching needs no Gold, and the framing follows each cloak.
        assert_eq!(select_stored(&mut cos, "C:\\b.png", false), Ok(true));
        assert_eq!((zoom(&cos), offset(&cos, "cloakOffsetX")), (100, 0));
        assert_eq!(select_stored(&mut cos, "C:\\a.png", false), Ok(true));
        assert_eq!((zoom(&cos), offset(&cos, "cloakOffsetX")), (140, -12));
        assert_eq!(select_stored(&mut cos, "c:/A.PNG", false), Ok(false), "the same file, spelled differently");
        set(&mut cos, "customCloakEnabled", json!(false));
        assert_eq!(select_stored(&mut cos, "C:\\a.png", true), Ok(true), "taken off, then put on again");
        assert!(flag(&cos, "customCloakEnabled"));
        // A role's Gold cloak being on does not open custom cloaks.
        wear_built_in(&mut cos, "gold:tester:beta:solid");
        assert_eq!((zoom(&cos), text(&cos, "customCloakSourcePath").as_str()), (100, "gold:tester:beta:solid"));
        assert!(select_stored(&mut cos, "C:\\b.png", false).is_err());
        forget_transform(&mut cos, "C:\\a.png");
        assert!(cos["cloakTransforms"].get("C:\\a.png").is_none());
        reset_state(&mut cos, false);
        assert!(flag(&cos, "customCloakEnabled") && !flag(&cos, "capeEnabled") && preview_path(&cos).is_empty());
    }

    #[test]
    fn the_library_never_takes_the_same_picture_twice() {
        let data = temp("lib");
        let drop = data.join("drop");
        std::fs::create_dir_all(&drop).unwrap();
        let a = pic(40, 30, 1);
        std::fs::write(drop.join("cape.png"), a.png()).unwrap();
        let (first, already) = store_source(&data, &drop.join("cape.png"), 111).unwrap();
        assert!(!already && first == source_dir(&data).join("cape.png"));
        // The exact file again, and the same picture re-encoded under another name.
        assert_eq!(store_source(&data, &drop.join("cape.png"), 222).unwrap(), (first.clone(), true));
        let mut reencoded = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut reencoded, 40, 30);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_compression(png::Compression::Fast);
            enc.set_filter(png::FilterType::NoFilter);
            // Noise compresses to stored blocks either way; a text chunk makes the bytes differ for certain.
            enc.add_text_chunk("Comment".into(), "re-encoded".into()).unwrap();
            enc.write_header().unwrap().write_image_data(&a.rgba()).unwrap();
        }
        assert_ne!(reencoded, a.png());
        std::fs::write(drop.join("copy.png"), &reencoded).unwrap();
        assert_eq!(store_source(&data, &drop.join("copy.png"), 333).unwrap(), (first.clone(), true));
        // A different picture with the same name gets a stamped name.
        std::fs::write(drop.join("cape.png"), pic(40, 30, 2).png()).unwrap();
        assert_eq!(store_source(&data, &drop.join("cape.png"), 444).unwrap(), (source_dir(&data).join("444-cape.png"), false));
        assert_eq!(header_size(&a.png()), Some((40, 30)));
        assert_eq!(header_size(b"GIF89a\x10\x00\x20\x00"), Some((16, 32)));
        assert_eq!(header_size(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 11, 8, 0, 50, 0, 70, 3]), Some((70, 50)));
        assert_eq!(header_size(b"nope"), None);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_cloak_is_processed_exported_and_taken_off() {
        let data = temp("flow");
        let inst = data.join("instances").join("Main");
        let stored = source_dir(&data).join("mine.png");
        std::fs::create_dir_all(stored.parent().unwrap()).unwrap();
        let art = pic(300, 200, 7);
        std::fs::write(&stored, art.png()).unwrap();
        let mut cos = json!({ "customCloakEnabled": true, "customCloakStoredPath": stored.to_string_lossy(), "customCloakSourcePath": stored.to_string_lossy(), "cloakZoomPercent": 120, "cloakOffsetX": 5, "cloakOffsetY": -3 });
        let png = process_and_persist(&mut cos, &data).unwrap();
        assert_eq!(png, processed_dir(&data).join("current-cloak.png"));
        let written = Pic::from_image(&crate::exports::decode_png(&std::fs::read(&png).unwrap()).unwrap());
        assert_eq!(written, art, "the game's input is the raw picture, not framed");
        assert_eq!((format(&cos), text(&cos, "capeImagePath")), ("png", png.to_string_lossy().into_owned()));

        export_to_instance(&cos, &data, &inst).unwrap();
        let dir = inst.join("sourclient").join("cosmetics");
        assert!(dir.join("current-cloak.png").is_file() && !dir.join("current-cloak.gif").exists());
        let props = crate::exports::properties_load(&std::fs::read(dir.join("cloak.properties")).unwrap());
        let get = |k: &str| props.0.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone()).unwrap();
        assert_eq!((get("enabled"), get("zoomPercent"), get("offsetX"), get("offsetY"), get("cloakFormat")), ("true".into(), "120".into(), "5".into(), "-3".into(), "png".into()));
        assert_eq!(get("storedPath"), stored.to_string_lossy());

        write_durable_selection(&data, true, &stored.to_string_lossy(), 999);
        let mut fresh = json!({ "customCloakEnabled": false });
        assert!(adopt_durable_selection(&mut fresh, &data), "a pick made elsewhere is adopted");
        assert_eq!((flag(&fresh, "customCloakEnabled"), text(&fresh, "customCloakProcessedPath")), (true, png.to_string_lossy().into_owned()));
        assert!(!adopt_durable_selection(&mut fresh, &data), "and only once");
        write_durable_selection(&data, false, "", 1000);
        assert!(adopt_durable_selection(&mut fresh, &data) && !flag(&fresh, "customCloakEnabled"));

        clear_runtime_files(&inst).unwrap();
        assert!(!dir.join("current-cloak.png").exists());
        assert!(String::from_utf8_lossy(&std::fs::read(dir.join("cloak.properties")).unwrap()).contains("enabled=false"));

        let mut none = json!({});
        assert_eq!(process_and_persist(&mut none, &data).unwrap_err(), "No stored cloak image is selected.");
        let mut gone = json!({ "customCloakStoredPath": "C:\\nowhere\\x.png" });
        assert_eq!(process_and_persist(&mut gone, &data).unwrap_err(), "Stored cloak image is missing: C:\\nowhere\\x.png");
        let mut gold = json!({ "customCloakStoredPath": "gold:classic:rose:wrap" });
        assert_eq!(process_and_persist(&mut gold, &data).unwrap_err(), "Unknown Gold cloak: gold:classic:rose:wrap");
        std::fs::create_dir_all(gold_dir(&data)).unwrap();
        std::fs::write(gold_sheet(&data, "classic", "rose", "wrap"), pic(64, 32, 3).png()).unwrap();
        process_and_persist(&mut gold, &data).unwrap();
        assert_eq!(std::fs::read(&png).unwrap(), pic(64, 32, 3).png(), "a Gold sheet is copied as it is");
        let mut store = json!({ "customCloakStoredPath": "store:cloak_missing" });
        assert_eq!(process_and_persist(&mut store, &data).unwrap_err(), "Store cloak art is not downloaded: store:cloak_missing");
        let _ = std::fs::remove_dir_all(&data);
    }

    /// The worn cloak was one setting for every account, so a switch showed or uploaded the wrong one.
    #[test]
    fn each_account_keeps_its_own_cloak() {
        let data = temp("accounts");
        let (a, b) = ("a".repeat(32), "b".repeat(32));
        let png = processed_dir(&data).join("current-cloak.png");
        assert!(!claim(&data, &a, 1).unwrap(), "nothing to claim yet");
        write_durable_selection(&data, true, "gold:classic:rose:wrap", 1);
        std::fs::write(&png, b"A").unwrap();
        assert!(!claim(&data, &a, 2).unwrap());
        assert_eq!(owner(&data), a, "an old selection belongs to whoever is active");

        let mut cos = json!({});
        assert!(claim(&data, &b, 3).unwrap());
        assert!(!png.exists() && unset(&data) && owner(&data) == b);
        assert!(!adopt_durable_selection(&mut cos, &data), "B starts with no cloak");
        write_durable_selection(&data, true, "store:cloak_x", 4);
        std::fs::write(&png, b"B").unwrap();
        assert!(!unset(&data) && owner(&data) == b, "a real pick keeps its owner");

        assert!(claim(&data, &a, 5).unwrap());
        assert_eq!(std::fs::read(&png).unwrap(), b"A");
        assert!(adopt_durable_selection(&mut cos, &data));
        assert_eq!(text(&cos, "customCloakStoredPath"), "gold:classic:rose:wrap");
        assert!(claim(&data, &b, 6).unwrap());
        assert_eq!(std::fs::read(&png).unwrap(), b"B");
        assert!(!claim(&data, "not-a-uuid", 7).unwrap());
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn paths_compare_and_print_like_java() {
        assert!(same_path("C:\\Users\\x\\a.png", "c:/users/X/A.PNG"));
        assert!(!same_path("", "") && !same_path("C:\\a.png", "C:\\b.png"));
        assert!(same_path("gold:classic:rose:wrap", "GOLD:classic:rose:wrap"));
        assert_eq!(file_url("C:\\Users\\x\\my cape (1).png"), "file:///C:/Users/x/my%20cape%20(1).png");
        assert_eq!(file_url(""), "");
        assert_eq!((extension("a.b.GIF").as_str(), extension("none").as_str()), ("gif", ""));
        assert_eq!(store_verified(&std::env::temp_dir().join("x.gif"), b"abc", Some("00")).unwrap_err(), "store cloak art did not match its catalogue hash: x.gif");
        let face = sheet_face(&pic(128, 64, 1));
        assert_eq!((face.w, face.h), (20, 32));
    }
}
