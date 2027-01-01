//! The mod browser's search side: `mods.search`, `mods.categories`, `mods.project`, `mods.versions`.
//!
//! - Modrinth is called directly (no key), with a named User-Agent, through `http.rs` (retried GETs).
//! - CurseForge goes through the Sour backend; when it is unavailable a CurseForge search answers empty with
//!   `unavailable` set, and `both` is Modrinth alone.
//! - Every answer is filtered to the profile's game version + loader - the page never shows anything else.
//!
//! Install and the installed list live in `modlocal.rs`; a hit's `installed` / `installedVersion` come from its index.
//!
//! Category counts are null: Modrinth's search has no facet counts.

use crate::curseforge::Cf;
use crate::http::Client;
use crate::state::StateHub;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Manager};

const API: &str = "https://api.modrinth.com/v2";
/// Names Modrinth lists among a project's categories that are loaders (packs have "minecraft").
const LOADERS: [&str; 13] =
    ["minecraft", "fabric", "forge", "neoforge", "quilt", "liteloader", "modloader", "rift", "babric", "legacy-fabric", "ornithe", "nilloader", "risugami"];

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !matches!(action, "mods.search" | "mods.categories" | "mods.project" | "mods.versions") {
        return None;
    }
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    let source = text(request, "source", "modrinth").to_lowercase();
    let untitled = || action == "mods.search" && crate::modlocal::has_untitled_cf(&state, &text(request, "profileId", ""));
    let cf = if source == "modrinth" && !untitled() { None } else { crate::curseforge::session(app).await };
    let run = |cf: Option<Cf>| {
        let (request, action, state) = (request.clone(), action.to_string(), state.clone());
        tauri::async_runtime::spawn_blocking(move || answer(&action, &request, &state, cf.as_ref()))
    };
    let mut answer = run(cf).await.unwrap_or_else(|e| Err(format!("mods: the worker stopped: {e}")));
    // The proxy refused the token (401): it is dropped, a new one minted, and the call tried once more.
    if matches!(&answer, Err(e) if e == crate::curseforge::SIGNED_OUT) {
        let fresh = crate::curseforge::session_ask(app, true).await;
        answer = run(fresh).await.unwrap_or_else(|e| Err(format!("mods: the worker stopped: {e}")));
    }
    if let Err(e) = &answer {
        slog!("[mods] {e}");
    }
    Some(answer.map(|v| v.to_string()))
}

fn answer(action: &str, request: &Value, state: &Value, cf: Option<&Cf>) -> Result<Value, String> {
    let source = text(request, "source", "modrinth").to_lowercase();
    let client = Client::with_agent(&format!("SourClient/{} (sourclient.com)", env!("CARGO_PKG_VERSION")))?;
    if source == "curseforge" {
        let Some(cf) = cf else { return Ok(curseforge_unavailable(action)) };
        return match curseforge_answer(&client, cf, action, request, state) {
            Err(e) if e == crate::curseforge::UNAVAILABLE => Ok(curseforge_unavailable(action)),
            other => other,
        };
    }
    let get = |url: &str| -> Result<Value, String> {
        serde_json::from_str(&client.get_text(url)?).map_err(|e| format!("Modrinth answered something that is not JSON ({e}): {url}"))
    };
    match action {
        "mods.search" => {
            let profile_id = text(request, "profileId", "");
            let target = target_for(request, state)?;
            let req = SearchRequest::from(request);
            // Modrinth, CurseForge's half and the installed mods' CurseForge titles are three round trips that do not
            // wait on each other; they ran one after another. Now together.
            let agent = format!("SourClient/{} (sourclient.com)", env!("CARGO_PKG_VERSION"));
            let (mine, theirs, have) = std::thread::scope(|sc| {
                let theirs = (source == "both" && req.env == "any").then(|| {
                    sc.spawn(|| cf.map(|cf| Client::with_agent(&agent).and_then(|c| curseforge_search(&c, cf, request, &target, true))))
                });
                let have = sc.spawn(|| match Client::with_agent(&agent) {
                    _ if is_pack(&target) => installed_packs(state, &profile_id),
                    Ok(c) => installed(&c, cf, state, &profile_id),
                    Err(_) => Default::default(),
                });
                let mine = get(&search_url(&req, &target));
                (mine, theirs.and_then(|h| h.join().ok().flatten()), have.join().unwrap_or_default())
            });
            let mut out = map_search(&mine?, req.sort == "az");
            if source == "both" {
                // CurseForge's half is best effort: unavailable or failing, the page still gets Modrinth.
                out = merge_both(out, theirs);
            }
            mark_installed(&mut out, &have);
            Ok(out)
        }
        "mods.categories" => Ok(map_categories(&get(&format!("{API}/tag/category"))?)),
        "mods.project" => Ok(map_project(&get(&format!("{API}/project/{}", enc(&text(request, "id", ""))))?)),
        "mods.versions" => {
            let target = target_for(request, state)?;
            let versions = get(&versions_url(&text(request, "id", ""), &target))?;
            let ids = required_project_ids(&versions);
            let titles = if ids.is_empty() {
                Map::new()
            } else {
                let list = get(&format!("{API}/projects?ids={}", enc(&Value::from(ids).to_string())))?;
                list.as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| (s(p, "id"), json!(s(p, "title"))))
                    .collect()
            };
            Ok(map_versions(&versions, &titles))
        }
        _ => unreachable!(),
    }
}

