//! The Cosmetics page's cloaks and store items. Files and pictures are `cloakfiles.rs` / `cloakimg.rs` /
//! `gif.rs`; this is the page: its actions, the catalogue and entitlements, and the commit path. Publishing
//! the cape to the backend (upload + screening) is capepub.rs.
//!
//! State: every change mutates a copy of `state.cosmetics` and writes the WHOLE object back
//! (`actions::set_many`). The commit re-reads the object before each write and copies over only the fields it
//! owns, so a slider moved while a commit runs is kept.

use crate::cloakfiles as files;
use crate::cloakimg::{self as img, Pic};
use base64::Engine;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

/// The still atlas scale (a settled preview) and the live-drag one. `CAPE_ATLAS_SCALE` / `LIVE_ATLAS_SCALE`.
const CAPE_ATLAS_SCALE: i32 = 16;
const LIVE_ATLAS_SCALE: i32 = 8;
/// Tile scale of an animated sheet. `SHEET_ATLAS_SCALE`.
const SHEET_ATLAS_SCALE: i32 = 8;
/// How many store faces the coming-soon card shows. `SHOP_PREVIEW`.
const SHOP_PREVIEW: usize = 8;
/// A burst of settled slider releases is ONE commit. `CLOAK_TRANSFORM_DEBOUNCE_MS`.
const DEBOUNCE_MS: u64 = 700;
pub const ACCESSORY_TYPES: [&str; 7] = ["wings", "hat", "bandana", "necklace", "glasses", "watch", "bracelet"];
/// The key the account's accessory fit rides under in `equipped`. `SourBackendService.FIT_KEY`.
const FIT_KEY: &str = "_fit";

#[derive(Default)]
pub struct Cloaks {
    catalog: Mutex<Option<Vec<Item>>>,
    catalog_loading: AtomicBool,
    owned: Mutex<Option<Owned>>,
    preview_gen: AtomicU64,
    preview_pending: Mutex<Option<PreviewAsk>>,
    preview_running: AtomicBool,
    store_preview_gen: AtomicU64,
    debounce_gen: AtomicU64,
    commit_lock: tokio::sync::Mutex<()>,
    art: Mutex<Option<(String, i64, Arc<Pic>)>>,
    gif: Mutex<Option<(String, i64, Arc<crate::gif::Gif>)>>,
    /// Set once the page asks `storecloak.data` with `lean`: from then on every store answer and
    /// push carries each accessory's model fingerprint (`mv`) instead of its model text, which the page fetches once
    /// with `storecloak.models`. The old page never sets it and keeps the full answer.
    lean: AtomicBool,
}

/// A short fingerprint of an accessory model's text (FNV-1a, 64-bit), so the page knows when a cached model is stale.
pub fn model_version(model: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in model.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// One catalogue row, as `SourBackendService.CatalogItem` reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub price_cents: i64,
    pub free: bool,
    pub on_sale: bool,
    pub art: Option<Art>,
    pub category: Option<String>,
    pub model: Option<String>,
    pub standing: Option<String>,
    /// When the store got it (ISO UTC, so text order is time order).
    pub added: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Art {
    pub gif: String,
    pub face: Option<String>,
    /// The animated face the website store plays (`faceGif`); the wardrobe card plays it on hover.
    pub face_gif: Option<String>,
    pub sha256: String,
}

impl Item {
    pub fn is_store_cloak(&self) -> bool {
        self.art.is_some() && self.kind == "cloak"
    }
    /// Free means free, whichever way the catalogue says it - but a zero price only while on sale.
    pub fn is_free(&self) -> bool {
        self.free || (self.on_sale && self.price_cents <= 0)
    }
}

/// What this account owns and has equipped (`OwnedCosmetics`); the fit string is kept under `_fit`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Owned {
    pub owned: Vec<String>,
    pub equipped: Vec<(String, String)>,
}

impl Owned {
    pub fn equipped(&self, kind: &str) -> Option<&str> {
        self.equipped.iter().find(|(k, _)| k == kind).map(|(_, v)| v.as_str())
    }
}

#[derive(Clone)]
struct PreviewAsk {
    generation: u64,
    skin_only: bool,
    animated: bool,
    path: String,
    zoom: i64,
    x: i64,
    y: i64,
}

// ---- parsing the backend's answers -----------------------------------------------------------------

/// `Jsons.string`: a string as is, a number or boolean as its text, anything else null.
fn jstring(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn jint(v: &Value, fallback: i64) -> i64 {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i32 as i64)).unwrap_or(fallback),
        Value::String(s) => s.trim().parse::<i32>().map(i64::from).unwrap_or(fallback),
        _ => fallback,
    }
}

/// `StoreArt.parse`: only the backend's own art route, and a real SHA-256.
pub fn parse_art(raw: &Value) -> Option<Art> {
    if !raw.is_object() {
        return None;
    }
    let gif = jstring(&raw["gif"])?;
    let sha = jstring(&raw["sha256"])?;
    if !gif.starts_with("/cosmetics/art/") || sha.chars().count() != 64 {
        return None;
    }
    let face = jstring(&raw["face"]).filter(|f| f.starts_with("/cosmetics/art/"));
    let face_gif = jstring(&raw["faceGif"]).filter(|f| f.starts_with("/cosmetics/art/"));
    Some(Art { gif, face, face_gif, sha256: sha })
}

/// Looks to try before they go on the store: `~/.sourclient/test-models.json`, `{"<item id>": "<model>"}`. Looked for only
/// where `dev-features.txt` has the line `test_models`.
pub fn test_models(home: &Path) -> Option<Map<String, Value>> {
    if !crate::registry::dev_feature(home, "test_models") {
        return None;
    }
    match serde_json::from_str(&std::fs::read_to_string(home.join(".sourclient").join("test-models.json")).ok()?) {
        Ok(Value::Object(m)) if !m.is_empty() => Some(m),
        _ => None,
    }
}

/// The catalogue with those models swapped in; every other byte stays, because the game reads it with a plain scanner.
pub fn with_test_models(body: String, test: Option<&Map<String, Value>>) -> String {
    let Some(test) = test else { return body };
    let rows = serde_json::from_str::<Value>(&body).unwrap_or(Value::Null);
    let mut out = body;
    for row in rows["items"].as_array().into_iter().flatten() {
        let (Some(id), Some(old)) = (row["id"].as_str(), row["model"].as_str()) else { continue };
        if let Some(new) = test.get(id).and_then(Value::as_str) {
            out = out.replacen(&format!("\"model\":{}", Value::from(old)), &format!("\"model\":{}", Value::from(new)), 1);
        }
    }
    out
}

/// `fetchCatalog`'s item list. Rows without an id are kept as Java keeps them (id null never matches).
pub fn parse_catalog(body: &str) -> Vec<Item> {
    let Ok(parsed) = serde_json::from_str::<Value>(body) else { return Vec::new() };
    let Some(items) = parsed["items"].as_array() else { return Vec::new() };
    items
        .iter()
        .map(|row| Item {
            id: jstring(&row["id"]).unwrap_or_default(),
            kind: jstring(&row["type"]).unwrap_or_default(),
            name: jstring(&row["name"]),
            description: jstring(&row["description"]),
            price_cents: jint(&row["priceCents"], 0),
            free: row["free"] == true,
            on_sale: row["onSale"] != false,
            art: parse_art(&row["art"]),
            category: jstring(&row["category"]),
            model: jstring(&row["model"]),
            standing: jstring(&row["standing"]),
            added: jstring(&row["added"]).unwrap_or_default(),
        })
        .collect()
}

/// `ownedFrom`.
pub fn parse_owned(body: &str) -> Owned {
    let parsed = serde_json::from_str::<Value>(body).unwrap_or(Value::Null);
    let mut out = Owned::default();
    if let Some(list) = parsed["owned"].as_array() {
        for v in list {
            if let Some(s) = jstring(v) {
                if !out.owned.contains(&s) {
                    out.owned.push(s);
                }
            }
        }
    }
    if let Some(map) = parsed["equipped"].as_object() {
        for (k, v) in map {
            if let Some(s) = jstring(v).filter(|s| !files::blank(s)) {
                out.equipped.push((k.clone(), s));
            }
        }
    }
    if let Some(fit) = jstring(&parsed["fit"]).filter(|s| !files::blank(s)) {
        out.equipped.retain(|(k, _)| k != FIT_KEY);
        out.equipped.push((FIT_KEY.into(), fit));
    }
    out
}

/// The equip request body.
pub fn equip_body(kind: &str, item: Option<&str>) -> String {
    json!({ "type": kind, "itemId": item }).to_string()
}

/// `setAccessoryFit`'s body: `{s,x,y,z}` at three decimals plus `w`, or null to reset.
pub fn fit_body(kind: &str, fit: Option<[f64; 5]>) -> String {
    let fit_json = match fit {
        None => "null".to_string(),
        Some(f) => format!("{{\"s\":{:.3},\"x\":{:.3},\"y\":{:.3},\"z\":{:.3},\"w\":{}}}", f[0], f[1], f[2], f[3], if f[4] > 0.5 { 1 } else { 0 }),
    };
    format!("{{\"type\":{},\"fit\":{fit_json}}}", Value::String(kind.into()))
}

/// The page's `{fit: [scale, x, y, z, otherWrist?]}`: four numbers or more, else a reset.
pub fn fit_of(raw: &Value) -> Option<[f64; 5]> {
    let list = raw.as_array().filter(|l| l.len() >= 4)?;
    let mut fit = [0.0; 5];
    for (i, slot) in fit.iter_mut().enumerate().take(4) {
        *slot = list[i].as_f64().unwrap_or(if i == 0 { 1.0 } else { 0.0 });
    }
    fit[4] = if list.len() > 4 && list[4].as_f64().is_some_and(|n| n > 0.5) { 1.0 } else { 0.0 };
    Some(fit)
}

/// `number(value, fallback)`: a number truncated, else the text parsed as a double, else the fallback.
pub fn number(v: Option<&Value>, fallback: i64) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().map(|i| i as i32 as i64).or_else(|| n.as_f64().map(|f| f as i32 as i64)).unwrap_or(fallback),
        Some(Value::String(s)) => crate::jjson::java_trim(s).parse::<f64>().map(|f| f as i32 as i64).unwrap_or(fallback),
        Some(Value::Bool(_)) | Some(Value::Null) | None => fallback,
        Some(other) => other.to_string().parse::<f64>().map(|f| f as i32 as i64).unwrap_or(fallback),
    }
}

