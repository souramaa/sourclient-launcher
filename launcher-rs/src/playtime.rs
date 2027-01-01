//! The Playtime page: `playtime.query` over the session log, `<data>/stats/playtime.tsv`.
//!
//! watch.rs appends a row when a game ends. This module writes the file once, ever: when the log still has
//! legacy rows with no account and someone is signed in, `attribute_legacy` stamps that account onto them
//! before the first query is answered.
//!
//! Details that matter:
//! - ties: "most played", "top server" and the server list are read in **Java `HashMap` order**
//!   (`JavaMap`), the order existing installs already show, because a session counts against every server it
//!   visited, so equal totals are common;
//! - rounding: floor(x + 0.5), and one decimal rounds half up (not Rust's ties-to-even);
//! - dates are local time with English month and day names.

use crate::state::StateHub;
use chrono::{DateTime, Datelike, Duration as Days, Local, NaiveDate, TimeZone};
use serde_json::{json, Map, Value};
use std::cmp::Ordering;
use std::collections::HashMap;
use tauri::{AppHandle, Manager};

const RANGES: [&str; 6] = ["All time", "Today", "Last 7 days", "Last 30 days", "This month", "This year"];

/// key, label, chrono pattern.
const DATE_FORMATS: [(&str, &str, &str); 10] = [
    ("iso", "YYYY-MM-DD HH:MM", "%Y-%m-%d %H:%M"),
    ("isoSec", "YYYY-MM-DD HH:MM:SS", "%Y-%m-%d %H:%M:%S"),
    ("uk", "DD-MM-YYYY HH:MM", "%d-%m-%Y %H:%M"),
    ("ukSec", "DD-MM-YYYY HH:MM:SS", "%d-%m-%Y %H:%M:%S"),
    ("us", "MM-DD-YYYY HH:MM", "%m-%d-%Y %H:%M"),
    ("usSec", "MM-DD-YYYY HH:MM:SS", "%m-%d-%Y %H:%M:%S"),
    ("day", "DDD DD MMM HH:MM", "%a %-d %b %H:%M"),
    ("date", "DD-MM-YYYY", "%d-%m-%Y"),
    ("time", "HH:MM", "%H:%M"),
    ("timeSec", "HH:MM:SS", "%H:%M:%S"),
];

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    match action {
        "playtime.query" => {
            let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
            let data = data_dir(&state);
            let uuid = active_uuid(&state);
            if has_unattributed(&data, &uuid) {
                match attribute_legacy(&data, &uuid) {
                    Ok(true) => slog!("[playtime] stamped the signed-in account onto legacy rows"),
                    Ok(false) => slog!("[playtime] log changed while stamping legacy rows; trying again next time"),
                    Err(e) => slog!("[playtime] could not stamp legacy rows ({e}); they stay hidden"),
                }
            }
            let req = Query::from_request(request);
            let app = app.clone();
            std::thread::spawn(move || {
                let mut result = query(&state, &data, &req, Local::now());
                result["type"] = json!("playtime");
                app.state::<crate::PushQueue>().push(&app, result);
            });
            Some(Ok(json!({ "ok": true }).to_string()))
        }
        "playtime.setDateFormat" => {
            let key = Query::text(request.get("key"), "iso");
            Some(crate::actions::set(app, &["settings", "playtimeDateFormat"], json!(key)).await)
        }
        _ => None,
    }
}

pub struct Query {
    pub range: String,
    pub profile: String,
    pub version: String,
    pub search: String,
    pub chart: String,
}

impl Query {
    pub fn from_request(r: &Value) -> Query {
        Query {
            range: Self::text(r.get("range"), "All time"),
            profile: Self::text(r.get("profile"), "All profiles"),
            version: Self::text(r.get("version"), "All versions"),
            search: java_trim(&Self::text(r.get("search"), "")).to_lowercase(),
            chart: Self::text(r.get("chart"), "day"),
        }
    }

    /// The value as text, or the fallback when absent/null.
    fn text(raw: Option<&Value>, fallback: &str) -> String {
        match raw {
            None | Some(Value::Null) => fallback.to_string(),
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
        }
    }
}

fn data_dir(state: &Value) -> String {
    match state["settings"]["dataDirectory"].as_str() {
        Some(d) if !d.trim().is_empty() => d.to_string(),
        _ => format!("{}/SourClientData", crate::install::home().display()),
    }
}