/// `source: "curseforge"` through the proxy (`curseforge.rs`).
fn curseforge_answer(client: &Client, cf: &Cf, action: &str, request: &Value, state: &Value) -> Result<Value, String> {
    use crate::curseforge as c;
    let id = enc(&text(request, "id", ""));
    match action {
        "mods.search" => {
            let profile_id = text(request, "profileId", "");
            let target = target_for(request, state)?;
            let (out, have) = std::thread::scope(|sc| {
                let have = sc.spawn(|| match Client::with_agent(&format!("SourClient/{} (sourclient.com)", env!("CARGO_PKG_VERSION"))) {
                    _ if is_pack(&target) => installed_packs(state, &profile_id),
                    Ok(c) => installed(&c, Some(cf), state, &profile_id),
                    Err(_) => Default::default(),
                });
                (curseforge_search(client, cf, request, &target, is_pack(&target)), have.join().unwrap_or_default())
            });
            let mut out = out?;
            mark_installed(&mut out, &have);
            Ok(out)
        }
        "mods.categories" => Ok(Value::from(
            c::get(client, cf, "/curseforge/categories")?["categories"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|k| json!({ "id": c::st(k, "id"), "name": s(k, "name"), "count": Value::Null }))
                .collect::<Vec<_>>(),
        )),
        "mods.project" => {
            let m = &c::get(client, cf, &format!("/curseforge/mods/{id}"))?["mod"];
            // CurseForge descriptions are HTML: `bodyHtml`, with `body` (markdown) left empty.
            let links = &m["links"];
            Ok(json!({ "body": "", "bodyHtml": s(m, "bodyHtml"), "gallery": m["gallery"], "links": {
                "source": s(links, "source"), "issues": s(links, "issues"), "wiki": s(links, "wiki"),
                "discord": s(links, "discord"), "page": s(m, "websiteUrl") } }))
        }
        "mods.versions" => {
            let target = target_for(request, state)?;
            let list = c::get(client, cf, &format!("/curseforge/mods/{id}/files?{}", c::query(&target)))?;
            Ok(Value::from(list["versions"].as_array().into_iter().flatten().map(c::version_row).collect::<Vec<_>>()))
        }
        _ => unreachable!(),
    }
}