/// `String.valueOf(request.getOrDefault(key, fallback))`.
fn sval(r: &Value, key: &str, fallback: &str) -> String {
    match r.get(key) {
        None => fallback.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) => "null".into(),
        Some(other) => other.to_string(),
    }
}

// ---- the page's answers, pure ---------------------------------------------------------------------

/// What the cloak page reads (`cloakData`). `library` is the folder, newest first.
pub fn cloak_view(cos: &Value, gold: bool, catalog: &[Item], lib_dir: &Path) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("ok".into(), json!(true));
    out.insert("enabled".into(), json!(files::flag(cos, "customCloakEnabled")));
    out.insert("gold".into(), json!(gold));
    out.insert("zoom".into(), json!(files::zoom(cos)));
    out.insert("offsetX".into(), json!(files::offset(cos, "cloakOffsetX")));
    out.insert("offsetY".into(), json!(files::offset(cos, "cloakOffsetY")));
    let selected = files::preview_path(cos);
    out.insert("selectedPath".into(), json!(selected));
    let name = if files::blank(&selected) {
        String::new()
    } else if files::is_gold(&selected) {
        files::gold_name(&selected)
    } else if files::is_store(&selected) {
        store_name(catalog, &selected)
    } else {
        files::file_name(Path::new(&selected))
    };
    out.insert("selectedName".into(), json!(name));
    out.insert("selectedUrl".into(), json!(files::file_url(&selected)));
    let mut rows: Vec<(i64, PathBuf)> = std::fs::read_dir(lib_dir)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_file() && files::CLOAK_EXTENSIONS.contains(&files::extension(&files::file_name(p)).as_str())).map(|p| (mtime(&p), p)).collect())
        .unwrap_or_default();
    // Newest first; a stable sort keeps the folder's own order for a tie.
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    let library: Vec<Value> = rows
        .iter()
        .map(|(_, p)| {
            let path = p.to_string_lossy().into_owned();
            let mut row = json!({ "path": path, "name": files::file_name(p), "url": files::file_url(&path), "active": files::same_path(&path, &selected) });
            if let Some(at) = cos["cloakTransforms"][path.as_str()].as_array().filter(|t| t.len() == 3) {
                row["at"] = json!(at);
            }
            row
        })
        .collect();
    out.insert("count".into(), json!(library.len()));
    out.insert("library".into(), Value::Array(library));
    // count after library
    let count = out.shift_remove("count").unwrap();
    out.insert("count".into(), count);
    out
}

/// `refused(message)`: the error, then the cloak data, so the page repaints from the truth.
pub fn refused_view(message: &str, cloak: Map<String, Value>) -> Value {
    let mut out = Map::new();
    out.insert("error".into(), json!(message));
    out.extend(cloak);
    Value::Object(out)
}

fn store_name(catalog: &[Item], stored: &str) -> String {
    files::store_item(stored)
        .and_then(|id| catalog.iter().find(|i| i.is_store_cloak() && i.id == id).cloned())
        .map(|i| i.name.unwrap_or_else(|| "null".into()))
        .unwrap_or_else(|| "Store cloak".into())
}

/// `goldCloakData`. `face(design, colour, edge)` and `sheet(...)` give data URIs (None = unreadable).
pub fn gold_view(cos: &Value, gold: bool, standing: &str, colour: &str, edge: &str, design: &str, extracted: bool, face: &dyn Fn(&str, &str, &str) -> Option<String>, sheet: &dyn Fn(&str, &str, &str) -> Option<String>) -> Value {
    let mut out = Map::new();
    out.insert("ok".into(), json!(true));
    out.insert("visible".into(), json!(files::any_gold_allowed(gold, standing)));
    out.insert("gold".into(), json!(gold));
    let worn = if files::flag(cos, "customCloakEnabled") { files::text(cos, "customCloakStoredPath") } else { String::new() };
    let worn_parts = files::gold_parse(&worn);
    out.insert("worn".into(), worn_parts.as_ref().map(|(d, c, e)| json!({ "design": d, "colour": c, "edge": e })).unwrap_or(Value::Null));
    let mut colours = Vec::new();
    let mut first_allowed: Option<&str> = None;
    for (id, name, swatch) in files::GOLD_COLOURS {
        if !files::colour_allowed(id, gold, standing) {
            continue;
        }
        first_allowed.get_or_insert(id);
        colours.push(json!({ "id": id, "name": name, "swatch": swatch, "role": files::is_role_colour(id) }));
    }
    out.insert("colours".into(), Value::Array(colours));
    out.insert("edges".into(), Value::Array(files::GOLD_EDGES.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect()));
    let c: Option<String> = if files::colour_allowed(colour, gold, standing) {
        Some(colour.to_string())
    } else if let Some((_, wc, _)) = worn_parts.as_ref().filter(|(_, wc, _)| files::colour_allowed(wc, gold, standing)) {
        Some(wc.clone())
    } else {
        first_allowed.map(str::to_string)
    };
    let e = if files::GOLD_EDGES.iter().any(|x| x.0 == edge) {
        edge.to_string()
    } else if let Some((_, _, we)) = &worn_parts {
        we.clone()
    } else {
        files::GOLD_EDGES[0].0.to_string()
    };
    out.insert("colour".into(), c.as_ref().map(|c| json!(c)).unwrap_or(Value::Null));
    out.insert("edge".into(), json!(e));
    let designs: Vec<Value> = files::GOLD_DESIGNS
        .iter()
        .map(|(id, name)| {
            let f = match (&c, extracted) {
                (Some(c), true) => face(id, c, &e).map(Value::String).unwrap_or(Value::Null),
                _ => Value::Null,
            };
            json!({ "id": id, "name": name, "face": f })
        })
        .collect();
    out.insert("designs".into(), Value::Array(designs));
    if let (Some(c), true) = (&c, extracted) {
        if files::GOLD_DESIGNS.iter().any(|d| d.0 == design) {
            out.insert("sheet".into(), sheet(design, c, &e).map(Value::String).unwrap_or(Value::Null));
        } else if let Some((wd, wc, we)) = worn_parts.as_ref().filter(|_| design.is_empty()) {
            // Cosmetics opens with no design named, and the 3D figure draws the worn Gold cloak from this sheet - so
            // without it an equipped Gold cloak would be missing from the figure until it was re-equipped.
            out.insert("sheet".into(), sheet(wd, wc, we).map(Value::String).unwrap_or(Value::Null));
        }
    }
    Value::Object(out)
}

/// The four newest items on sale (Home's News), ordered as the website's Latest row: a tie keeps the later row first.
fn newest(catalog: &[Item]) -> Vec<&Item> {
    let mut list: Vec<&Item> = catalog.iter().rev().filter(|i| i.on_sale && !i.is_free() && i.price_cents > 0 && !i.added.is_empty() && (i.is_store_cloak() || ACCESSORY_TYPES.contains(&i.kind.as_str()))).collect();
    list.sort_by(|a, b| b.added.cmp(&a.added));
    list.truncate(4);
    list
}

/// `storeCloakData` minus the background face fetch: (payload, items whose face is not on disk yet).
pub fn store_view(cos: &Value, catalog: &[Item], owns: &dyn Fn(&str) -> bool, owned: Option<&Owned>, data: &Path, base: &str, lean: bool) -> (Value, Vec<Item>) {
    let art_url = |p: &str| if base.is_empty() { Value::Null } else { json!(format!("{base}{p}")) };
    let mut out = Map::new();
    out.insert("ok".into(), json!(true));
    let worn = if files::flag(cos, "customCloakEnabled") { files::store_item(&files::text(cos, "customCloakStoredPath")) } else { None };
    out.insert("worn".into(), worn.map(Value::String).unwrap_or(Value::Null));
    let (mut mine, mut shop, mut need) = (Vec::new(), Vec::new(), Vec::new());
    let mut open = false;
    for item in catalog.iter().filter(|i| i.is_store_cloak()) {
        if item.on_sale && !item.is_free() && item.price_cents > 0 {
            open = true;
        }
        let face = files::store_face(data, &item.id);
        let on_disk = face.is_file();
        let face_url = if on_disk { json!(files::file_url(&face.to_string_lossy())) } else { item.art.as_ref().and_then(|a| a.face.as_deref()).map(art_url).unwrap_or(Value::Null) };
        let mut row = Map::new();
        row.insert("id".into(), json!(item.id));
        row.insert("name".into(), json!(item.name));
        row.insert("category".into(), json!(item.category.clone().unwrap_or_default()));
        row.insert("face".into(), face_url);
        if let Some(g) = item.art.as_ref().and_then(|a| a.face_gif.as_deref()) {
            row.insert("faceGif".into(), art_url(g));
        }
        if owns(&item.id) {
            row.insert("description".into(), json!(item.description));
            mine.push(Value::Object(row));
            if !on_disk {
                need.push(item.clone());
            }
        } else if shop.len() < SHOP_PREVIEW {
            shop.push(Value::Object(row));
        }
    }
    out.insert("owned".into(), Value::Array(mine));
    out.insert("shop".into(), Value::Array(shop));
    out.insert("open".into(), json!(open));
    out.insert("fresh".into(), Value::Array(newest(catalog).into_iter().map(|i| {
        let face = i.art.as_ref().and_then(|a| a.face.as_deref()).map(art_url).unwrap_or(Value::Null);
        json!({ "id": i.id, "name": i.name, "type": i.kind, "face": face })
    }).collect()));
    let mut acc = Map::new();
    let mut acc_worn = Map::new();
    for kind in ACCESSORY_TYPES {
        acc.insert(kind.into(), json!([]));
        acc_worn.insert(kind.into(), owned.and_then(|o| o.equipped(kind)).map(|s| json!(s)).unwrap_or(Value::Null));
    }
    let mut wings = Vec::new();
    for item in catalog {
        if !ACCESSORY_TYPES.contains(&item.kind.as_str()) || !owns(&item.id) {
            continue;
        }
        let model = item.model.clone().unwrap_or_default();
        let mut row = json!({
            "id": item.id,
            "name": item.name,
            "category": item.category.clone().unwrap_or_default(),
            "description": item.description,
            "face": art_url(&format!("/cosmetics/art/{}.face.png", item.id)),
        });
        // Lean: the model text was ~10 KB an item and ~3 MB of this answer on a big locker; the page fetches
        // it once with storecloak.models. The duplicate `wings` list nothing reads is dropped with it.
        if lean {
            row["mv"] = json!(if model.is_empty() { String::new() } else { model_version(&model) });
        } else {
            row["model"] = json!(model);
        }
        acc[&item.kind].as_array_mut().unwrap().push(row.clone());
        if item.kind == "wings" && !lean {
            wings.push(row);
        }
    }
    let wings_worn = acc_worn["wings"].clone();
    out.insert("acc".into(), Value::Object(acc));
    out.insert("accWorn".into(), Value::Object(acc_worn));
    out.insert("accFit".into(), json!(owned.and_then(|o| o.equipped(FIT_KEY)).unwrap_or("")));
    if !lean {
        out.insert("wings".into(), Value::Array(wings));
    }
    out.insert("wingsWorn".into(), wings_worn);
    (Value::Object(out), need)
}