/// The uuid of the account whose id is `activeAccountId`, else of the
/// first one, else nobody ("").
pub fn active_uuid(state: &Value) -> String {
    let accounts = state["accounts"].as_array().cloned().unwrap_or_default();
    let active = state["activeAccountId"].as_str().unwrap_or("");
    let account = accounts.iter().find(|a| a["id"].as_str() == Some(active)).or(accounts.first());
    account.and_then(|a| a["uuid"].as_str()).unwrap_or("").to_string()
}

fn log_file(data: &str) -> String {
    crate::launch::jpath(&format!("{}\\stats\\playtime.tsv", crate::launch::jpath(data)))
}

/// The log's lines, split on \n, \r\n or \r. Unreadable or not UTF-8 = no lines.
fn lines(data: &str) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(log_file(data)) else { return Vec::new() };
    let mut out: Vec<String> = text.replace("\r\n", "\n").replace('\r', "\n").split('\n').map(str::to_string).collect();
    if text.ends_with('\n') || text.ends_with('\r') {
        out.pop();
    }
    out
}

/// One-time backfill: stamp `uuid` onto rows written before the account column existed.
///
/// Who played those sessions was never recorded, so the choice is between giving them to somebody and
/// dropping the history; they go to whoever is signed in the first time Playtime opens. After it runs
/// there are no unattributed rows left, so every later query skips it. Never runs with nobody signed in.
///
/// watch.rs appends to the same file when a game ends. The rewrite goes to a temp file, and the log is read
/// again just before the swap: if it changed meanwhile, nothing is replaced (`Ok(false)`) and the next query
/// tries again, so an appended row is never lost.
pub fn attribute_legacy(data: &str, uuid: &str) -> std::io::Result<bool> {
    let uuid = uuid.replace(['\t', '\n', '\r'], " ");
    if uuid.trim().is_empty() {
        return Ok(false);
    }
    rewrite(data, |row| {
        let parts: Vec<&str> = row.split('\t').collect();
        if parts.len() >= 6 && !java_blank(parts[5]) {
            return None;
        }
        let mut padded = row.to_string();
        for _ in parts.len()..5 {
            padded.push('\t'); // a short legacy row still has to land in column 6
        }
        if parts.len() >= 6 {
            padded.truncate(padded.len() - parts[5].len());
        } else {
            padded.push('\t');
        }
        padded.push_str(&uuid);
        Some(padded)
    })
}