/// One page of CurseForge search. `mapped_category`: the request's category is a Modrinth one (source "both"),
/// so it is matched to a CurseForge category by slug or name; no match means CurseForge has nothing for it.
fn curseforge_search(client: &Client, cf: &Cf, request: &Value, target: &Target, mapped_category: bool) -> Result<Value, String> {
    use crate::curseforge as c;
    let req = SearchRequest::from(request);
    let mut category = if req.category == "all" { String::new() } else { req.category.clone() };
    if mapped_category && !category.is_empty() {
        let wanted = curseforge_name(&category);
        let cats = serves(c::get(client, cf, if is_pack(target) { "/curseforge/categories?type=resourcepack" } else { "/curseforge/categories" })?, target)?;
        let found = cats["categories"].as_array().into_iter().flatten().find(|k| s(k, "slug") == category || s(k, "name").to_lowercase() == wanted);
        match found {
            Some(k) => category = c::st(k, "id"),
            None => return Ok(json!({ "total": 0, "hits": [] })),
        }
    }
    let mut path = format!(
        "/curseforge/search?{}&sort={}&offset={}&limit={}&query={}",
        c::query(target),
        c::sort(&req.sort),
        req.offset,
        req.limit.min(50),
        enc(&req.query)
    );
    if !category.is_empty() {
        path.push_str(&format!("&category={}", enc(&category)));
    }
    if is_pack(target) {
        path.push_str("&type=resourcepack");
    }
    let root = serves(c::get(client, cf, &path)?, target)?;
    let mut hits: Vec<Value> = root["hits"].as_array().into_iter().flatten().map(c::hit).collect();
    if req.sort == "az" {
        hits.sort_by_key(|h| s(h, "title").to_lowercase());
    }
    Ok(json!({ "total": root["total"].as_u64().unwrap_or(hits.len() as u64), "hits": hits }))
}

/// CurseForge's name for a Modrinth category (lower case), where the two sites differ.
fn curseforge_name(category: &str) -> String {
    match category {
        "optimization" => "performance".into(),
        "utility" => "utility & qol".into(),
        "library" => "api and library".into(),
        "worldgen" => "world gen".into(),
        "adventure" => "adventure and rpg".into(),
        "equipment" => "armor, tools, and weapons".into(),
        "decoration" => "cosmetic".into(),
        "management" => "server utility".into(),
        other => title_case(other).to_lowercase(),
    }
}

/// A backend from before packs were served ignores `type` and answers with mods: that is "not available".
fn serves(answer: Value, target: &Target) -> Result<Value, String> {
    if is_pack(target) && answer["type"] != "resourcepack" {
        return Err(crate::curseforge::UNAVAILABLE.into());
    }
    Ok(answer)
}

/// `source: "both"`: Modrinth's page, then CurseForge's hits that are not the same mod. A mod on both is shown
/// once, from Modrinth, with `alsoOn: ["curseforge"]` (matched by slug or title).
fn merge_both(mut ours: Value, theirs: Option<Result<Value, String>>) -> Value {
    let key = |h: &Value| (s(h, "slug").to_lowercase(), s(h, "title").to_lowercase());
    let modrinth_total = ours["total"].clone();
    let (theirs, cf_total) = match theirs {
        Some(Ok(v)) => (v["hits"].as_array().cloned().unwrap_or_default(), v["total"].clone()),
        Some(Err(e)) => {
            if e != crate::curseforge::UNAVAILABLE {
                slog!("[mods] CurseForge half of a both search: {e}");
            }
            (vec![], Value::Null)
        }
        None => (vec![], Value::Null),
    };
    let mut extra = vec![];
    if let Some(hits) = ours["hits"].as_array_mut() {
        for h in theirs {
            let (slug, title) = key(&h);
            let same = |m: &Value| {
                let (ms, mt) = key(m);
                (!slug.is_empty() && ms == slug) || (!title.is_empty() && mt == title)
            };
            match hits.iter_mut().find(|m| same(m)) {
                Some(m) => m["alsoOn"] = json!(["curseforge"]),
                None => extra.push(h),
            }
        }
        hits.extend(extra);
    }
    ours["total"] = Value::from(modrinth_total.as_u64().unwrap_or(0) + cf_total.as_u64().unwrap_or(0));
    ours["sources"] = json!({ "modrinth": modrinth_total, "curseforge": cf_total });
    ours
}

/// The profile's installed projects for `mark_installed`; the CurseForge titles memory dropped are asked for in one
/// `POST /curseforge/mods` (when signed in), so a Modrinth hit of a mod installed from CurseForge still matches.
fn installed(client: &Client, cf: Option<&Cf>, state: &Value, profile_id: &str) -> std::collections::HashMap<String, String> {
    crate::modlocal::installed_projects_with(state, profile_id, &|ids| {
        let Some(cf) = cf else { return Default::default() };
        let bare: Vec<&str> = ids.iter().map(|i| i.trim_start_matches(crate::curseforge::PREFIX)).collect();
        let Ok(found) = crate::curseforge::post(client, cf, "/curseforge/mods", &json!({ "ids": bare })) else { return Default::default() };
        found["mods"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| (format!("{}{}", crate::curseforge::PREFIX, crate::curseforge::st(m, "id")), s(m, "title")))
            .collect()
    })
}