/// `storeUpload`'s name rule: the file NAME only, never a path. Err = the refusal.
pub fn upload_name(name: &str) -> Result<String, String> {
    let unified = name.replace('\\', "/");
    let safe = crate::jjson::java_trim(unified.rsplit('/').next().unwrap_or("")).to_string();
    if safe.is_empty() || safe.starts_with('.') {
        return Err("That file has no usable name.".into());
    }
    if !files::CLOAK_EXTENSIONS.contains(&files::extension(&safe).as_str()) {
        return Err("Cloaks must be a PNG, GIF, JPG or WEBP image.".into());
    }
    Ok(safe)
}

/// Is this a file inside the library folder (`inCloakFolder`)?
pub fn in_folder(path: &str, dir: &Path) -> bool {
    if files::blank(path) || files::is_built_in(path) {
        return false;
    }
    let norm = |p: &Path| {
        let absolute = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(p) };
        crate::launch::jpath(&absolute.to_string_lossy()).to_lowercase()
    };
    let (file, dir) = (norm(Path::new(path)), norm(dir));
    let prefix = format!("{}{}", dir.trim_end_matches(crate::launch::SEP), crate::launch::SEP);
    (file == dir || file.starts_with(&prefix)) && Path::new(path).is_file()
}

// ---- the pictures ---------------------------------------------------------------------------------

fn uri(pic: &Pic) -> String {
    crate::heads::data_uri(&pic.png())
}

fn read_png(path: &Path) -> Option<Pic> {
    let bytes = std::fs::read(path).ok()?;
    crate::exports::decode_png(&bytes).map(|i| Pic::from_image(&i))
}

fn mtime(path: &Path) -> i64 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// The decoded cloak source, kept between asks (keyed on path + timestamp).
fn cloak_art(c: &Cloaks, path: &str) -> Option<Arc<Pic>> {
    let stamp = mtime(Path::new(path));
    if let Some((p, s, art)) = c.art.lock().unwrap().as_ref() {
        if p == path && *s == stamp {
            return Some(art.clone());
        }
    }
    let bytes = std::fs::read(path).ok()?;
    let pic = if files::extension(path) == "gif" { crate::gif::first_frame(&bytes).ok()? } else { img::read_upright(&bytes)? };
    let art = Arc::new(pic);
    *c.art.lock().unwrap() = Some((path.to_string(), stamp, art.clone()));
    Some(art)
}

fn gif_frames(c: &Cloaks, path: &str) -> Option<Arc<crate::gif::Gif>> {
    let stamp = mtime(Path::new(path));
    if let Some((p, s, g)) = c.gif.lock().unwrap().as_ref() {
        if p == path && *s == stamp {
            return Some(g.clone());
        }
    }
    let gif = Arc::new(crate::gif::read(&std::fs::read(path).ok()?).ok()?);
    *c.gif.lock().unwrap() = Some((path.to_string(), stamp, gif.clone()));
    Some(gif)
}

fn delays(g: &crate::gif::Gif) -> Vec<Option<i32>> {
    g.delays_ms.iter().map(|d| Some(*d)).collect()
}

/// A downloaded store cloak for the 3D stage (`storeCloakArt`). None = the art is not on disk.
fn store_art(c: &Cloaks, data: &Path, item: &str, animated: bool) -> Option<Map<String, Value>> {
    let gif = files::store_gif(data, item);
    if !gif.is_file() {
        return None;
    }
    let seq = gif_frames(c, &gif.to_string_lossy())?;
    let first = seq.frames.first()?;
    let mut out = Map::new();
    out.insert("cape".into(), json!(uri(&img::finished_atlas(first, CAPE_ATLAS_SCALE, true))));
    if animated && seq.frames.len() > 1 {
        let d = delays(&seq);
        let s = img::sample_gif(seq.frames.len(), &d, img::gif_loop_ms(&d), img::SHEET_MAX_FRAMES);
        let frames: Vec<Pic> = s.frames.iter().map(|&i| seq.frames[i].clone()).collect();
        out.insert("capeSheet".into(), json!(uri(&img::compose_finished_sheet(&frames, SHEET_ATLAS_SCALE, s.cols))));
        out.insert("capeCols".into(), json!(s.cols));
        out.insert("capeFrames".into(), json!(frames.len()));
        out.insert("capeDelayMs".into(), json!(s.delay_ms));
    }
    Some(out)
}

/// The cape half of a preview (`capePayload`), for an enabled view of `path` framed `zoom/x/y`.
fn cape_payload(c: &Cloaks, data: &Path, catalog: &[Item], notes: &mut Vec<String>, animated: bool, path: &str, zoom: i64, x: i64, y: i64) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("cape".into(), Value::Null);
    out.insert("capeName".into(), json!(""));
    if files::is_gold(path) {
        match files::gold_sheet_of(data, path).and_then(|s| read_png(&s)) {
            Some(atlas) => {
                out.insert("cape".into(), json!(uri(&atlas)));
                out.insert("capeName".into(), json!(files::gold_name(path)));
            }
            None => notes.push("That Gold cloak couldn’t be read.".into()),
        }
        return out;
    }
    if files::is_store(path) {
        match files::store_item(path).and_then(|item| store_art(c, data, &item, animated)) {
            Some(art) => {
                out.extend(art);
                out.insert("capeName".into(), json!(store_name(catalog, path)));
            }
            None => notes.push("That store cloak is still downloading.".into()),
        }
        return out;
    }
    if files::blank(path) {
        notes.push("No cloak picked yet. Drop an image into Custom cloak and it appears here.".into());
        return out;
    }
    let Some(art) = cloak_art(c, path) else {
        notes.push("That cloak image couldn’t be read.".into());
        return out;
    };
    let matte = img::average_colour(&art);
    let (z, ox, oy) = (zoom as i32, x as i32, y as i32);
    let framed = img::frame_for_cape(&art, z, ox, oy, matte, img::WALL_STAGE_W);
    out.insert("cape".into(), json!(uri(&img::cape_atlas(&framed, if animated { CAPE_ATLAS_SCALE } else { LIVE_ATLAS_SCALE }))));
    out.insert("capeName".into(), json!(files::file_name(Path::new(path))));
    if animated && files::extension(path) == "gif" {
        if let Some(gif) = gif_frames(c, path).filter(|g| g.frames.len() >= 2) {
            let d = delays(&gif);
            let s = img::sample_gif(gif.frames.len(), &d, img::gif_loop_ms(&d), img::SHEET_MAX_FRAMES);
            let framed: Vec<Pic> = s.frames.iter().map(|&i| img::frame_for_cape(&gif.frames[i], z, ox, oy, matte, img::WALL_STAGE_W)).collect();
            out.insert("capeSheet".into(), json!(uri(&img::compose_atlas_sheet(&framed, SHEET_ATLAS_SCALE, s.cols))));
            out.insert("capeCols".into(), json!(s.cols));
            out.insert("capeFrames".into(), json!(framed.len()));
            out.insert("capeDelayMs".into(), json!(s.delay_ms));
        }
    }
    out.insert("matte".into(), json!(format!("#{:06x}", matte & 0xFF_FFFF)));
    out
}

// ---- the actions -----------------------------------------------------------------------------------