/// A renamed profile keeps its hours: the log knows profiles by name only.
pub fn rename_profile(data: &str, old: &str, new: &str) {
    // watch.rs writes tabs and line breaks in a name as spaces
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let (old, new) = (clean(old), clean(new));
    let moved = || {
        rewrite(data, |row| {
            let mut parts: Vec<&str> = row.split('\t').collect();
            if parts.len() < 4 || parts[2] != old {
                return None;
            }
            parts[2] = &new;
            Some(parts.join("\t"))
        })
    };
    // false = another game's session was added meanwhile: read it again
    match (0..3).map(|_| moved()).find(|r| !matches!(r, Ok(false))) {
        Some(Ok(_)) => {}
        Some(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {} // nothing played yet
        Some(Err(e)) => slog!("[playtime] {old} -> {new}: the log kept the old name ({e})"),
        None => slog!("[playtime] {old} -> {new}: the log kept the old name (it kept changing)"),
    }
}

/// Runs `change` over every row and swaps the log in one step. Ok(false) = the log changed meanwhile, nothing written.
fn rewrite(data: &str, change: impl Fn(&str) -> Option<String>) -> std::io::Result<bool> {
    let path = std::path::PathBuf::from(log_file(data));
    let before = std::fs::read_to_string(&path)?;
    let mut rows: Vec<String> = before.replace("\r\n", "\n").replace('\r', "\n").split('\n').map(str::to_string).collect();
    if before.ends_with('\n') || before.ends_with('\r') {
        rows.pop();
    }
    let mut changed = false;
    for row in rows.iter_mut().filter(|r| !java_blank(r)) {
        if let Some(new) = change(row) {
            *row = new;
            changed = true;
        }
    }
    if !changed {
        return Ok(true);
    }
    let sep = if cfg!(windows) { "\r\n" } else { "\n" };
    let mut out = rows.join(sep);
    out.push_str(sep);
    let tmp = path.with_extension("tsv.tmp");
    std::fs::write(&tmp, out.as_bytes())?;
    if std::fs::read_to_string(&path)? != before {
        let _ = std::fs::remove_file(&tmp);
        return Ok(false);
    }
    std::fs::rename(&tmp, &path)?;
    Ok(true)
}

/// Does the log have rows with no account that a signed-in account would be stamped onto?
pub fn has_unattributed(data: &str, uuid: &str) -> bool {
    !uuid.trim().is_empty()
        && lines(data).iter().any(|line| {
            if java_blank(line) {
                return false;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            parts.len() < 6 || java_blank(parts[5])
        })
}

#[derive(Clone)]
pub struct Session {
    pub(crate) start: i64,
    end: i64,
    profile: String,
    version: String,
    pub(crate) servers: Vec<String>,
    account: String,
}

impl Session {
    pub(crate) fn duration(&self) -> i64 {
        (self.end - self.start).max(0)
    }
    pub(crate) fn belongs_to(&self, uuid: &str) -> bool {
        !java_blank(&self.account) && eq_ignore_case(&self.account, java_trim(uuid))
    }
}

/// Every session row in the log.
pub(crate) fn read_all(data: &str) -> Vec<Session> {
    let mut out = Vec::new();
    for line in lines(data) {
        if java_blank(&line) {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 4 {
            continue;
        }
        let (Ok(start), Ok(end)) = (java_trim(parts[0]).parse::<i64>(), java_trim(parts[1]).parse::<i64>()) else { continue };
        let mut servers: Vec<String> = Vec::new();
        if parts.len() >= 5 && !java_blank(parts[4]) {
            for host in parts[4].split(',') {
                let clean = normalize_host(host);
                if !clean.is_empty() && !servers.contains(&clean) {
                    servers.push(clean);
                }
            }
        }
        let account = if parts.len() >= 6 { java_trim(parts[5]).to_string() } else { String::new() };
        out.push(Session { start, end, profile: parts[2].to_string(), version: parts[3].to_string(), servers, account });
    }
    out
}

/// The id the backend files THIS session log's total under, so two
/// PCs add up on the website instead of the bigger one winning. Kept in `<data>/stats/playtime-device.txt`
/// beside the log it names. 32 lowercase hex, `None` only when the stats folder cannot be written.
///
/// Made from the log's FIRST session start when there is one, so a data folder copied to a second PC before
/// the id existed carries the same id as the original (one history, one id: it can never be counted twice).
/// Two separate PCs never share a first start to the millisecond. Kept once made, because a crashed session
/// recovered later can be filed above the old first row and must not change the id. Derived exactly as the ids
/// existing installs already hold.
pub(crate) fn device_id(data: &str) -> Option<String> {
    let file = crate::launch::jpath(&format!("{}\\stats\\playtime-device.txt", crate::launch::jpath(data)));
    let valid = |s: &str| s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if let Ok(held) = std::fs::read_to_string(&file) {
        let held = held.trim().to_string();
        if valid(&held) {
            return Some(held);
        }
    }
    let made = match read_all(data).first() {
        Some(first) => {
            use sha2::{Digest, Sha256};
            let hash = Sha256::digest(format!("sourclient-playtime-device|{}", first.start).as_bytes());
            hash.iter().take(16).map(|b| format!("{b:02x}")).collect::<String>()
        }
        None => {
            let mut bytes = [0u8; 16];
            crate::msauth::random(&mut bytes).ok()?;
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
        }
    };
    let path = std::path::Path::new(&file);
    std::fs::create_dir_all(path.parent()?).ok()?;
    let tmp = format!("{file}.tmp");
    std::fs::write(&tmp, &made).ok()?;
    std::fs::rename(&tmp, path).ok()?;
    Some(made)
}

pub(crate) fn normalize_host(raw: &str) -> String {
    let mut host = java_trim(raw);
    while let Some(rest) = host.strip_suffix('.') {
        host = rest;
    }
    java_trim(host).to_lowercase()
}

/// Trailing dots stripped, then trimmed.
fn strip_dots(server: &str) -> String {
    java_trim(server.trim_end_matches('.')).to_string()
}

/// The `playtime` push for `state` (accounts, settings), at `now`.
pub fn query(state: &Value, data: &str, q: &Query, now: DateTime<Local>) -> Value {
    let uuid = active_uuid(state);
    let all: Vec<Session> = read_all(data).into_iter().filter(|s| s.belongs_to(&uuid)).collect();
    let cutoff = cutoff_for(&q.range, now);

    let mut profiles: Vec<String> = Vec::new();
    let mut versions: Vec<String> = Vec::new();
    for s in &all {
        if !java_blank(&s.profile) {
            tree_insert(&mut profiles, &s.profile);
        }
        if !java_blank(&s.version) {
            tree_insert(&mut versions, &s.version);
        }
    }
    let date_key = match state["settings"]["playtimeDateFormat"].as_str() {
        Some(k) if !java_blank(k) => k.to_string(),
        _ => "iso".to_string(),
    };
    let pattern = DATE_FORMATS.iter().find(|f| f.0 == date_key).map(|f| f.2).unwrap_or(DATE_FORMATS[0].2);

    let mut rows = Vec::new();
    let mut kept: Vec<Session> = Vec::new();
    let mut total_ms = 0i64;
    let mut max_minutes = 1i64;
    let mut version_ms = JavaMap::default();
    let mut server_ms = JavaMap::default();
    for s in &all {
        if s.start < cutoff {
            continue;
        }
        if q.profile != "All profiles" && q.profile != s.profile {
            continue;
        }
        if q.version != "All versions" && q.version != s.version {
            continue;
        }
        let server_list: Vec<String> = s.servers.iter().filter(|x| !java_blank(x)).map(|x| strip_dots(x)).collect();
        let servers = server_list.join(", ");
        if !q.search.is_empty() {
            let haystack = format!("{servers} {} {}", s.profile, s.version).to_lowercase();
            if !haystack.contains(&q.search) {
                continue;
            }
        }
        let minutes = java_round(s.duration() as f64 / 60_000.0).max(1);
        max_minutes = max_minutes.max(minutes);
        rows.push(json!({
            "date": local(s.start).format(pattern).to_string(),
            "minutes": minutes,
            "duration": human_duration(minutes),
            "profile": s.profile,
            "version": s.version,
            "servers": if servers.is_empty() { "\u{2014}".to_string() } else { servers },
            "startMs": s.start,
            "serverList": server_list,
        }));
        kept.push(s.clone());
        total_ms += s.duration();
        if !java_blank(&s.version) {
            version_ms.merge(&s.version, s.duration());
        }
        for server in &s.servers {
            server_ms.merge(server, s.duration());
        }
    }
    let top_version = version_ms.max_key().unwrap_or_else(|| "\u{2014}".into());
    let top_server = server_ms.max_key().unwrap_or_else(|| "\u{2014}".into());

    let with_all = |all: &str, values: &[String]| -> Vec<String> { std::iter::once(all.to_string()).chain(values.iter().cloned()).collect() };
    json!({
        "ok": true,
        "rows": rows,
        "maxMinutes": max_minutes,
        "summary": format!("{} sessions   \u{b7}   {} total   \u{b7}   most played {}   \u{b7}   top server {}",
            rows.len(), human_ms(total_ms), top_version, top_server),
        "ranges": RANGES,
        "profiles": with_all("All profiles", &profiles),
        "versions": with_all("All versions", &versions),
        "dateFormats": DATE_FORMATS.iter().map(|f| json!({ "key": f.0, "label": f.1 })).collect::<Vec<_>>(),
        "dateFormat": DATE_FORMATS.iter().find(|f| f.0 == date_key).map(|f| f.0).unwrap_or(DATE_FORMATS[0].0),
        "stats": stats(&kept, &q.chart, now),
    })
}

fn stats(kept: &[Session], chart_mode: &str, now: DateTime<Local>) -> Value {
    let today = now.date_naive();
    let total: i64 = kept.iter().map(Session::duration).sum();
    let mut out = Map::new();
    out.insert("total".into(), json!(human_ms(total)));
    out.insert("sessions".into(), json!(kept.len()));

    // trend: the last 7 days against the 7 before them (rolling, by local start day).
    let (week_ago, two_weeks_ago) = (today - Days::days(6), today - Days::days(13));
    let (mut recent, mut previous) = (0i64, 0i64);
    for s in kept {
        let day = day_of(s.start);
        if day >= week_ago {
            recent += s.duration();
        } else if day >= two_weeks_ago {
            previous += s.duration();
        }
    }
    out.insert("recent".into(), json!(human_ms(recent)));
    if previous <= 0 {
        out.insert("delta".into(), Value::Null);
        out.insert("deltaUp".into(), json!(false));
    } else {
        let percent = java_round((recent - previous) as f64 * 100.0 / previous as f64);
        let sign = if percent >= 0 { "+" } else { "\u{2212}" };
        out.insert("delta".into(), json!(format!("{sign}{}% compared to last week", percent.abs())));
        out.insert("deltaUp".into(), json!(percent >= 0));
    }

    // longest: first strictly longer wins.
    let mut best: Option<&Session> = None;
    for s in kept {
        if best.map_or(true, |b| s.duration() > b.duration()) {
            best = Some(s);
        }
    }
    out.insert(
        "longest".into(),
        match best {
            None => json!({ "value": "\u{2014}", "detail": "No sessions yet" }),
            Some(b) => json!({ "value": human_ms(b.duration()), "detail": local(b.start).format("%b %-d").to_string() }),
        },
    );

    // streaks: a run survives today until today is over.
    let mut days: Vec<NaiveDate> = kept.iter().map(|s| day_of(s.start)).collect();
    days.sort();
    days.dedup();
    let (mut best_run, mut run, mut prev) = (0, 0, None::<NaiveDate>);
    for day in &days {
        run = if prev.map_or(false, |p| p + Days::days(1) == *day) { run + 1 } else { 1 };
        best_run = best_run.max(run);
        prev = Some(*day);
    }
    let mut current = 0;
    if let Some(last) = days.last() {
        if *last == today || *last == today - Days::days(1) {
            let mut cursor = *last;
            while days.binary_search(&cursor).is_ok() {
                current += 1;
                cursor = cursor - Days::days(1);
            }
        }
    }
    let n_days = |n: i32| if n == 1 { "1 day".to_string() } else { format!("{n} days") };
    out.insert("streak".into(), json!(n_days(current)));
    out.insert(
        "streakBest".into(),
        json!(if best_run == 0 { "Nothing yet".to_string() } else { format!("Best streak: {}", n_days(best_run)) }),
    );
    out.insert("chart".into(), chart(kept, chart_mode == "week", today));
    out.insert("servers".into(), servers(kept));
    Value::Object(out)
}

/// The last 14 days or the last 12 Monday-weeks; empty buckets kept.
fn chart(kept: &[Session], weekly: bool, today: NaiveDate) -> Value {
    let monday = |d: NaiveDate| d - Days::days(d.weekday().num_days_from_monday() as i64);
    let buckets = if weekly { 12 } else { 14 };
    let anchor = if weekly { monday(today) } else { today };
    let keys: Vec<NaiveDate> = (0..buckets)
        .rev()
        .map(|i| if weekly { anchor - Days::weeks(i) } else { anchor - Days::days(i) })
        .collect();
    let mut totals = vec![0i64; keys.len()];
    for s in kept {
        let day = day_of(s.start);
        if day < keys[0] {
            continue;
        }
        let key = if weekly { monday(day) } else { day };
        if let Some(i) = keys.iter().position(|k| *k == key) {
            totals[i] += s.duration();
        }
    }
    let max = totals.iter().copied().max().unwrap_or(0);
    let label = if weekly { "%-d %b" } else { "%b %-d" };
    let bars: Vec<Value> = keys
        .iter()
        .zip(&totals)
        .map(|(k, v)| {
            json!({
                "label": k.format(label).to_string(),
                "value": human_short(*v),
                "fraction": if max <= 0 { 0 } else { java_round(*v as f64 * 100.0 / max as f64) },
            })
        })
        .collect();
    json!({ "mode": if weekly { "week" } else { "day" }, "bars": bars })
}

/// Every server in the filtered set, biggest first (a stable sort over `JavaMap` order), five rows.
fn servers(kept: &[Session]) -> Value {
    let mut by_server = JavaMap::default();
    for s in kept {
        for server in &s.servers {
            if !java_blank(server) {
                by_server.merge(&strip_dots(server), s.duration());
            }
        }
    }
    let mut sorted = by_server.entries_in_java_order();
    sorted.sort_by(|a, b| b.1.cmp(&a.1));
    let max = sorted.first().map(|e| e.1).unwrap_or(0);
    let rows: Vec<Value> = sorted
        .iter()
        .take(5)
        .map(|(name, v)| {
            json!({
                "name": name,
                "value": human_short(*v),
                "fraction": if max <= 0 { 0 } else { java_round(*v as f64 * 100.0 / max as f64) },
            })
        })
        .collect();
    json!(rows)
}

fn cutoff_for(range: &str, now: DateTime<Local>) -> i64 {
    let midnight = |d: NaiveDate| -> i64 {
        let naive = d.and_hms_opt(0, 0, 0).unwrap();
        // atStartOfDay: in a DST gap, the first valid instant after it.
        Local.from_local_datetime(&naive).earliest()
            .or_else(|| Local.from_local_datetime(&(naive + chrono::Duration::hours(1))).earliest())
            .map(|t| t.timestamp_millis())
            .unwrap_or(i64::MIN)
    };
    let today = now.date_naive();
    let now_ms = now.timestamp_millis();
    match range {
        "Today" => midnight(today),
        "Last 7 days" => now_ms - 7 * 24 * 3_600_000,
        "Last 30 days" => now_ms - 30 * 24 * 3_600_000,
        "This month" => midnight(today.with_day(1).unwrap()),
        "This year" => midnight(today.with_ordinal(1).unwrap()),
        _ => i64::MIN,
    }
}

fn local(ms: i64) -> DateTime<Local> {
    Local.timestamp_millis_opt(ms).single().unwrap_or_else(|| Local.timestamp_millis_opt(0).unwrap())
}

pub(crate) fn day_of(ms: i64) -> NaiveDate {
    local(ms).date_naive()
}

/// Rounds half up, for the ranges used here: floor(x + 0.5).
fn java_round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// "105h 44m".
fn human_ms(ms: i64) -> String {
    let minutes = java_round(ms as f64 / 60_000.0);
    format!("{}h {}m", minutes / 60, minutes % 60)
}

/// "2.6h" / "29m" / "—". The decimal rounds HALF_UP: 75 min is "1.3h", where Rust's `{:.1}` says 1.2.
fn human_short(ms: i64) -> String {
    let minutes = java_round(ms as f64 / 60_000.0);
    if minutes <= 0 {
        return "\u{2014}".into();
    }
    if minutes < 60 {
        return format!("{minutes}m");
    }
    let tenths = (2 * minutes + 6) / 12; // minutes / 6, rounded half up
    format!("{}.{}h", tenths / 10, tenths % 10)
}

fn human_duration(minutes: i64) -> String {
    if minutes < 60 {
        return format!("{minutes}m");
    }
    let (hours, rest) = (minutes / 60, minutes % 60);
    if rest == 0 { format!("{hours}h") } else { format!("{hours}h {rest}m") }
}

/// Strips chars <= U+0020 only.
fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// Empty or only whitespace.
fn java_blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

fn eq_ignore_case(a: &str, b: &str) -> bool {
    crate::shots::compare_ignore_case(a, b) == Ordering::Equal
}

/// Case-insensitive sorted insert, first spelling kept.
fn tree_insert(set: &mut Vec<String>, value: &str) {
    if let Err(at) = set.binary_search_by(|x| crate::shots::compare_ignore_case(x, value)) {
        set.insert(at, value.to_string());
    }
}

/// A `HashMap<String, Long>` filled ONLY through `merge`, walked in the order Java's would iterate:
/// by bucket (`hashCode` spread over the table size), and inside a bucket **newest key first** -
/// `HashMap.merge` puts a new node at the HEAD of its bin (`put` appends; this models merge only).
/// The table size is simulated call by call, because `merge` resizes BEFORE it looks the key up
/// (`size > threshold`), so even a merge into an existing key can grow the table, and a bin reaching
/// 8 nodes below 64 buckets resizes instead of treeifying. A bin treeified at 64+ buckets is not
/// modelled (8 colliding server names in one filtered set).
#[derive(Default)]
pub(crate) struct JavaMap {
    keys: Vec<String>,
    values: Vec<i64>,
    index: HashMap<String, usize>,
    capacity: usize,
}

fn java_spread(key: &str) -> u32 {
    let h = key.encode_utf16().fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(u as i32)) as u32;
    h ^ (h >> 16)
}

impl JavaMap {
    pub(crate) fn merge(&mut self, key: &str, value: i64) {
        if self.capacity == 0 {
            self.capacity = 16;
        } else if self.keys.len() > self.capacity * 3 / 4 {
            self.capacity *= 2;
        }
        match self.index.get(key) {
            Some(&i) => self.values[i] += value,
            None => {
                let bucket = java_spread(key) as usize & (self.capacity - 1);
                let bin = self.keys.iter().filter(|k| java_spread(k) as usize & (self.capacity - 1) == bucket).count();
                self.index.insert(key.to_string(), self.keys.len());
                self.keys.push(key.to_string());
                self.values.push(value);
                if bin >= 7 && self.capacity < 64 {
                    self.capacity *= 2; // treeifyBin on a small table resizes instead
                }
            }
        }
    }

    fn entries_in_java_order(&self) -> Vec<(String, i64)> {
        let mask = self.capacity.max(16) - 1;
        let mut order: Vec<usize> = (0..self.keys.len()).collect();
        order.sort_by_key(|&i| (java_spread(&self.keys[i]) as usize & mask, std::cmp::Reverse(i)));
        order.into_iter().map(|i| (self.keys[i].clone(), self.values[i])).collect()
    }

    /// `entrySet().stream().max(comparingByValue())`: the FIRST of the largest, in Java order.
    pub(crate) fn max_key(&self) -> Option<String> {
        let mut best: Option<(String, i64)> = None;
        for (k, v) in self.entries_in_java_order() {
            if best.as_ref().map_or(true, |b| v > b.1) {
                best = Some((k, v));
            }
        }
        best.map(|b| b.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_match_java() {
        assert_eq!(human_short(75 * 60_000), "1.3h"); // 1.25 rounds half up to 1.3
        assert_eq!(human_short(69 * 60_000), "1.2h"); // 1.15 -> 1.2
        assert_eq!(human_short(29 * 60_000), "29m");
        assert_eq!(human_short(0), "\u{2014}");
        assert_eq!(human_ms(6_344 * 60_000), "105h 44m");
        assert_eq!(java_round(-2.5), -2);
        assert_eq!(human_duration(120), "2h");
        assert_eq!(normalize_host(" Mc.Hypixel.NET.. "), "mc.hypixel.net");
        // Java HashMap order, not insertion order: "zz".hashCode() = 3904 -> bucket 0, "a" = 97 -> 1,
        // so on a tie Java's max() returns "zz" although "a" was put second.
        let mut m = JavaMap::default();
        m.merge("a", 5);
        m.merge("zz", 5);
        assert_eq!(m.max_key().as_deref(), Some("zz"));
        // 14 keys -> one resize to 32; same-bucket keys come out newest first. Order printed by jshell.
        let mut m = JavaMap::default();
        for i in 1..=14 {
            m.merge(&format!("s{i}.example.net"), 5);
        }
        let got: Vec<String> = m.entries_in_java_order().into_iter().map(|e| e.0.split('.').next().unwrap().to_string()).collect();
        assert_eq!(got.join(","), "s5,s3,s8,s4,s13,s9,s1,s14,s2,s12,s11,s7,s10,s6");
    }

    /// `SOUR_PARITY_PLAYTIME={"state":<state.json path>,"data":..,"account":<id>,"query":{..},"out":<file>}`
    /// writes the push to `out` and prints `PARITY rewrite=<bool>`. Reads only (point it at a scratch copy).
    #[test]
    fn parity_playtime() {
        let Ok(spec) = std::env::var("SOUR_PARITY_PLAYTIME") else { return };
        let spec: Value = serde_json::from_str(&spec).expect("spec json");
        let text = std::fs::read_to_string(spec["state"].as_str().unwrap()).expect("state");
        let mut state: Value = serde_json::from_str(&text).expect("state json");
        if let Some(account) = spec["account"].as_str() {
            state["activeAccountId"] = json!(account);
        }
        if let Some(fmt) = spec["dateFormat"].as_str() {
            state["settings"]["playtimeDateFormat"] = json!(fmt);
        }
        let data = spec["data"].as_str().unwrap().to_string();
        let rewrite = has_unattributed(&data, &active_uuid(&state));
        let out = query(&state, &data, &Query::from_request(&spec["query"]), Local::now());
        // The result goes to a file: PowerShell 5.1 would re-encode "—" and "·" on the way through a pipe.
        std::fs::write(spec["out"].as_str().expect("out path"), out.to_string()).expect("write result");
        println!("PARITY rewrite={rewrite}");
    }
}

#[cfg(test)]
mod java_map_boundary {
    use super::JavaMap;

    fn order(m: &JavaMap) -> String {
        let keys: Vec<String> = m.entries_in_java_order().into_iter().map(|e| e.0.split('.').next().unwrap().to_string()).collect();
        format!("[{}]", keys.join(", "))
    }

    /// Orders printed by jshell (JDK 25) for the same calls: 13 keys stay in 16 buckets, and one more
    /// merge into an EXISTING key resizes to 32 first.
    #[test]
    fn thirteen_then_one_more_merge() {
        let mut m = JavaMap::default();
        for i in 1..=13 {
            m.merge(&format!("s{i}.example.net"), 5);
        }
        assert_eq!(order(&m), "[s5, s3, s12, s8, s4, s13, s11, s9, s7, s1, s10, s6, s2]");
        m.merge("s1.example.net", 5);
        assert_eq!(order(&m), "[s5, s3, s8, s4, s13, s9, s1, s2, s12, s11, s7, s10, s6]");
    }

    #[test]
    fn legacy_rows_get_the_signed_in_account_once() {
        let dir = std::env::temp_dir().join(format!("sour-pt-legacy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("stats")).unwrap();
        let data = dir.to_string_lossy().to_string();
        let file = dir.join("stats/playtime.tsv");
        // 4 columns, 5 columns, a blank 6th, a blank line, an already-stamped row
        std::fs::write(&file, "1\t2\tp\t1.8.9\n3\t4\tp\t1.8.9\ta.net\n5\t6\tp\t1.8.9\t\t  \n\n7\t8\tp\t1.8.9\t\tother\n").unwrap();
        assert!(!super::has_unattributed(&data, ""), "nobody signed in = nothing to stamp");
        assert!(super::has_unattributed(&data, "u1"));
        assert_eq!(super::attribute_legacy(&data, "u1").unwrap(), true);
        let sep = if cfg!(windows) { "\r\n" } else { "\n" };
        let want = ["1\t2\tp\t1.8.9\t\tu1", "3\t4\tp\t1.8.9\ta.net\tu1", "5\t6\tp\t1.8.9\t\tu1", "", "7\t8\tp\t1.8.9\t\tother"].join(sep) + sep;
        assert_eq!(std::fs::read_to_string(&file).unwrap(), want);
        assert!(!super::has_unattributed(&data, "u1"), "runs once");
        assert_eq!(super::read_all(&data).iter().filter(|s| s.belongs_to("u1")).count(), 3);
        assert!(!dir.join("stats/playtime.tsv.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_renamed_profile_keeps_its_hours() {
        let dir = std::env::temp_dir().join(format!("sour-pt-rename-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let data = dir.to_string_lossy().to_string();
        super::rename_profile(&data, "a", "b"); // no log yet: nothing happens
        assert!(!dir.exists());
        std::fs::create_dir_all(dir.join("stats")).unwrap();
        let file = dir.join("stats/playtime.tsv");
        std::fs::write(&file, "1\t2\t.\t1.8.9\ta.net\tu1\n3\t4\tOther\t1.8.9\t\t.\n\n5\t6\t.\t1.8.9\n").unwrap();
        super::rename_profile(&data, ".", "Sour Client");
        let sep = if cfg!(windows) { "\r\n" } else { "\n" };
        let want = ["1\t2\tSour Client\t1.8.9\ta.net\tu1", "3\t4\tOther\t1.8.9\t\t.", "", "5\t6\tSour Client\t1.8.9"].join(sep) + sep;
        assert_eq!(std::fs::read_to_string(&file).unwrap(), want);
        super::rename_profile(&data, "Sour Client", "sour client");
        assert_eq!(super::read_all(&data).iter().filter(|s| s.profile == "sour client").count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn device_id_comes_from_the_first_session_and_sticks() {
        let dir = std::env::temp_dir().join(format!("sour-pt-device-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("stats")).unwrap();
        let data = dir.to_string_lossy().to_string();
        std::fs::write(dir.join("stats/playtime.tsv"), "1700000000000\t1700000600000\tp\t1.8.9\t\tabc\n").unwrap();
        // a fixed vector: this first start always gives this id
        assert_eq!(super::device_id(&data).as_deref(), Some("cdc894cc391a5751f7b4e8ee16ae0b09"));
        // an older session filed above it later (a recovered crash) must not move the id
        std::fs::write(dir.join("stats/playtime.tsv"), "1600000000000\t1600000600000\tp\t1.8.9\t\tabc\n").unwrap();
        assert_eq!(super::device_id(&data).as_deref(), Some("cdc894cc391a5751f7b4e8ee16ae0b09"));
        // no history: random, still 32 hex, and kept
        std::fs::remove_dir_all(&dir).unwrap();
        let fresh = super::device_id(&data).unwrap();
        assert_eq!(fresh.len(), 32);
        assert_eq!(super::device_id(&data).unwrap(), fresh);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