/// `installed` / `installedVersion` on each hit, from the profile's mods index (no hashing, no network).
/// A CurseForge project is `cf:<id>` in the index.
fn mark_installed(out: &mut Value, installed: &std::collections::HashMap<String, String>) {
    for hit in out["hits"].as_array_mut().into_iter().flatten() {
        let key = if s(hit, "source") == "curseforge" { format!("{}{}", crate::curseforge::PREFIX, s(hit, "id")) } else { s(hit, "id") };
        // Not by id: the same mod installed from the other catalogue, by title (`modlocal::installed_projects`).
        let by_title = format!("{}{}", crate::modlocal::NAME, crate::modlocal::name_key(&s(hit, "title")));
        let found = installed.get(&key).or_else(|| if by_title.len() > crate::modlocal::NAME.len() { installed.get(&by_title) } else { None });
        if let Some(v) = found {
            hit["installed"] = Value::from(true);
            hit["installedVersion"] = Value::from(v.as_str());
        }
    }
}

fn curseforge_unavailable(action: &str) -> Value {
    let why = crate::curseforge::UNAVAILABLE;
    match action {
        "mods.search" => json!({ "total": 0, "hits": [], "unavailable": why }),
        "mods.categories" | "mods.versions" => json!([]),
        _ => json!({ "unavailable": why }),
    }
}

/// The game version and Modrinth loader of a profile.
#[derive(Debug, PartialEq)]
pub(crate) struct Target {
    pub game_version: String,
    pub loader: String,
}

/// Modrinth's loader name for a resource pack.
const PACK_LOADER: &str = "minecraft";

pub(crate) fn is_pack(target: &Target) -> bool {
    target.loader == PACK_LOADER
}

/// What a request browses for: `kind: "resourcepack"` packs for the profile's game version (its mod loader does not
/// matter), anything else the profile's mods.
pub(crate) fn target_for(request: &Value, state: &Value) -> Result<Target, String> {
    let id = text(request, "profileId", "");
    if s(request, "kind") != "resourcepack" {
        return profile_target(state, &id);
    }
    let profile = state["profiles"].as_array().into_iter().flatten().find(|p| s(p, "id") == id).ok_or_else(|| format!("No profile with id {id:?}."))?;
    Ok(Target { game_version: s(profile, "gameVersion"), loader: PACK_LOADER.into() })
}

fn installed_packs(state: &Value, profile_id: &str) -> std::collections::HashMap<String, String> {
    let profile = state["profiles"].as_array().into_iter().flatten().find(|p| s(p, "id") == profile_id);
    profile.map(|p| crate::modlocal::installed_packs(&crate::profmods::instance_of(state, p))).unwrap_or_default()
}

pub(crate) fn profile_target(state: &Value, profile_id: &str) -> Result<Target, String> {
    let profile = state["profiles"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| s(p, "id") == profile_id)
        .ok_or_else(|| format!("No profile with id {profile_id:?}."))?;
    // The label can carry the version ("Forge 1.8.9" - every 1.8.9 profile reads that way), so only the first
    // word names the loader.
    let label = s(profile, "modLoader").to_lowercase();
    let loader = match label.split_whitespace().next().unwrap_or("") {
        "fabric" => "fabric",
        "forge" => "forge",
        "neoforge" => "neoforge",
        "quilt" => "quilt",
        other => return Err(format!("A {} profile has no mods to browse.", if other.is_empty() { "vanilla" } else { other })),
    };
    Ok(Target { game_version: s(profile, "gameVersion"), loader: loader.into() })
}

#[derive(Debug)]
struct SearchRequest {
    query: String,
    category: String,
    env: String,
    sort: String,
    offset: u64,
    limit: u64,
}