pub async fn handle(app: &AppHandle, action: &str, r: &Value) -> Option<Result<String, String>> {
    if !crate::accounts::enabled() {
        return None;
    }
    let ok = json!({ "ok": true }).to_string();
    let answer: Value = match action {
        "cloak.data" => Value::Object(cloak_data(app).await),
        "cloak.setEnabled" => {
            let on = r["on"] == true;
            let (gold, _) = gold_and_standing(app).await;
            let mut cos = cosmetics(app);
            if on && !files::wearing_custom(&cos) && !gold {
                return Some(Ok(refused(app, &files::gold_message("Custom cloaks")).await));
            }
            cos["customCloakEnabled"] = json!(on);
            save(app, cos).await;
            commit_soon(app);
            Value::Object(cloak_data(app).await)
        }
        "cloak.select" => {
            let (gold, _) = gold_and_standing(app).await;
            let mut cos = cosmetics(app);
            match files::select_stored(&mut cos, &sval(r, "path", ""), gold) {
                Err(message) => return Some(Ok(refused(app, &message).await)),
                Ok(changed) => {
                    if changed {
                        save(app, cos).await;
                    }
                }
            }
            commit_soon(app);
            Value::Object(cloak_data(app).await)
        }
        "cloak.transform" => {
            let mut cos = cosmetics(app);
            let z = number(r.get("zoom"), files::zoom(&cos));
            let x = number(r.get("x"), files::offset(&cos, "cloakOffsetX"));
            let y = number(r.get("y"), files::offset(&cos, "cloakOffsetY"));
            cos["cloakZoomPercent"] = json!(z);
            cos["cloakOffsetX"] = json!(x);
            cos["cloakOffsetY"] = json!(y);
            let stored = files::text(&cos, "customCloakStoredPath");
            files::remember_transform(&mut cos, &stored);
            save(app, cos).await;
            if r["live"] != true {
                commit_debounced(app);
            }
            Value::Object(cloak_data(app).await)
        }
        "cloak.upload" => match upload(app, &sval(r, "name", ""), &sval(r, "data", "")).await {
            Err(message) => return Some(Ok(refused(app, &message).await)),
            Ok(()) => {
                commit_soon(app);
                Value::Object(cloak_data(app).await)
            }
        },
        "cloak.delete" => match delete(app, &sval(r, "path", "")).await {
            Err(message) => return Some(Ok(refused(app, &message).await)),
            Ok(()) => Value::Object(cloak_data(app).await),
        },
        "cloak.clear" => {
            let mut cos = cosmetics(app);
            files::reset_state(&mut cos, false);
            save(app, cos).await;
            commit_soon(app);
            Value::Object(cloak_data(app).await)
        }
        "cloak.openFolder" => {
            let dir = files::source_dir(&data_dir(app));
            if let Err(e) = std::fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|_| crate::profiles::open_folder(&dir)) {
                toast(app, &format!("Couldn’t open that folder: {e}"));
            }
            return Some(Ok(ok));
        }
        "goldcloak.data" => {
            adopt_in_game_pick(app).await;
            gold_data(app, &sval(r, "colour", ""), &sval(r, "edge", ""), &sval(r, "design", "")).await
        }
        "goldcloak.equip" => {
            let (design, colour, edge) = (sval(r, "design", ""), sval(r, "colour", ""), sval(r, "edge", ""));
            let id = files::gold_id(&design, &colour, &edge);
            if files::gold_parse(&id).is_none() {
                return Some(Ok(refused(app, "That cloak doesn’t exist.").await));
            }
            let (gold, standing) = gold_and_standing(app).await;
            if !files::colour_allowed(&colour, gold, &standing) {
                let message = if files::is_role_colour(&colour) {
                    let name = files::GOLD_COLOURS.iter().find(|c| c.0 == colour).map(|c| c.1).unwrap_or("");
                    format!("That colour belongs to the {name} role.")
                } else {
                    files::gold_message("Gold cloaks")
                };
                return Some(Ok(refused(app, &message).await));
            }
            let mut cos = cosmetics(app);
            files::wear_built_in(&mut cos, &id);
            save(app, cos).await;
            commit_soon(app);
            gold_data(app, &colour, &edge, &design).await
        }
        "goldcloak.unequip" => {
            let mut cos = cosmetics(app);
            if files::is_gold(&files::text(&cos, "customCloakStoredPath")) {
                cos["customCloakEnabled"] = json!(false);
                save(app, cos).await;
                commit_soon(app);
            }
            gold_data(app, "", "", "").await
        }
        "storecloak.data" => {
            if r["lean"] == true {
                app.state::<Cloaks>().lean.store(true, Ordering::Relaxed);
            }
            adopt_in_game_pick(app).await;
            ensure_catalog(app);
            ensure_owned(app);
            store_data(app, true)
        }
        "storecloak.equip" => {
            let item_id = sval(r, "id", "");
            let Some(item) = store_item(app, &item_id) else { return Some(Ok(refused(app, "That cloak isn’t in the store.").await)) };
            if !owns(app, &item_id) {
                return Some(Ok(refused(app, "You don’t own this cloak.").await));
            }
            let a = app.clone();
            let id = item_id.clone();
            tauri::async_runtime::spawn(async move {
                if !ensure_store_art(&a, &item).await {
                    toast(&a, "That cloak couldn’t be downloaded. Check your connection and try again.");
                    return;
                }
                let mut cos = cosmetics(&a);
                files::wear_built_in(&mut cos, &format!("{}{id}", files::STORE_PREFIX));
                save(&a, cos).await;
                commit_soon(&a);
                if let Some(result) = entitlements_post(&a, "equip", equip_body("cloak", Some(&id))).await {
                    *a.state::<Cloaks>().owned.lock().unwrap() = Some(result);
                }
                push_store(&a, true);
            });
            let mut payload = store_data(app, true);
            payload["equipping"] = json!(item_id);
            payload
        }
        "storecloak.unequip" => {
            let mut cos = cosmetics(app);
            if files::is_store(&files::text(&cos, "customCloakStoredPath")) {
                cos["customCloakEnabled"] = json!(false);
                save(app, cos).await;
                commit_soon(app);
                let a = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(result) = entitlements_post(&a, "equip", equip_body("cloak", None)).await {
                        *a.state::<Cloaks>().owned.lock().unwrap() = Some(result);
                    }
                });
            }
            store_data(app, true)
        }
        "storeacc.equip" => {
            let kind = sval(r, "type", "");
            let item = match &r["id"] {
                Value::Null => None,
                Value::String(s) => Some(s.clone()),
                other => Some(other.to_string()),
            };
            if !ACCESSORY_TYPES.contains(&kind.as_str()) {
                return Some(Ok(with_error(store_data(app, true), "Unknown cosmetic slot.")));
            }
            if item.as_deref().is_some_and(|i| !owns(app, i)) {
                return Some(Ok(with_error(store_data(app, true), "You don’t own this cosmetic.")));
            }
            let a = app.clone();
            tauri::async_runtime::spawn(async move {
                match entitlements_post(&a, "equip", equip_body(&kind, item.as_deref())).await {
                    None => toast(&a, "That change couldn’t be saved. Check you’re signed in and online."),
                    Some(result) => {
                        *a.state::<Cloaks>().owned.lock().unwrap() = Some(result);
                        push_store(&a, true);
                    }
                }
            });
            store_data(app, true)
        }
        "storeacc.fit" => {
            let kind = sval(r, "type", "");
            if !ACCESSORY_TYPES.contains(&kind.as_str()) {
                return Some(Ok(with_error(store_data(app, true), "Unknown cosmetic slot.")));
            }
            let fit = fit_of(&r["fit"]);
            let a = app.clone();
            tauri::async_runtime::spawn(async move {
                match entitlements_post(&a, "fit", fit_body(&kind, fit)).await {
                    None => toast(&a, "That fit couldn’t be saved. Check you’re signed in and online."),
                    Some(result) => {
                        *a.state::<Cloaks>().owned.lock().unwrap() = Some(result);
                        push_store(&a, true);
                    }
                }
            });
            return Some(Ok(ok));
        }
        // You > Logo mark. Always asked fresh: only the full entitlements answer says which roles the account has.
        "cloak.marks" => mark_data(app).await.unwrap_or_else(|| json!({ "error": "Couldn’t load your logo marks. Check your connection and try again." })),
        "cloak.markPick" => {
            let id = sval(r, "id", "");
            let saved = match account_uuid(app) {
                Some(uuid) if cosmetic_word(&id) => entitlements_post(app, "name-color", json!({ "colorId": id }).to_string()).await.map(|_| uuid),
                _ => None,
            };
            let Some(uuid) = saved else { return Some(Ok(json!({ "error": "Couldn’t change your logo mark. Try again." }).to_string())) };
            crate::ingame::picked_mark_here(&data_dir(app), &uuid);
            crate::friends::refresh_own_badge(app, &uuid);
            mark_data(app).await.unwrap_or_else(|| json!({ "ok": true, "equipped": id, "explicit": true }))
        }
        "storecloak.models" => {
            // The model text of the owned accessories named (see `lean`): { models: { id: { mv, model } } }.
            let ids: Vec<String> = r["ids"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let mut models = Map::new();
            for item in catalog(app) {
                if !ACCESSORY_TYPES.contains(&item.kind.as_str()) || !ids.contains(&item.id) || !owns(app, &item.id) {
                    continue;
                }
                let model = item.model.clone().unwrap_or_default();
                models.insert(item.id.clone(), json!({ "mv": model_version(&model), "model": model }));
            }
            json!({ "ok": true, "models": models })
        }
        "storecloak.preview" => {
            store_preview(app, sval(r, "id", ""));
            return Some(Ok(ok));
        }
        "cosmetics.preview" => {
            preview(app, r);
            return Some(Ok(ok));
        }
        _ => return None,
    };
    Some(Ok(answer.to_string()))
}

fn with_error(mut payload: Value, message: &str) -> String {
    payload["error"] = json!(message);
    payload.to_string()
}

async fn refused(app: &AppHandle, message: &str) -> String {
    refused_view(message, cloak_data(app).await).to_string()
}

async fn cloak_data(app: &AppHandle) -> Map<String, Value> {
    let (gold, _) = gold_and_standing(app).await;
    let catalog = catalog(app);
    cloak_view(&cosmetics(app), gold, &catalog, &files::source_dir(&data_dir(app)))
}

async fn gold_data(app: &AppHandle, colour: &str, edge: &str, design: &str) -> Value {
    let (gold, standing) = gold_and_standing(app).await;
    let data = data_dir(app);
    let extracted = gold_ready(&data).await;
    let cos = cosmetics(app);
    let d = data.clone();
    let face = move |design: &str, colour: &str, edge: &str| read_png(&files::gold_sheet(&d, design, colour, edge)).map(|s| uri(&files::sheet_face(&s)));
    let d2 = data.clone();
    let sheet = move |design: &str, colour: &str, edge: &str| read_png(&files::gold_sheet(&d2, design, colour, edge)).map(|s| uri(&s));
    let (colour, edge, design) = (colour.to_string(), edge.to_string(), design.to_string());
    tauri::async_runtime::spawn_blocking(move || gold_view(&cos, gold, &standing, &colour, &edge, &design, extracted, &face, &sheet)).await.unwrap_or_else(|_| json!({ "ok": true }))
}

/// The Gold sheets on disk, written out the first time anything asks.
async fn gold_ready(data: &Path) -> bool {
    let all_there = files::GOLD_DESIGNS.iter().all(|d| files::GOLD_COLOURS.iter().all(|c| files::GOLD_EDGES.iter().all(|e| files::gold_sheet(data, d.0, c.0, e.0).is_file())));
    if all_there {
        return true;
    }
    // From the sheets built into this exe (prepare.rs).
    let data = data.to_path_buf();
    tauri::async_runtime::spawn_blocking(move || crate::prepare::gold_cloaks(&data)).await.map(|r| r.is_ok()).unwrap_or(false)
}

/// The page loads cloak art from the data folder through the asset protocol, whose static scope is `$HOME`:
/// a data folder moved to another drive (Settings > data directory) would show every cloak blank.
fn allow_art(app: &AppHandle, data: &Path) {
    let scope = app.asset_protocol_scope();
    for dir in [files::store_dir(data), files::gold_dir(data), files::source_dir(data), files::processed_dir(data)] {
        let _ = scope.allow_directory(&dir, false);
    }
}

fn store_data(app: &AppHandle, fetch_faces: bool) -> Value {
    let catalog = catalog(app);
    let owned = app.state::<Cloaks>().owned.lock().unwrap().clone();
    let data = data_dir(app);
    allow_art(app, &data);
    let base = base_url(app);
    let a = app.clone();
    let lean = app.state::<Cloaks>().lean.load(Ordering::Relaxed);
    let (payload, need) = store_view(&cosmetics(app), &catalog, &|id| owns(&a, id), owned.as_ref(), &data, &base, lean);
    if fetch_faces && !need.is_empty() {
        let a = app.clone();
        tauri::async_runtime::spawn(async move {
            for item in &need {
                ensure_store_face(&a, item).await;
            }
            push_store(&a, false);
        });
    }
    payload
}

fn push_store(app: &AppHandle, fetch_faces: bool) {
    let mut payload = json!({ "type": "storecloak" });
    if let Value::Object(map) = store_data(app, fetch_faces) {
        payload.as_object_mut().unwrap().extend(map);
    }
    push(app, payload);
}

async fn push_cloak(app: &AppHandle) {
    let mut payload = Map::new();
    payload.insert("type".into(), json!("cloak"));
    payload.extend(cloak_data(app).await);
    push(app, Value::Object(payload));
}

/// `adopt_in_game_pick` from a plain thread (the in-game poller's cape republish).
pub fn adopt_in_game_pick_blocking(app: &AppHandle) {
    tauri::async_runtime::block_on(adopt_in_game_pick(app));
}

/// The shared cloak files and the launcher's own cosmetics state follow the active account.
pub async fn follow_account(app: &AppHandle) {
    let cloaks = app.state::<Cloaks>();
    let _one = cloaks.commit_lock.lock().await;
    let mut cos = cosmetics(app);
    if claim_active(app, &mut cos) {
        save(app, cos).await;
    }
}

/// True = the files changed hands and `cos` now describes the active account's own pick.
fn claim_active(app: &AppHandle, cos: &mut Value) -> bool {
    let data = data_dir(app);
    let Some(uuid) = account_uuid(app).and_then(|u| crate::bsession::normalize_uuid(&u)) else { return false };
    match files::claim(&data, &uuid, now_ms()) {
        Ok(true) => {
            files::reset_state(cos, true);
            files::adopt_durable_selection(cos, &data);
            true
        }
        Ok(false) => false,
        Err(e) => {
            crate::slog!("[cloak] could not switch the saved cloak to {uuid}: {e}");
            false
        }
    }
}

/// A cloak picked IN GAME: adopt the durable selection and save it.
async fn adopt_in_game_pick(app: &AppHandle) {
    let mut cos = cosmetics(app);
    if files::adopt_durable_selection(&mut cos, &data_dir(app)) {
        save(app, cos).await;
    }
}

async fn upload(app: &AppHandle, name: &str, encoded: &str) -> Result<(), String> {
    let safe = upload_name(name)?;
    if files::blank(encoded) {
        return Err("That file came through empty.".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(encoded.trim()).map_err(|_| "That file couldn’t be read.".to_string())?;
    let scratch = std::env::temp_dir().join(format!("sour-cloak-{}-{}", std::process::id(), now_ms()));
    let result = (|| {
        std::fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;
        let file = scratch.join(&safe);
        std::fs::write(&file, &bytes).map_err(|e| e.to_string())?;
        files::store_source(&data_dir(app), &file, now_ms())
    })();
    let _ = std::fs::remove_dir_all(&scratch);
    let (stored, already) = result.map_err(|e| format!("Couldn’t store cloak image: {e}"))?;
    if already {
        push(app, json!({
            "type": "cloak.notice",
            "title": "That cloak is already added",
            "message": format!("“{}” is already in your library and is now selected.", files::file_name(&stored)),
        }));
    }
    let (gold, _) = gold_and_standing(app).await;
    let mut cos = cosmetics(app);
    if files::select_stored(&mut cos, &stored.to_string_lossy(), gold)? {
        save(app, cos).await;
    }
    Ok(())
}

async fn delete(app: &AppHandle, path: &str) -> Result<(), String> {
    if files::blank(path) {
        return Err("No cloak was selected.".into());
    }
    let mut cos = cosmetics(app);
    let was_active = files::same_path(path, &files::text(&cos, "customCloakStoredPath"));
    files::forget_transform(&mut cos, path);
    let file = Path::new(path);
    if file.exists() {
        std::fs::remove_file(file).map_err(|e| format!("Couldn’t delete cloak file: {e}"))?;
    }
    if was_active {
        files::reset_state(&mut cos, false);
    }
    save(app, cos).await;
    if was_active {
        commit_soon(app);
    }
    Ok(())
}

// ---- the commit -------------------------------------------------------------------------------------

/// An immediate commit, which also cancels a pending debounced one.
fn commit_soon(app: &AppHandle) {
    app.state::<Cloaks>().debounce_gen.fetch_add(1, Ordering::SeqCst);
    let a = app.clone();
    tauri::async_runtime::spawn(async move { commit(&a).await });
}

fn commit_debounced(app: &AppHandle) {
    let generation = app.state::<Cloaks>().debounce_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(DEBOUNCE_MS)).await;
        if a.state::<Cloaks>().debounce_gen.load(Ordering::SeqCst) == generation {
            commit(&a).await;
        }
    });
}

/// The fields the commit itself writes; everything else in the object is whatever the page set meanwhile.
const COMMIT_FIELDS: [&str; 4] = ["customCloakFormat", "customCloakProcessedPath", "capeImagePath", "capeEnabled"];

/// `commitCloakAsync`: process -> save -> screen -> apply or withdraw -> push `cloak`. Commits run one at a time.
async fn commit(app: &AppHandle) {
    let cloaks = app.state::<Cloaks>();
    let _one = cloaks.commit_lock.lock().await;
    let data = data_dir(app);
    let mut cos = cosmetics(app);
    let enabled = files::flag(&cos, "customCloakEnabled");
    let wearing = enabled && !files::blank(&files::text(&cos, "customCloakStoredPath"));
    let instance = instance_dir(app);
    if wearing {
        let (d, mut c) = (data.clone(), cos.clone());
        match tauri::async_runtime::spawn_blocking(move || files::process_and_persist(&mut c, &d).map(|_| c)).await {
            Ok(Ok(processed)) => cos = processed,
            Ok(Err(e)) => return toast(app, &format!("Couldn’t save cloak: {e}")),
            Err(e) => return toast(app, &format!("Couldn’t save cloak: {e}")),
        }
    } else if !enabled {
        cos["capeEnabled"] = json!(false);
        cos["capeImagePath"] = json!("");
        cos["customCloakProcessedPath"] = json!("");
        if let Some(instance) = &instance {
            if let Err(e) = files::clear_runtime_files(instance) {
                return toast(app, &format!("Couldn’t save cloak: {e}"));
            }
        }
        files::write_durable_selection(&data, false, "", now_ms());
    }
    save_fields(app, &cos).await;
    let refused = screen(app).await;
    if wearing {
        let stored = files::text(&cos, "customCloakStoredPath");
        if refused {
            // Withdraw it: the FILE stays in the library, wearing it does not.
            cos["capeEnabled"] = json!(false);
            cos["capeImagePath"] = json!("");
            cos["customCloakProcessedPath"] = json!("");
            if let Some(instance) = &instance {
                if let Err(e) = files::clear_runtime_files(instance) {
                    toast(app, &format!("Couldn’t remove the refused cloak: {e}"));
                }
            }
            files::write_durable_selection(&data, false, "", now_ms());
        } else {
            cos["capeEnabled"] = json!(true);
            if let Some(instance) = &instance {
                if let Err(e) = files::export_to_instance(&cos, &data, instance) {
                    toast(app, &format!("Couldn’t apply cloak: {e}"));
                }
            }
            files::write_durable_selection(&data, true, &stored, now_ms());
        }
        save_fields(app, &cos).await;
    }
    push_cloak(app).await;
}

/// Publish and screen the cape; true = refused. Anything else (no answer, offline) is not.
async fn screen(app: &AppHandle) -> bool {
    screen_here(app).await
}

/// [`screen`] (`screenCape`): the "checking" dialog only once real screening starts, the verdict when it
/// is worth showing, and a dialog this opened is closed again on a skip - never one the player opened meanwhile.
async fn screen_here(app: &AppHandle) -> bool {
    let a = app.clone();
    let ran = tauri::async_runtime::spawn_blocking(move || {
        let mut announced = false;
        let outcome = crate::capepub::screen(&a, &mut || {
            if !announced {
                announced = true;
                push(&a, json!({ "type": "cape.check", "phase": "checking" }));
            }
        });
        (outcome, announced)
    })
    .await;
    let Ok((outcome, announced)) = ran else { return false };
    let (title, message, level, refused) = crate::capepub::verdict_text(outcome);
    if outcome != crate::capepub::Outcome::Skipped {
        push(app, json!({ "type": "cape.check", "phase": "done", "status": crate::capepub::status_name(outcome),
            "title": title, "message": message, "refused": refused, "level": level }));
    } else if announced {
        push(app, json!({ "type": "cape.check", "phase": "cancelled" }));
    }
    refused
}

// ---- previews -------------------------------------------------------------------------------------

/// The editor's draft on the player's skin. One at a time, newest wins.
fn preview(app: &AppHandle, r: &Value) {
    let cloaks = app.state::<Cloaks>();
    let cos = cosmetics(app);
    let mut path = sval(r, "path", "");
    if !files::blank(&path) && !files::same_path(&path, &files::preview_path(&cos)) && !in_folder(&path, &files::source_dir(&data_dir(app))) {
        path = String::new();
    }
    let ask = PreviewAsk {
        generation: cloaks.preview_gen.fetch_add(1, Ordering::SeqCst) + 1,
        skin_only: r["skinOnly"] == true,
        animated: r["live"] != true,
        path,
        zoom: number(r.get("zoom"), files::zoom(&cos)),
        x: number(r.get("x"), files::offset(&cos, "cloakOffsetX")),
        y: number(r.get("y"), files::offset(&cos, "cloakOffsetY")),
    };
    *cloaks.preview_pending.lock().unwrap() = Some(ask);
    if cloaks.preview_running.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
        let a = app.clone();
        tauri::async_runtime::spawn_blocking(move || drain_previews(&a));
    }
}