impl SearchRequest {
    fn from(r: &Value) -> SearchRequest {
        let num = |k: &str, d: u64| r[k].as_u64().or_else(|| r[k].as_f64().map(|f| f.max(0.0) as u64)).unwrap_or(d);
        SearchRequest {
            query: text(r, "query", "").trim().to_string(),
            category: text(r, "category", "").trim().to_string(),
            env: text(r, "env", "any"),
            sort: text(r, "sort", "rel"),
            offset: num("offset", 0),
            limit: num("limit", 20).clamp(1, 100),
        }
    }
}

fn search_url(req: &SearchRequest, target: &Target) -> String {
    let mut facets = vec![
        json!([if is_pack(target) { "project_type:resourcepack" } else { "project_type:mod" }]),
        json!([format!("versions:{}", target.game_version)]),
    ];
    if !is_pack(target) {
        facets.push(json!([format!("categories:{}", target.loader)]));
    }
    if !req.category.is_empty() && req.category != "all" {
        facets.push(json!([format!("categories:{}", req.category)]));
    }
    match req.env.as_str() {
        // "Client" and "Client and server": told apart by whether the mod also needs the server.
        "client" => facets.push(json!(["server_side:unsupported", "server_side:optional"])),
        "server" => facets.push(json!(["server_side:required"])),
        _ => {}
    }
    // A to Z is not a Modrinth index: the page is fetched by relevance and sorted here (per page, not overall).
    let index = match req.sort.as_str() {
        "dl" => "downloads",
        "fol" => "follows",
        "upd" => "updated",
        "new" => "newest",
        _ => "relevance",
    };
    format!(
        "{API}/search?query={}&facets={}&index={index}&offset={}&limit={}",
        enc(&req.query),
        enc(&Value::from(facets).to_string()),
        req.offset,
        req.limit
    )
}

pub(crate) fn versions_url(id: &str, target: &Target) -> String {
    format!(
        "{API}/project/{}/version?loaders={}&game_versions={}",
        enc(id),
        enc(&json!([target.loader]).to_string()),
        enc(&json!([target.game_version]).to_string())
    )
}

fn topics(v: &Value) -> Vec<Value> {
    let list = if v["display_categories"].as_array().is_some_and(|a| !a.is_empty()) { &v["display_categories"] } else { &v["categories"] };
    list.as_array().into_iter().flatten().filter_map(|c| c.as_str()).filter(|c| !LOADERS.contains(c)).map(|c| json!(c)).collect()
}

fn map_search(root: &Value, az: bool) -> Value {
    let mut hits: Vec<Value> = root["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| {
            json!({
                "source": "modrinth",
                "id": s(h, "project_id"),
                "slug": s(h, "slug"),
                "title": s(h, "title"),
                "author": s(h, "author"),
                "summary": s(h, "description"),
                "iconUrl": s(h, "icon_url"),
                "downloads": h["downloads"].as_u64().unwrap_or(0),
                "follows": h["follows"].as_u64().unwrap_or(0),
                "categories": topics(h),
                "clientSide": s(h, "client_side"),
                "serverSide": s(h, "server_side"),
                "updated": s(h, "date_modified"),
                "license": s(h, "license"),
                "alsoOn": [],
                "clash": Value::Null,
                "installed": false,
                "installedVersion": Value::Null,
                "downloadable": true,
                // Discover with several profiles ticked marks each mod "Fits 2 of 3": a profile whose own
                // search did not return this hit still fits when the project lists its version and its loader.
                "gameVersions": h["versions"].as_array().cloned().unwrap_or_default(),
                "loaders": h["categories"].as_array().into_iter().flatten().filter_map(Value::as_str)
                    .filter(|c| LOADERS.contains(c)).collect::<Vec<_>>(),
            })
        })
        .collect();
    if az {
        hits.sort_by_key(|h| s(h, "title").to_lowercase());
    }
    json!({ "total": root["total_hits"].as_u64().unwrap_or(hits.len() as u64), "hits": hits })
}