fn drain_previews(app: &AppHandle) {
    let cloaks = app.state::<Cloaks>();
    loop {
        let next = cloaks.preview_pending.lock().unwrap().take();
        let Some(ask) = next else {
            cloaks.preview_running.store(false, Ordering::SeqCst);
            // An ask that landed between the empty read and the flag going down would be stranded.
            if cloaks.preview_pending.lock().unwrap().is_none() || cloaks.preview_running.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                return;
            }
            continue;
        };
        if ask.generation != cloaks.preview_gen.load(Ordering::SeqCst) {
            continue;
        }
        let mut payload = Map::new();
        payload.insert("type".into(), json!("cosmetics.preview"));
        // Which cloak and framing this answers: the page can have asked for another one since.
        payload.insert("path".into(), json!(ask.path));
        payload.insert("at".into(), json!([ask.zoom, ask.x, ask.y]));
        let mut notes = Vec::new();
        put_skin(app, &mut payload, &mut notes);
        if ask.skin_only {
            payload.insert("cape".into(), Value::Null);
        } else if files::blank(&ask.path) {
            payload.insert("cape".into(), Value::Null);
            notes.push("No cloak picked yet. Pick one below or drop an image in.".into());
        } else {
            let catalog = catalog(app);
            payload.extend(cape_payload(&cloaks, &data_dir(app), &catalog, &mut notes, ask.animated, &ask.path, ask.zoom, ask.x, ask.y));
        }
        payload.insert("reason".into(), json!(notes.join(" ")));
        if ask.generation == cloaks.preview_gen.load(Ordering::SeqCst) {
            push(app, Value::Object(payload));
        }
    }
}

fn put_skin(app: &AppHandle, payload: &mut Map<String, Value>, notes: &mut Vec<String>) {
    let account = active(app);
    let uuid = account.as_ref().map(|a| a["uuid"].as_str().unwrap_or("").to_string()).filter(|u| !u.is_empty());
    match uuid.as_deref().and_then(|u| crate::skin::skin_blocking(app, u)) {
        Some((png, slim)) => {
            payload.insert("skin".into(), json!(crate::heads::data_uri(&png)));
            payload.insert("slim".into(), json!(slim));
        }
        None => {
            payload.insert("skin".into(), crate::skin::local_default_skin(&data_dir(app)).map(|p| json!(crate::heads::data_uri(&p))).unwrap_or(Value::Null));
            payload.insert("slim".into(), json!(false));
            notes.push(if account.is_none() { "Sign in to see your own skin here." } else { "Couldn’t load your skin from Mojang. Showing the default skin." }.into());
        }
    }
}

/// `storePreviewAsync`: an owned store cloak's 3D preview, pushed as `storecloak.preview`.
fn store_preview(app: &AppHandle, item_id: String) {
    let generation = app.state::<Cloaks>().store_preview_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        // storecloak.data starts the catalogue and entitlement reads in the background and answers at once, so a
        // preview asked straight after it used to find neither and return silently - and the page asks only once
        // per cloak. Wait for both reads (up to 10 s) before deciding.
        for _ in 0..40 {
            let c = a.state::<Cloaks>();
            if c.catalog.lock().unwrap().is_some() && c.owned.lock().unwrap().is_some() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        let Some(item) = store_item(&a, &item_id) else {
            crate::slog!("[cloak] store preview {item_id}: not in the catalogue");
            return;
        };
        if !owns(&a, &item_id) {
            crate::slog!("[cloak] store preview {item_id}: not owned");
            return;
        }
        if !ensure_store_art(&a, &item).await {
            crate::slog!("[cloak] store preview {item_id}: art not available");
            return;
        }
        let data = data_dir(&a);
        let b = a.clone();
        let id = item_id.clone();
        let art = tauri::async_runtime::spawn_blocking(move || store_art(&b.state::<Cloaks>(), &data, &id, true)).await.ok().flatten();
        let Some(art) = art else {
            crate::slog!("[cloak] store preview {item_id}: the GIF did not decode");
            return;
        };
        if generation != a.state::<Cloaks>().store_preview_gen.load(Ordering::SeqCst) {
            return;
        }
        let mut payload = Map::new();
        payload.insert("type".into(), json!("storecloak.preview"));
        payload.insert("id".into(), json!(item_id));
        payload.extend(art);
        push(&a, Value::Object(payload));
    });
}

// ---- the backend -------------------------------------------------------------------------------------

pub(crate) fn base_url(app: &AppHandle) -> String {
    let settings = app.state::<crate::state::StateHub>().get(&["settings"]).unwrap_or(Value::Null);
    crate::exports::backend_base_url(&settings)
}

fn catalog(app: &AppHandle) -> Vec<Item> {
    app.state::<Cloaks>().catalog.lock().unwrap().clone().unwrap_or_default()
}

fn store_item(app: &AppHandle, id: &str) -> Option<Item> {
    catalog(app).into_iter().find(|i| i.is_store_cloak() && i.id == id)
}

/// Owned per this page's last read.
fn owns(app: &AppHandle, id: &str) -> bool {
    app.state::<Cloaks>().owned.lock().unwrap().as_ref().is_some_and(|o| o.owned.iter().any(|x| x == id))
}

/// First open pays for the catalogue in the background; later opens answer from what is held. A load pushes.
fn ensure_catalog(app: &AppHandle) {
    let cloaks = app.state::<Cloaks>();
    if cloaks.catalog.lock().unwrap().is_some() || cloaks.catalog_loading.swap(true, Ordering::SeqCst) {
        return;
    }
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        let base = base_url(&a);
        let fetched = if base.is_empty() {
            None
        } else {
            let url = format!("{base}/cosmetics/catalog");
            tauri::async_runtime::spawn_blocking(move || crate::http::Client::new().and_then(|c| c.exchange("GET", &url, Some("Accept: application/json"), None))).await.ok().and_then(|r| r.ok())
        };
        let cloaks = a.state::<Cloaks>();
        match fetched {
            Some((200, body)) => *cloaks.catalog.lock().unwrap() = Some(parse_catalog(&with_test_models(body, test_models(&crate::install::home()).as_ref()))),
            other => crate::slog!("[cloak] catalogue -> {:?}", other.map(|(s, _)| s)),
        }
        cloaks.catalog_loading.store(false, Ordering::SeqCst);
        if cloaks.catalog.lock().unwrap().is_some() {
            push_store(&a, true);
        }
    });
}

fn ensure_owned(app: &AppHandle) {
    if app.state::<Cloaks>().owned.lock().unwrap().is_some() {
        return;
    }
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        let owned = entitlements_get(&a).await.unwrap_or_default();
        *a.state::<Cloaks>().owned.lock().unwrap() = Some(owned);
        push_store(&a, true);
    });
}

fn account_uuid(app: &AppHandle) -> Option<String> {
    active(app).and_then(|a| a["uuid"].as_str().map(str::to_string)).filter(|u| !files::blank(u))
}

/// What the Logo mark page needs from an entitlements answer; None = not one.
pub fn mark_view(body: &str) -> Option<Value> {
    let all = serde_json::from_str::<Value>(body).ok().filter(|v| v["nameColors"].is_object())?;
    let mut out = all["nameColors"].clone();
    for role in ["developer", "staff", "creator", "betaTester"] {
        out[role] = json!(all[role] == true);
    }
    out["gold"] = json!(all["plan"]["tier"] == "gold");
    out["ok"] = json!(true);
    Some(out)
}

fn cosmetic_word(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

async fn mark_data(app: &AppHandle) -> Option<Value> {
    mark_view(&entitlements_text(app).await?)
}

async fn entitlements_get(app: &AppHandle) -> Option<Owned> {
    entitlements_text(app).await.map(|body| parse_owned(&body))
}

async fn entitlements_text(app: &AppHandle) -> Option<String> {
    let uuid = account_uuid(app)?;
    let cf = crate::curseforge::session(app).await?;
    let url = format!("{}/entitlements/{uuid}", cf.base);
    let header = crate::curseforge::bearer_header(&cf);
    let (status, body) = tauri::async_runtime::spawn_blocking(move || crate::http::Client::new()?.exchange("GET", &url, Some(&header), None)).await.ok()?.ok()?;
    (status == 200).then_some(body)
}

/// POST `/entitlements/<uuid>/<what>`; None = it did not succeed (the page keeps what the server last said).
async fn entitlements_post(app: &AppHandle, what: &str, body: String) -> Option<Owned> {
    let uuid = account_uuid(app)?;
    let cf = crate::curseforge::session(app).await?;
    let url = format!("{}/entitlements/{uuid}/{what}", cf.base);
    let header = crate::curseforge::bearer_header(&cf);
    let (status, text) = tauri::async_runtime::spawn_blocking(move || crate::http::Client::new()?.exchange("POST", &url, Some(&header), Some(body.as_bytes()))).await.ok()?.ok()?;
    if status != 200 {
        crate::slog!("[cloak] entitlements {what} -> {status}");
        return None;
    }
    Some(parse_owned(&text))
}

async fn fetch_bytes(url: String) -> Option<Vec<u8>> {
    let (status, _, body) = tauri::async_runtime::spawn_blocking(move || crate::http::Client::new()?.exchange_full("GET", &url, None, None, crate::http::ReqOpts::default())).await.ok()?.ok()?;
    (status == 200).then_some(body)
}

/// The catalogue now: what is held, else one awaited fetch (a launch waits on it).
async fn catalog_now(app: &AppHandle) -> Vec<Item> {
    if let Some(held) = app.state::<Cloaks>().catalog.lock().unwrap().clone() {
        return held;
    }
    let base = base_url(app);
    if base.is_empty() {
        return Vec::new();
    }
    let url = format!("{base}/cosmetics/catalog");
    let fetched = tauri::async_runtime::spawn_blocking(move || crate::http::Client::new().and_then(|c| c.exchange("GET", &url, Some("Accept: application/json"), None))).await.ok().and_then(|r| r.ok());
    match fetched {
        Some((200, body)) => {
            let items = parse_catalog(&with_test_models(body, test_models(&crate::install::home()).as_ref()));
            *app.state::<Cloaks>().catalog.lock().unwrap() = Some(items.clone());
            items
        }
        other => {
            crate::slog!("[cloak] catalogue at launch -> {:?}", other.map(|(s, _)| s));
            Vec::new()
        }
    }
}

/// Game prepare step "cloaks": adopt the in-game pick, fetch a store cloak's missing art, then process + export
/// the cloak into the instance or clear it. Returns the progress lines. Runs on the ask thread, so it blocks.
pub fn launch_step(app: &AppHandle, instance: &Path) -> Vec<String> {
    tauri::async_runtime::block_on(launch_step_async(app, instance))
}

async fn launch_step_async(app: &AppHandle, instance: &Path) -> Vec<String> {
    let mut log = Vec::new();
    let data = data_dir(app);
    let mut cos = cosmetics(app);
    let before = cos.clone();
    if claim_active(app, &mut cos) {
        log.push("Loaded this account’s own cloak.".to_string());
    }
    if files::adopt_durable_selection(&mut cos, &data) {
        log.push("Adopted latest cloak pick (in-game selection) for this launch.".to_string());
    }
    let enabled = cos["customCloakEnabled"] == true;
    let picked = cos["customCloakStoredPath"].as_str().unwrap_or("").to_string();
    if enabled && files::is_store(&picked) {
        if let Some(item_id) = files::store_item(&picked) {
            if !files::store_gif(&data, &item_id).is_file() {
                let item = catalog_now(app).await.into_iter().find(|i| i.id == item_id);
                let ok = match item {
                    Some(item) => ensure_store_art(app, &item).await,
                    None => false,
                };
                if !ok {
                    log.push(format!("Store cloak art couldn’t be downloaded this launch: {item_id}"));
                }
            }
        }
    }
    let enabled = cos["customCloakEnabled"] == true;
    let stored = cos["customCloakStoredPath"].as_str().unwrap_or("").to_string();
    if enabled && !crate::jjson::java_trim(&stored).is_empty() {
        let done = files::process_and_persist(&mut cos, &data).and_then(|_| files::export_to_instance(&cos, &data, instance));
        if let Err(e) = done {
            log.push(format!("Skipping custom cloak: {e}"));
            if let Err(e) = files::clear_runtime_files(instance) {
                crate::slog!("[cloak] clearing the instance's cloak failed: {e}");
            }
        }
    } else if let Err(e) = files::clear_runtime_files(instance) {
        crate::slog!("[cloak] clearing the instance's cloak failed: {e}");
    }
    if cos != before {
        save(app, cos).await;
    }
    log
}

/// The 20 s in-game poll: every owned store cloak whose GIF or face
/// is not on disk yet is fetched, so the wardrobe and the game have it before it is picked. Ids the catalogue does
/// not list as a store cloak are remembered and never asked about again this run.
pub async fn prefetch_owned_store_art(app: &AppHandle, uuid: &str) {
    static NOT_STORE_ART: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);
    let Some(key) = crate::bsession::normalize_uuid(uuid) else { return };
    let Some(owned) = app.state::<crate::meinfo::MeCache>().owned(&key) else { return };
    let data = data_dir(app);
    let mut missing: std::collections::HashSet<String> = {
        let skip = NOT_STORE_ART.lock().unwrap();
        owned
            .into_iter()
            .filter(|id| id.starts_with("cloak_") && !skip.as_ref().is_some_and(|s| s.contains(id)))
            .filter(|id| !files::store_gif(&data, id).is_file() || !files::store_face(&data, id).is_file())
            .collect()
    };
    if missing.is_empty() {
        return;
    }
    let catalog = catalog_now(app).await;
    if catalog.is_empty() {
        return;
    }
    let mut not_art = Vec::new();
    for item in &catalog {
        if missing.remove(&item.id) {
            if item.is_store_cloak() {
                ensure_store_art(app, item).await;
            } else {
                not_art.push(item.id.clone());
            }
        }
    }
    not_art.extend(missing); // owned but gone from the catalogue
    NOT_STORE_ART.lock().unwrap().get_or_insert_with(Default::default).extend(not_art);
}

static BAD_ART: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None);

/// `ensureStoreArt`: the GIF (checked against the catalogue hash) and its face. True = the GIF is the catalogue's.
async fn ensure_store_art(app: &AppHandle, item: &Item) -> bool {
    let Some(art) = item.art.as_ref().filter(|_| item.is_store_cloak()) else { return false };
    let data = data_dir(app);
    let gif = files::store_gif(&data, &item.id);
    let have = std::fs::read(&gif).map(|b| files::sha256_hex(&b) == art.sha256.to_lowercase()).unwrap_or(false);
    if !have {
        let base = base_url(app);
        if base.is_empty() {
            return false;
        }
        // A file the server serves with the wrong hash stays wrong until the catalogue changes, so it is fetched
        // once per hash per run (it used to be downloaded again on every entitlements poll, every few seconds).
        let tried = format!("{}:{}", item.id, art.sha256.to_lowercase());
        if BAD_ART.lock().unwrap().get_or_insert_with(Default::default).contains(&tried) {
            return false;
        }
        let Some(bytes) = fetch_bytes(format!("{base}{}", art.gif)).await else { return false };
        if let Err(e) = files::store_verified(&gif, &bytes, Some(&art.sha256)) {
            crate::slog!("[cloak] store cloak art {} failed: {e} (not tried again this run)", item.id);
            BAD_ART.lock().unwrap().get_or_insert_with(Default::default).insert(tried);
            return false;
        }
    }
    ensure_store_face(app, item).await;
    true
}

async fn ensure_store_face(app: &AppHandle, item: &Item) {
    let Some(face) = item.art.as_ref().and_then(|a| a.face.clone()).filter(|_| item.is_store_cloak()) else { return };
    let target = files::store_face(&data_dir(app), &item.id);
    if target.is_file() {
        return;
    }
    let base = base_url(app);
    if base.is_empty() {
        return;
    }
    if let Some(bytes) = fetch_bytes(format!("{base}{face}")).await {
        let _ = files::store_verified(&target, &bytes, None);
    }
}

// ---- plumbing -------------------------------------------------------------------------------------

/// The active account's Gold flag (`/me` premium, once known) and role standing.
async fn gold_and_standing(app: &AppHandle) -> (bool, String) {
    let Some(account) = active(app) else { return (false, String::new()) };
    if account["uuid"].as_str().map(files::blank).unwrap_or(true) {
        return (false, String::new());
    }
    let facts = crate::meinfo::facts(app).await["facts"].clone();
    let mine = &facts[account["id"].as_str().unwrap_or("")];
    (mine["known"] == true && mine["premium"] == true, mine["standing"].as_str().unwrap_or("").to_string())
}