fn map_categories(root: &Value) -> Value {
    let mut out: Vec<Value> = root
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| s(c, "project_type") == "mod" && s(c, "header") == "categories")
        .map(|c| {
            let id = s(c, "name");
            json!({ "id": id, "name": title_case(&id), "count": Value::Null })
        })
        .collect();
    out.sort_by_key(|c| s(c, "name"));
    Value::from(out)
}

fn map_project(p: &Value) -> Value {
    let mut gallery: Vec<&Value> = p["gallery"].as_array().into_iter().flatten().collect();
    gallery.sort_by_key(|g| g["ordering"].as_i64().unwrap_or(0));
    json!({
        "body": s(p, "body"),
        "gallery": gallery.iter().map(|g| s(g, "url")).collect::<Vec<_>>(),
        "links": {
            "source": s(p, "source_url"),
            "issues": s(p, "issues_url"),
            "wiki": s(p, "wiki_url"),
            "discord": s(p, "discord_url"),
            "page": format!("https://modrinth.com/mod/{}", s(p, "slug")),
        },
    })
}

fn required_project_ids(versions: &Value) -> Vec<String> {
    let mut ids: Vec<String> = vec![];
    for v in versions.as_array().into_iter().flatten() {
        for d in v["dependencies"].as_array().into_iter().flatten() {
            let id = s(d, "project_id");
            if s(d, "dependency_type") == "required" && !id.is_empty() && !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
}

fn map_versions(versions: &Value, titles: &Map<String, Value>) -> Value {
    Value::from(
        versions
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| {
                let files: Vec<&Value> = v["files"].as_array().into_iter().flatten().collect();
                let primary = files.iter().find(|f| f["primary"].as_bool() == Some(true)).or(files.first());
                let deps: Vec<Value> = v["dependencies"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|d| s(d, "dependency_type") == "required")
                    .map(|d| {
                        let project = s(d, "project_id");
                        let id = if project.is_empty() { s(d, "version_id") } else { project.clone() };
                        json!({ "source": "modrinth", "id": id, "title": titles.get(&project).cloned().unwrap_or(json!("")) })
                    })
                    .collect();
                json!({
                    "id": s(v, "id"),
                    "number": s(v, "version_number"),
                    "date": s(v, "date_published"),
                    "channel": s(v, "version_type"),
                    "sizeBytes": primary.and_then(|f| f["size"].as_u64()).unwrap_or(0),
                    "requiredDeps": deps,
                    "changelog": s(v, "changelog"),
                    "downloadable": primary.is_some(),
                })
            })
            .collect::<Vec<_>>(),
    )
}

fn s(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

fn text(v: &Value, key: &str, default: &str) -> String {
    match v[key].as_str() {
        Some(t) if !t.trim().is_empty() => t.to_string(),
        _ => default.to_string(),
    }
}

fn title_case(id: &str) -> String {
    id.split('-')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// RFC 3986 percent-encoding of everything but the unreserved set.
pub(crate) fn enc(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() * 3);
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forge_label_with_its_version_still_browses() {
        // Every 1.8.9 profile is stored as "Forge 1.8.9"; the browser refused all of them (found by the v2 page).
        let state = json!({ "profiles": [
            { "id": "a", "modLoader": "Forge 1.8.9", "gameVersion": "1.8.9" },
            { "id": "b", "modLoader": "Fabric", "gameVersion": "1.21.11" },
            { "id": "c", "modLoader": "", "gameVersion": "1.21.4" } ] });
        let a = profile_target(&state, "a").unwrap();
        assert_eq!((a.game_version.as_str(), a.loader.as_str()), ("1.8.9", "forge"));
        assert_eq!(profile_target(&state, "b").unwrap().loader, "fabric");
        assert!(profile_target(&state, "c").unwrap_err().contains("vanilla"));
    }

    fn modern() -> Value {
        json!({"profiles": [
            {"id": "m", "gameVersion": "1.21.11", "modLoader": "Fabric"},
            {"id": "v", "gameVersion": "1.21.11", "modLoader": "Vanilla"},
            {"id": "f", "gameVersion": "1.8.9", "modLoader": "Forge"}]})
    }

    #[test]
    fn a_hit_installed_from_the_other_catalogue_reads_as_installed_by_title() {
        let installed: std::collections::HashMap<String, String> =
            [("AAAA".to_string(), "1.0".to_string()), (format!("{}zoomify", crate::modlocal::NAME), "2.15".to_string())].into();
        let mut out = json!({ "hits": [
            { "source": "curseforge", "id": "574741", "title": "Zoomify", "installed": false },
            { "source": "modrinth", "id": "AAAA", "title": "Other", "installed": false },
            { "source": "curseforge", "id": "9", "title": "Zoomify Extras", "installed": false },
            { "source": "curseforge", "id": "8", "title": "", "installed": false }] });
        mark_installed(&mut out, &installed);
        let flags: Vec<bool> = out["hits"].as_array().unwrap().iter().map(|h| h["installed"].as_bool().unwrap()).collect();
        assert_eq!(flags, vec![true, true, false, false]);
        assert_eq!(out["hits"][0]["installedVersion"], "2.15");
    }

    #[test]
    fn profile_targets() {
        assert_eq!(profile_target(&modern(), "m").unwrap(), Target { game_version: "1.21.11".into(), loader: "fabric".into() });
        assert_eq!(profile_target(&modern(), "f").unwrap().loader, "forge");
        assert!(profile_target(&modern(), "v").unwrap_err().contains("vanilla profile"));
        assert!(profile_target(&modern(), "nope").is_err());
    }

    #[test]
    fn search_url_carries_every_filter() {
        let req = SearchRequest::from(&json!({"query": "sodium extra", "category": "optimization", "env": "client", "sort": "fol", "offset": 40, "limit": 500}));
        let url = search_url(&req, &Target { game_version: "1.21.11".into(), loader: "fabric".into() });
        assert!(url.starts_with("https://api.modrinth.com/v2/search?query=sodium%20extra&facets="), "{url}");
        assert!(url.ends_with("&index=follows&offset=40&limit=100"), "{url}");
        let facets = url.split("facets=").nth(1).unwrap().split('&').next().unwrap();
        let decoded = percent_decode(facets);
        assert_eq!(
            decoded,
            r#"[["project_type:mod"],["versions:1.21.11"],["categories:fabric"],["categories:optimization"],["server_side:unsupported","server_side:optional"]]"#
        );
        let plain = search_url(&SearchRequest::from(&json!({})), &Target { game_version: "1.8.9".into(), loader: "forge".into() });
        assert!(plain.contains("&index=relevance&offset=0&limit=20"));
    }

    fn percent_decode(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = vec![];
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 3;
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn packs_are_searched_by_version_only_and_an_old_backend_is_not_believed() {
        let state = json!({ "profiles": [{ "id": "v", "gameVersion": "1.8.9", "modLoader": "Vanilla" }] });
        let ask = json!({ "profileId": "v", "kind": "resourcepack" });
        let t = target_for(&ask, &state).unwrap();
        assert!(is_pack(&t) && target_for(&json!({ "profileId": "v" }), &state).is_err());
        let url = percent_decode(&search_url(&SearchRequest::from(&ask), &t));
        assert!(url.contains(r#"["project_type:resourcepack"],["versions:1.8.9"]]"#), "{url}");
        assert_eq!(crate::curseforge::query(&t), "gameVersion=1.8.9");
        assert!(serves(json!({ "hits": [{ "title": "A mod" }] }), &t).is_err());
        assert!(serves(json!({ "type": "resourcepack", "hits": [] }), &t).is_ok());
    }

    #[test]
    fn hits_map_to_the_contract() {
        let root = json!({"total_hits": 723, "hits": [
            {"project_id": "AANobbMI", "slug": "sodium", "title": "Sodium", "author": "jellysquid3", "description": "Fast",
             "icon_url": "https://cdn.modrinth.com/i.png", "downloads": 9, "follows": 3, "categories": ["fabric", "optimization"],
             "display_categories": ["optimization", "quilt"], "client_side": "required", "server_side": "unsupported",
             "date_modified": "2026-11-01T00:00:00Z", "license": "LGPL-3.0-only"},
            {"project_id": "b", "title": "apple", "categories": ["utility"]}]});
        let out = map_search(&root, false);
        assert_eq!(out["total"], 723);
        let h = &out["hits"][0];
        assert_eq!(h["id"], "AANobbMI");
        assert_eq!(h["categories"], json!(["optimization"]));
        assert_eq!(h["summary"], "Fast");
        assert_eq!(h["clash"], Value::Null);
        assert_eq!(out["hits"][1]["categories"], json!(["utility"]));
        assert_eq!(h["loaders"], json!(["fabric"]));
        assert_eq!(h["gameVersions"], json!([]));
        assert_eq!(out["hits"][1]["loaders"], json!([]));
        let az = map_search(&root, true);
        assert_eq!(az["hits"][0]["title"], "apple");
    }

    #[test]
    fn versions_name_their_required_deps() {
        let versions = json!([{"id": "v1", "version_number": "0.6.0", "date_published": "d", "version_type": "release",
            "changelog": "c", "files": [{"size": 5, "primary": false}, {"size": 7, "primary": true}],
            "dependencies": [{"project_id": "P1", "dependency_type": "required"}, {"project_id": "P2", "dependency_type": "optional"},
                             {"version_id": "VX", "dependency_type": "required"}]}]);
        assert_eq!(required_project_ids(&versions), vec!["P1".to_string()]);
        let mut titles = Map::new();
        titles.insert("P1".into(), json!("Fabric API"));
        let out = map_versions(&versions, &titles);
        assert_eq!(out[0]["sizeBytes"], 7);
        assert_eq!(out[0]["requiredDeps"], json!([{"source": "modrinth", "id": "P1", "title": "Fabric API"},
                                                  {"source": "modrinth", "id": "VX", "title": ""}]));
    }

    #[test]
    fn categories_and_project() {
        let cats = json!([{"name": "game-mechanics", "project_type": "mod", "header": "categories"},
                          {"name": "fabric", "project_type": "mod", "header": "loaders"},
                          {"name": "8x-", "project_type": "resourcepack", "header": "resolutions"}]);
        assert_eq!(map_categories(&cats), json!([{"id": "game-mechanics", "name": "Game Mechanics", "count": null}]));
        let p = json!({"slug": "sodium", "body": "# hi", "gallery": [{"url": "b", "ordering": 2}, {"url": "a", "ordering": 1}], "issues_url": "i"});
        let out = map_project(&p);
        assert_eq!(out["gallery"], json!(["a", "b"]));
        assert_eq!(out["links"]["page"], "https://modrinth.com/mod/sodium");
        assert_eq!(out["links"]["issues"], "i");
    }

    #[test]
    fn curseforge_is_honest_about_waiting() {
        assert_eq!(curseforge_unavailable("mods.search")["total"], 0);
        assert!(curseforge_unavailable("mods.search")["unavailable"].as_str().unwrap().contains("isn’t available"));
    }

    /// Live, opt-in: SOUR_LIVE_MODRINTH=1 cargo test modrinth::tests::live -- --nocapture
    #[test]
    fn live() {
        if std::env::var("SOUR_LIVE_MODRINTH").is_err() {
            return;
        }
        let state = modern();
        let search = answer("mods.search", &json!({"profileId": "m", "query": "sodium", "sort": "dl", "limit": 5}), &state, None).unwrap();
        println!("search total {} first {}", search["total"], search["hits"][0]["title"]);
        assert!(search["total"].as_u64().unwrap() > 0);
        let id = search["hits"][0]["id"].as_str().unwrap().to_string();
        let versions = answer("mods.versions", &json!({"profileId": "m", "id": id}), &state, None).unwrap();
        println!("versions {} first {} deps {}", versions.as_array().unwrap().len(), versions[0]["number"], versions[0]["requiredDeps"]);
        let cats = answer("mods.categories", &json!({}), &state, None).unwrap();
        println!("categories {}", cats.as_array().unwrap().len());
        let project = answer("mods.project", &json!({"id": id}), &state, None).unwrap();
        println!("gallery {} body {} chars", project["gallery"].as_array().unwrap().len(), project["body"].as_str().unwrap().len());
        let both = answer("mods.search", &json!({"profileId": "f", "source": "both", "query": "", "category": "utility", "env": "client"}), &state, None).unwrap();
        println!("forge 1.8.9 utility/client total {} sources {}", both["total"], both["sources"]);
    }
}