fn cosmetics(app: &AppHandle) -> Value {
    app.state::<crate::state::StateHub>().get(&["cosmetics"]).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

async fn save(app: &AppHandle, cos: Value) {
    if let Err(e) = crate::actions::set_many(app, vec![(vec!["cosmetics".into()], cos)]).await {
        crate::slog!("[cloak] could not save cosmetics: {e}");
    }
}

/// Write only the commit's own fields over the CURRENT object.
async fn save_fields(app: &AppHandle, from: &Value) {
    let mut fresh = cosmetics(app);
    for key in COMMIT_FIELDS {
        fresh[key] = from[key].clone();
    }
    save(app, fresh).await;
}

fn data_dir(app: &AppHandle) -> PathBuf {
    let data = app.state::<crate::state::StateHub>().get(&["settings", "dataDirectory"]);
    PathBuf::from(crate::launch::jpath(data.as_ref().and_then(Value::as_str).unwrap_or("")))
}

/// The active profile's instance folder (`InstanceService.instancePath`), None without a profile.
fn instance_dir(app: &AppHandle) -> Option<PathBuf> {
    let hub = app.state::<crate::state::StateHub>();
    let profiles = hub.get(&["profiles"]).and_then(|p| p.as_array().cloned())?;
    let active = hub.get(&["activeProfileId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let profile = profiles.iter().find(|p| p["id"].as_str() == Some(active.as_str())).or(profiles.first())?;
    Some(data_dir(app).join("instances").join(crate::launch::safe(&crate::profiles::profile_name(profile))))
}

fn active(app: &AppHandle) -> Option<Value> {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    crate::accounts::active_account(&accounts, &active).cloned()
}

fn push(app: &AppHandle, payload: Value) {
    app.state::<crate::PushQueue>().push(app, payload);
}

fn toast(app: &AppHandle, message: &str) {
    push(app, json!({ "type": "toast", "message": message }));
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sour-cloak-rs-{tag}-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn item(id: &str, kind: &str, art: bool) -> Item {
        Item {
            id: id.into(),
            kind: kind.into(),
            name: Some(format!("N {id}")),
            description: Some("d".into()),
            price_cents: 499,
            free: false,
            on_sale: true,
            art: art.then(|| Art { gif: format!("/cosmetics/art/{id}.gif"), face: Some(format!("/cosmetics/art/{id}.face.png")), face_gif: None, sha256: "a".repeat(64) }),
            category: None,
            model: Some("m".into()),
            standing: None,
            added: String::new(),
        }
    }

    #[test]
    fn the_mark_page_reads_roles_gold_and_unlocks() {
        let v = mark_view(r#"{"plan":{"tier":"gold"},"betaTester":true,"nameColors":{"goldDays":40,"lifetime":false,"equipped":"amber","explicit":true,"unlocked":["classic","amber"]}}"#).unwrap();
        assert_eq!((v["gold"] == true, v["betaTester"] == true, v["developer"] == true, v["equipped"] == "amber"), (true, true, false, true));
        assert!(mark_view("{}").is_none() && mark_view("torn").is_none());
        assert!(cosmetic_word("amber") && !cosmetic_word("") && !cosmetic_word("a\"b") && !cosmetic_word("../x"));
    }

    #[test]
    fn a_test_model_replaces_only_its_own_row() {
        let live = r#"{"v":1,"items":[{"id":"wings_a","model":"A=1;I=old/+=","priceCents":1},{"id":"wings_b","model":"B","z":0}]}"#.to_string();
        let test = json!({"wings_a": "A=2;I=new", "wings_gone": "x"});
        let out = with_test_models(live.clone(), test.as_object());
        assert_eq!(out, live.replace("A=1;I=old/+=", "A=2;I=new"));
        assert_eq!(with_test_models(live.clone(), None), live);
        assert_eq!(with_test_models("not json".into(), test.as_object()), "not json");
    }

    #[test]
    fn test_models_need_the_dev_line_and_a_whole_file() {
        let home = std::env::temp_dir().join(format!("sour-test-models-{}", std::process::id()));
        let dir = home.join(".sourclient");
        std::fs::create_dir_all(&dir).unwrap();
        let live = r#"{"items":[{"id":"wings_a","model":"old"}]}"#.to_string();
        let file = dir.join("test-models.json");
        std::fs::write(&file, r#"{"wings_a":"new"}"#).unwrap();
        assert_eq!(with_test_models(live.clone(), test_models(&home).as_ref()), live, "the file alone does nothing");
        std::fs::write(dir.join("dev-features.txt"), "replay\ntest_models\n").unwrap();
        assert_eq!(with_test_models(live.clone(), test_models(&home).as_ref()), live.replace("old", "new"));
        for broken in ["", r#"{"wings_a":"ne"#, "[]", "{}"] {
            std::fs::write(&file, broken).unwrap();
            assert!(test_models(&home).is_none(), "{broken:?}");
        }
        std::fs::remove_file(&file).unwrap();
        assert!(test_models(&home).is_none(), "the line alone does nothing");
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_catalogue_and_entitlements_read_as_java_reads_them() {
        let items = parse_catalog(r#"{"items":[{"id":"cloak_a","type":"cloak","name":"A","priceCents":"250","onSale":false,
            "art":{"gif":"/cosmetics/art/cloak_a.gif","face":"https://evil/x.png","sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}},
            {"id":"w1","type":"wings","free":true,"art":{"gif":"http://x/y.gif","sha256":"short"}}]}"#);
        assert_eq!(items.len(), 2);
        assert!(items[0].is_store_cloak() && !items[0].on_sale && items[0].price_cents == 250 && !items[0].is_free());
        assert_eq!(items[0].art.as_ref().unwrap().face, None, "a face off the art route is dropped");
        assert!(items[1].art.is_none() && items[1].is_free() && items[1].name.is_none());
        assert!(parse_catalog("not json").is_empty());
        let owned = parse_owned(r#"{"owned":["a","b","a"],"equipped":{"cloak":"a","hat":"","wings":null},"fit":"1,0,0,0"}"#);
        assert_eq!(owned.owned, ["a", "b"]);
        assert_eq!(owned.equipped, [("cloak".to_string(), "a".to_string()), (FIT_KEY.to_string(), "1,0,0,0".to_string())]);
    }

    #[test]
    fn the_bodies_are_byte_for_byte_javas() {
        assert_eq!(equip_body("cloak", Some("cloak_\"x")), r#"{"type":"cloak","itemId":"cloak_\"x"}"#);
        assert_eq!(equip_body("hat", None), r#"{"type":"hat","itemId":null}"#);
        assert_eq!(fit_body("watch", Some([1.0, 0.5, -2.0, 0.0, 1.0])), r#"{"type":"watch","fit":{"s":1.000,"x":0.500,"y":-2.000,"z":0.000,"w":1}}"#);
        assert_eq!(fit_body("hat", None), r#"{"type":"hat","fit":null}"#);
        assert_eq!(fit_of(&json!([2, "x", 3, 4])), Some([2.0, 0.0, 3.0, 4.0, 0.0]));
        assert_eq!(fit_of(&json!([1, 1, 1])), None);
        assert_eq!(fit_of(&json!([1, 1, 1, 1, 0.9])).unwrap()[4], 1.0);
    }

    #[test]
    fn numbers_and_names_follow_java() {
        assert_eq!(number(Some(&json!(140.9)), 1), 140);
        assert_eq!(number(Some(&json!(" -12.7 ")), 1), -12);
        assert_eq!(number(Some(&json!("abc")), 7), 7);
        assert_eq!(number(None, 7), 7);
        assert_eq!(number(Some(&json!(1e12)), 0), i32::MAX as i64);
        assert_eq!(upload_name("C:\\x\\..\\cape.PNG").unwrap(), "cape.PNG");
        assert_eq!(upload_name("a/b/ .hidden.png").unwrap_err(), "That file has no usable name.");
        assert_eq!(upload_name("cape.bmp").unwrap_err(), "Cloaks must be a PNG, GIF, JPG or WEBP image.");
    }

    #[test]
    fn the_cloak_page_lists_the_folder_newest_first() {
        let lib = temp("lib");
        std::fs::write(lib.join("old.png"), b"x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(lib.join("new.gif"), b"x").unwrap();
        std::fs::write(lib.join("notes.txt"), b"x").unwrap();
        let selected = lib.join("old.png").to_string_lossy().into_owned();
        let cos = json!({ "customCloakEnabled": true, "customCloakStoredPath": selected, "cloakZoomPercent": 0 });
        let v = Value::Object(cloak_view(&cos, true, &[], &lib));
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["ok", "enabled", "gold", "zoom", "offsetX", "offsetY", "selectedPath", "selectedName", "selectedUrl", "library", "count"]);
        assert_eq!((v["zoom"].as_i64(), v["selectedName"].as_str(), v["count"].as_i64()), (Some(100), Some("old.png"), Some(2)));
        assert_eq!(v["library"][0]["name"], "new.gif");
        assert_eq!((v["library"][0]["active"].as_bool(), v["library"][1]["active"].as_bool()), (Some(false), Some(true)));
        let store = json!({ "customCloakStoredPath": "store:cloak_a" });
        assert_eq!(cloak_view(&store, false, &[item("cloak_a", "cloak", true)], &lib)["selectedName"], "N cloak_a");
        assert_eq!(cloak_view(&store, false, &[], &lib)["selectedName"], "Store cloak");
        let r = refused_view("no", cloak_view(&cos, false, &[], &lib));
        assert_eq!(r.as_object().unwrap().keys().take(2).collect::<Vec<_>>(), ["error", "ok"]);
        assert!(in_folder(&selected, &lib) && !in_folder(&lib.join("gone.png").to_string_lossy(), &lib) && !in_folder("C:\\Windows\\win.ini", &lib));
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn gold_cloaks_show_only_what_he_may_wear() {
        let cos = json!({ "customCloakEnabled": true, "customCloakStoredPath": "gold:classic:rose:wrap" });
        let face = |d: &str, c: &str, e: &str| Some(format!("{d}-{c}-{e}"));
        let v = gold_view(&cos, true, "", "", "", "prism", true, &face, &face);
        assert_eq!(v["worn"], json!({ "design": "classic", "colour": "rose", "edge": "wrap" }));
        assert_eq!((v["colour"].as_str(), v["edge"].as_str()), (Some("rose"), Some("wrap")));
        assert_eq!(v["colours"].as_array().unwrap().len(), 4, "no role colours without the role");
        assert_eq!(v["designs"][0]["face"], "minimal-rose-wrap");
        assert_eq!(v["sheet"], "prism-rose-wrap");
        // Opening Cosmetics names no design: the sheet is the WORN cloak's, so the 3D figure can wear it.
        let v = gold_view(&cos, true, "", "", "", "", true, &face, &face);
        assert_eq!(v["sheet"], "classic-rose-wrap");
        // A beta tester without Gold: only the role colour, nothing worn, no sheet unless asked.
        let v = gold_view(&json!({}), false, "beta", "gold", "nope", "", true, &face, &face);
        assert_eq!((v["visible"].as_bool(), v["colour"].as_str(), v["edge"].as_str()), (Some(true), Some("beta"), Some("solid")));
        assert!(v.get("sheet").is_none() && v["worn"].is_null());
        let v = gold_view(&json!({}), false, "", "", "", "classic", true, &face, &face);
        assert!(v["colour"].is_null() && v["designs"][0]["face"].is_null() && v.get("sheet").is_none() && v["visible"] == false);
    }

    #[test]
    fn the_store_lists_what_he_owns_and_a_few_he_does_not() {
        let data = temp("store");
        let mut catalog = vec![item("cloak_mine", "cloak", true), item("hat_1", "hat", false), item("wings_1", "wings", false)];
        catalog.extend((0..10).map(|i| item(&format!("cloak_s{i}"), "cloak", true)));
        catalog[1].added = "2026-11-05T00:00:00Z".into();
        catalog[3].added = "2026-12-01T00:00:00Z".into();
        catalog[4].added = "2026-12-01T00:00:00Z".into();
        assert_eq!(newest(&catalog).iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["cloak_s1", "cloak_s0", "hat_1"]);
        let owned = Owned { owned: vec!["cloak_mine".into(), "wings_1".into()], equipped: vec![("wings".into(), "wings_1".into()), (FIT_KEY.into(), "f".into())] };
        let owns = |id: &str| owned.owned.iter().any(|x| x == id);
        let cos = json!({ "customCloakEnabled": true, "customCloakStoredPath": "store:cloak_mine" });
        let (lean, _) = store_view(&cos, &catalog, &owns, Some(&owned), &data, "https://api.x", true);
        assert!(lean["acc"]["wings"][0].get("model").is_none() && lean["acc"]["wings"][0]["mv"].is_string() && lean.get("wings").is_none());
        assert_eq!(lean["wingsWorn"], "wings_1");
        let (v, need) = store_view(&cos, &catalog, &owns, Some(&owned), &data, "https://api.x", false);
        assert_eq!(v["worn"], "cloak_mine");
        assert_eq!(v["owned"].as_array().unwrap().len(), 1);
        assert_eq!(v["owned"][0]["face"], "https://api.x/cosmetics/art/cloak_mine.face.png");
        assert_eq!(v["shop"].as_array().unwrap().len(), SHOP_PREVIEW);
        assert_eq!(v["open"], true);
        assert_eq!(need.len(), 1);
        assert_eq!((v["accWorn"]["wings"].as_str(), v["accFit"].as_str(), v["wingsWorn"].as_str()), (Some("wings_1"), Some("f"), Some("wings_1")));
        assert_eq!(v["acc"]["hat"], json!([]));
        assert_eq!(v["wings"][0]["face"], "https://api.x/cosmetics/art/wings_1.face.png");
        std::fs::create_dir_all(files::store_dir(&data)).unwrap();
        std::fs::write(files::store_face(&data, "cloak_mine"), b"png").unwrap();
        let (v, need) = store_view(&cos, &catalog, &owns, None, &data, "", false);
        assert!(need.is_empty() && v["owned"][0]["face"].as_str().unwrap().starts_with("file:///") && v["shop"][0]["face"].is_null());
        assert!(v["accWorn"]["wings"].is_null() && v["accFit"] == "");
        let _ = std::fs::remove_dir_all(&data);
    }
}
