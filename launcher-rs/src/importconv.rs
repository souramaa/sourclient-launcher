//! Turning another client's `options.txt` into one the profile's OWN version reads correctly.
//!
//! The import copies a file written by some version of the game (Lunar and Badlion share `.minecraft`, so the
//! last version played wins) into a profile that may run 1.8.9, 1.21.11 or 26.3. Two shapes exist:
//!
//! - **Legacy (1.8.9)**: key binds are LWJGL2 key CODES (`key_key.forward:17`, mouse `-100..`), no `version:`
//!   line, packs listed by bare name (`resourcePacks:["Pack.zip"]`), languages `en_US`.
//! - **Modern (1.13+)**: key binds are NAMES (`key_key.forward:key.keyboard.w`), a `version:` data version,
//!   packs listed as `file/Pack.zip` next to built-ins (`vanilla`, `fabric`...), languages `en_us`.
//!
//! What each version does with the other's shape, read out of the jars:
//! - 1.8.9 parses every key value with `Integer.parseInt`; a NAME is a "bad option" and the bind falls back to
//!   its default. It matches packs by exact name, so `file/Pack.zip` is never found. → translate.
//! - Modern runs Mojang's `OptionsKeyLwjgl3Fix` (data version 1344) on any file older than that, and the fix calls
//!   `Integer.parseInt` with NO catch - a file holding names but no `version:` line is not safe to hand it. Modern
//!   finds a pack without the `file/` prefix by itself, but **drops every pack whose pack_format is not its own
//!   unless it is also listed in `incompatibleResourcePacks`** (`Options.loadSelectedResourcePacks`) - which is
//!   every 1.8.9 pack. → translate.
//! - Both versions save the pack list LOWEST priority first (1.8.9's pack screen `azo` reverses its list with
//!   `Collections.reverse` before saving), so the ORDER carries across unchanged.
//!
//! Legacy → modern translates the keys here and stamps `version:1446` (`OptionsKeyTranslationFix`), so the
//! game's two key fixes are skipped and every later fix (graphics mode 2556, ambient occlusion 3214, text
//! background...) still runs on the 1.8.9 values. Modern → legacy drops the `version:` line, so a later switch
//! of the profile back to a modern version lets Mojang's fixer upgrade the (by then numeric) keys again.

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Era {
    /// 1.8.x: LWJGL2 key codes.
    Legacy,
    /// 1.13 and later: key names.
    Modern,
}

/// The era a Minecraft version reads options in. Everything SourClient ships past 1.8.9 is modern.
pub fn era_of_version(version: &str) -> Era {
    let v = version.trim();
    if v.starts_with("1.8") || v.starts_with("1.7") {
        Era::Legacy
    } else {
        Era::Modern
    }
}

/// The data version of `OptionsKeyTranslationFix`, the later of the two key fixes.
pub const KEY_FIXES_DONE: &str = "1446";
/// Data version 1139 is 1.13's first; anything at or past it stores key names.
const FIRST_MODERN_DATA_VERSION: i64 = 1139;

/// LWJGL2 key code → the GLFW name's tail (`key.keyboard.<tail>`), exactly as `OptionsKeyLwjgl3Fix` maps it
/// (read out of the 26.3 jar).
const KEYS: &[(i32, &str)] = &[
    (0, "unknown"), (1, "escape"), (2, "1"), (3, "2"), (4, "3"), (5, "4"), (6, "5"), (7, "6"), (8, "7"), (9, "8"),
    (10, "9"), (11, "0"), (12, "minus"), (13, "equal"), (14, "backspace"), (15, "tab"), (16, "q"), (17, "w"),
    (18, "e"), (19, "r"), (20, "t"), (21, "y"), (22, "u"), (23, "i"), (24, "o"), (25, "p"), (26, "left.bracket"),
    (27, "right.bracket"), (28, "enter"), (29, "left.control"), (30, "a"), (31, "s"), (32, "d"), (33, "f"),
    (34, "g"), (35, "h"), (36, "j"), (37, "k"), (38, "l"), (39, "semicolon"), (40, "apostrophe"),
    (41, "grave.accent"), (42, "left.shift"), (43, "backslash"), (44, "z"), (45, "x"), (46, "c"), (47, "v"),
    (48, "b"), (49, "n"), (50, "m"), (51, "comma"), (52, "period"), (53, "slash"), (54, "right.shift"),
    (55, "keypad.multiply"), (56, "left.alt"), (57, "space"), (58, "caps.lock"), (59, "f1"), (60, "f2"),
    (61, "f3"), (62, "f4"), (63, "f5"), (64, "f6"), (65, "f7"), (66, "f8"), (67, "f9"), (68, "f10"),
    (69, "num.lock"), (70, "scroll.lock"), (71, "keypad.7"), (72, "keypad.8"), (73, "keypad.9"),
    (74, "keypad.subtract"), (75, "keypad.4"), (76, "keypad.5"), (77, "keypad.6"), (78, "keypad.add"),
    (79, "keypad.1"), (80, "keypad.2"), (81, "keypad.3"), (82, "keypad.0"), (83, "keypad.decimal"), (87, "f11"),
    (88, "f12"), (100, "f13"), (101, "f14"), (102, "f15"), (103, "f16"), (104, "f17"), (105, "f18"), (113, "f19"),
    (141, "keypad.equal"), (156, "keypad.enter"), (157, "right.control"), (181, "keypad.divide"),
    (183, "print.screen"), (184, "right.alt"), (197, "pause"), (199, "home"), (200, "up"), (201, "page.up"),
    (203, "left"), (205, "right"), (207, "end"), (208, "down"), (209, "page.down"), (210, "insert"),
    (211, "delete"), (219, "left.win"), (220, "right.win"),
];

/// `-100` left, `-99` right, `-98` middle, then `key.mouse.4`... (`OptionsKeyLwjgl3Fix`: `i + 101`).
pub fn key_name(code: i32) -> String {
    match code {
        -100 => "key.mouse.left".into(),
        -99 => "key.mouse.right".into(),
        -98 => "key.mouse.middle".into(),
        c if c < 0 => format!("key.mouse.{}", c + 101),
        c => match KEYS.iter().find(|(k, _)| *k == c) {
            Some((_, tail)) => format!("key.keyboard.{tail}"),
            None => "key.keyboard.unknown".into(),
        },
    }
}

/// The reverse: a modern name back to the 1.8.9 code. `None` for a key 1.8.9 has no code for (F20+, the
/// `world.1` keys, a `scancode.` bind), which then stays unbound rather than landing on the wrong key.
pub fn key_code(name: &str) -> Option<i32> {
    let name = name.trim();
    match name {
        "key.mouse.left" => return Some(-100),
        "key.mouse.right" => return Some(-99),
        "key.mouse.middle" => return Some(-98),
        "key.keyboard.unknown" | "key.unknown" | "" => return Some(0),
        _ => {}
    }
    if let Some(n) = name.strip_prefix("key.mouse.") {
        return n.parse::<i32>().ok().filter(|n| (1..=16).contains(n)).map(|n| n - 101);
    }
    // `key.keyboard.w`, or the pre-1446 `key.w` a half-fixed file can hold
    let tail = name.strip_prefix("key.keyboard.").or_else(|| name.strip_prefix("key."))?;
    KEYS.iter().find(|(_, t)| *t == tail).map(|(c, _)| *c)
}

/// The `key_` lines of an options.txt as `target` stores them, for a new profile. One with no equivalent there is
/// left out, so that action keeps the game's default; an unbound one stays unbound.
pub fn carried_keys(text: &str, target: Era) -> Vec<(String, String)> {
    let value_for = |v: &str| match (v.parse::<i32>(), target) {
        (Ok(_), Era::Legacy) => Some(v.to_string()),
        (Ok(code), Era::Modern) if code < -100 || (code > 0 && !KEYS.iter().any(|(k, _)| *k == code)) => None,
        (Ok(code), Era::Modern) => Some(key_name(code)),
        (Err(_), Era::Legacy) => key_code(v).map(|c| c.to_string()),
        (Err(_), Era::Modern) if v.starts_with("key.keyboard.") || v.starts_with("key.mouse.") || v.starts_with("scancode.") => Some(v.to_string()),
        (Err(_), Era::Modern) => key_code(v).map(key_name), // a pre-1446 `key.w`
    };
    let (lines, _, _) = parse(text);
    let keys = lines.iter().filter_map(|l| Some((l.key.as_deref().filter(|k| k.starts_with("key_"))?, value(l).trim())));
    keys.filter(|(_, v)| !v.is_empty()).filter_map(|(k, v)| Some((k.to_string(), value_for(v)?))).collect()
}

fn has_keys(text: &str) -> bool {
    text.lines().any(|l| l.starts_with("key_"))
}

/// A new profile's keybinds wait here until its first launch: an options.txt written any earlier would switch off
/// the first-launch defaults (prelaunch.rs).
fn waiting_keys(instance: &std::path::Path) -> std::path::PathBuf {
    instance.join("sourclient").join("new-profile-keybinds.txt")
}

/// Keep `from`'s keybinds for `to`, a profile that has none yet.
pub fn stage_keys(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    let read = |p: std::path::PathBuf| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    if from == to || has_keys(&read(to.join("options.txt"))) {
        return Ok(());
    }
    // A profile that was never launched still has its own waiting.
    let text = Some(read(from.join("options.txt"))).filter(|t| has_keys(t)).unwrap_or_else(|| read(waiting_keys(from)));
    let keys: Vec<&str> = text.lines().filter(|l| l.starts_with("key_")).collect();
    if keys.is_empty() {
        return Ok(());
    }
    let file = waiting_keys(to);
    std::fs::create_dir_all(to.join("sourclient"))?;
    std::fs::write(file, keys.join("\n") + "\n")
}

/// The waiting keybinds in `version`'s form, taken out of the way. Empty when the profile already has keybinds.
pub fn take_staged_keys(instance: &std::path::Path, version: &str) -> Vec<(String, String)> {
    let file = waiting_keys(instance);
    let Ok(text) = std::fs::read_to_string(&file) else { return vec![] };
    let own = std::fs::read(instance.join("options.txt")).map(|b| has_keys(&String::from_utf8_lossy(&b))).unwrap_or(false);
    let _ = std::fs::remove_file(&file);
    if own {
        return vec![];
    }
    carried_keys(&text, era_of_version(version))
}

/// One line: `key` is everything before the FIRST colon (as both versions split it), None for a line without.
struct Line {
    key: Option<String>,
    raw: String,
}

/// The lines, the file's own line ending, and whether it ended with one.
fn parse(text: &str) -> (Vec<Line>, &'static str, bool) {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let ends = text.ends_with('\n');
    let body = match text.strip_suffix('\n') {
        Some(t) => t.strip_suffix('\r').unwrap_or(t),
        None => text,
    };
    if text.is_empty() {
        return (vec![], newline, false);
    }
    let lines = body
        .split('\n')
        .map(|l| {
            let l = l.strip_suffix('\r').unwrap_or(l).to_string();
            let key = l.find(':').filter(|&c| c > 0).map(|c| l[..c].to_string());
            Line { key, raw: l }
        })
        .collect();
    (lines, newline, ends)
}

fn value(line: &Line) -> &str {
    match &line.key {
        Some(k) => &line.raw[k.len() + 1..],
        None => "",
    }
}

/// Which shape a file is in: a `version:` past 1.13, or any key bound by NAME, makes it modern.
pub fn options_era(text: &str) -> Era {
    let (lines, _, _) = parse(text);
    for l in &lines {
        let Some(k) = &l.key else { continue };
        let v = value(l).trim();
        if k == "version" && v.parse::<i64>().map(|n| n >= FIRST_MODERN_DATA_VERSION).unwrap_or(false) {
            return Era::Modern;
        }
        if k.starts_with("key_") && v.starts_with("key.") {
            return Era::Modern;
        }
    }
    Era::Legacy
}

/// A `resourcePacks:` value as a list. Both versions write it with Gson; a file a person edited may not parse,
/// and then it is treated as empty rather than guessed at.
pub fn parse_pack_list(value: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(value.trim()).unwrap_or_default()
}

fn write_pack_list(packs: &[String]) -> String {
    serde_json::to_string(packs).unwrap_or_else(|_| "[]".into())
}

/// A pack's FOLDER name, whichever shape listed it: `file/Pack.zip` → `Pack.zip`. A modern entry without the
/// prefix is a built-in (`vanilla`, `fabric`, `programmer_art`, a mod's own) → None. A legacy list has no
/// built-ins, so every name in it is a file - except `vanilla`, which a modern game can leave in a shared file.
pub fn pack_file_name(entry: &str, era: Era) -> Option<String> {
    match entry.strip_prefix("file/") {
        Some(name) if !name.is_empty() => Some(name.to_string()),
        Some(_) => None,
        None if era == Era::Legacy && !entry.is_empty() && entry != "vanilla" => Some(entry.to_string()),
        None => None,
    }
}

/// The packs a file has APPLIED, as folder names, lowest priority first - what has to be in `resourcepacks/`.
pub fn applied_packs(text: &str) -> Vec<String> {
    let era = options_era(text);
    let (lines, _, _) = parse(text);
    let mut out: Vec<String> = Vec::new();
    for l in lines.iter().filter(|l| l.key.as_deref() == Some("resourcePacks")) {
        out = parse_pack_list(value(l)).iter().filter_map(|e| pack_file_name(e, era)).collect();
    }
    out
}

/// What the conversion did, for the receipt.
#[derive(Debug, Default, PartialEq)]
pub struct Converted {
    pub text: String,
    pub from: Option<Era>,
    pub keys_translated: usize,
    /// Binds 1.8.9 has no key for, left unbound: "key_key.x (key.keyboard.f20)".
    pub keys_dropped: Vec<String>,
    /// The applied packs as folder names, lowest priority first.
    pub packs: Vec<String>,
}

/// `xx_yy` → `xx_YY`, the case 1.8.9's language files are named in (`en_US.lang`).
fn legacy_lang(code: &str) -> String {
    match code.split_once('_') {
        Some((a, b)) => format!("{}_{}", a.to_lowercase(), b.to_uppercase()),
        None => code.to_string(),
    }
}

/// Rewrite `text` so a game of `target`'s era reads every bind and pack the way the source client had them.
/// Lines this does not touch are kept byte for byte; the line ending is the file's own.
pub fn convert_options(text: &str, target: Era) -> Converted {
    let from = options_era(text);
    let (lines, newline, ends) = parse(text);
    let mut out = Converted { from: Some(from), ..Default::default() };
    let mut rows: Vec<String> = Vec::with_capacity(lines.len() + 3);
    let mut applied: Vec<String> = Vec::new();
    let mut incompatible: Vec<String> = Vec::new();
    let mut pack_slot: Option<usize> = None;
    let mut incompatible_slot: Option<usize> = None;
    let have: HashMap<&str, &str> = lines.iter().filter_map(|l| l.key.as_deref().map(|k| (k, value(l).trim()))).collect();

    for l in &lines {
        let Some(key) = &l.key else {
            rows.push(l.raw.clone());
            continue;
        };
        let v = value(l);
        match (key.as_str(), from, target) {
            ("version", _, _) => continue, // re-stamped below for a modern target, dropped for a legacy one
            ("resourcePacks", _, _) => {
                applied = parse_pack_list(v).iter().filter_map(|e| pack_file_name(e, from)).collect();
                pack_slot = Some(rows.len());
                rows.push(String::new());
            }
            ("incompatibleResourcePacks", _, _) => {
                incompatible = parse_pack_list(v).iter().filter_map(|e| pack_file_name(e, from)).collect();
                incompatible_slot = Some(rows.len());
                rows.push(String::new());
            }
            (k, _, Era::Legacy) if k.starts_with("key_") => {
                let t = v.trim();
                if t.parse::<i32>().is_ok() {
                    rows.push(l.raw.clone());
                } else {
                    match key_code(t) {
                        Some(code) => {
                            out.keys_translated += 1;
                            rows.push(format!("{k}:{code}"));
                        }
                        None => {
                            out.keys_dropped.push(format!("{k} ({t})"));
                            rows.push(format!("{k}:0"));
                        }
                    }
                }
            }
            (k, _, Era::Modern) if k.starts_with("key_") => {
                let t = v.trim();
                match t.parse::<i32>() {
                    Ok(code) => {
                        out.keys_translated += 1;
                        rows.push(format!("{k}:{}", key_name(code)));
                    }
                    // a pre-1446 `key.w` would be skipped by the stamp below: finish it here
                    Err(_)
                        if t.starts_with("key.")
                            && !t.starts_with("key.keyboard.")
                            && !t.starts_with("key.mouse.")
                            && from == Era::Legacy =>
                    {
                        rows.push(format!("{k}:key.keyboard.{}", &t[4..]));
                    }
                    Err(_) => rows.push(l.raw.clone()),
                }
            }
            ("lang", _, Era::Legacy) => rows.push(format!("lang:{}", legacy_lang(v.trim()))),
            ("lang", _, Era::Modern) => rows.push(format!("lang:{}", v.trim().to_lowercase())),
            // modern stores ambient occlusion as on/off, 1.8.9 as 0 (off), 1 (minimum), 2 (maximum)
            ("ao", Era::Modern, Era::Legacy) => match v.trim() {
                "true" => rows.push("ao:2".into()),
                "false" => rows.push("ao:0".into()),
                _ => rows.push(l.raw.clone()),
            },
            // modern 0 fast / 1 fancy / 2 fabulous; 1.8.9 only knows fancy on or off
            ("graphicsMode", Era::Modern, Era::Legacy) => {
                rows.push(l.raw.clone());
                if !have.contains_key("fancyGraphics") {
                    rows.push(format!("fancyGraphics:{}", v.trim() != "0"));
                }
            }
            _ => rows.push(l.raw.clone()),
        }
    }

    // Packs: same order in both eras (lowest first). A modern target lists them as `file/...` after `vanilla`,
    // and ALSO as incompatible, or every pack made for another pack format is dropped at load.
    let (pack_row, incompatible_row) = match target {
        Era::Legacy => (write_pack_list(&applied), write_pack_list(&incompatible)),
        Era::Modern => {
            let mut list = vec!["vanilla".to_string()];
            list.extend(applied.iter().map(|p| format!("file/{p}")));
            let mut inc: Vec<String> = incompatible.iter().map(|p| format!("file/{p}")).collect();
            for p in &applied {
                let f = format!("file/{p}");
                if !inc.contains(&f) {
                    inc.push(f);
                }
            }
            (write_pack_list(&list), write_pack_list(&inc))
        }
    };
    if let Some(i) = pack_slot {
        rows[i] = format!("resourcePacks:{pack_row}");
    }
    match incompatible_slot {
        Some(i) => rows[i] = format!("incompatibleResourcePacks:{incompatible_row}"),
        None if target == Era::Modern && !applied.is_empty() => {
            let at = pack_slot.map_or(rows.len(), |i| i + 1);
            rows.insert(at, format!("incompatibleResourcePacks:{incompatible_row}"));
        }
        None => {}
    }
    if target == Era::Modern {
        match lines.iter().find(|l| l.key.as_deref() == Some("version")) {
            // a modern file keeps its own data version: the game upgrades it from there
            Some(v) if from == Era::Modern => rows.insert(0, v.raw.clone()),
            _ => rows.insert(0, format!("version:{KEY_FIXES_DONE}")),
        }
    }
    out.packs = applied;
    out.text = rows.join(newline);
    if ends || (!out.text.is_empty() && text.is_empty()) {
        out.text.push_str(newline);
    }
    out
}

/// A profile moved to another version (Edit profile → Version): its `options.txt` is converted to the new
/// version's era, so 1.8.9 does not read name-style binds (and drop them all) and 1.21.11 / 26.3 do not read
/// number-style ones. The file as it was is kept beside it as `options.txt.before-<new version>`.
/// Ok(None) = nothing to do (no file, or it is already in the new era's shape).
pub fn convert_instance_options(instance: &std::path::Path, new_version: &str) -> Result<Option<Converted>, String> {
    let file = instance.join("options.txt");
    let Ok(bytes) = std::fs::read(&file) else { return Ok(None) };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let target = era_of_version(new_version);
    if options_era(&text) == target {
        return Ok(None);
    }
    let converted = convert_options(&text, target);
    let backup = instance.join(format!("options.txt.before-{}", new_version.trim()));
    std::fs::write(&backup, &bytes).map_err(|e| e.to_string())?;
    std::fs::write(&file, &converted.text).map_err(|e| e.to_string())?;
    Ok(Some(converted))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const LEGACY: &str = "invertYMouse:false\r\nfov:0.125\r\nresourcePacks:[\"Bottom.zip\",\"Top Pack\"]\r\nincompatibleResourcePacks:[]\r\nlang:en_US\r\nao:2\r\nfancyGraphics:true\r\nkey_key.attack:-100\r\nkey_key.use:-99\r\nkey_key.forward:17\r\nkey_key.drop:16\r\nkey_key.sprint:29\r\nkey_key.hotbar.1:2\r\nkey_key.chat:20\r\nkey_key.pickItem:-98\r\nkey_key.smoothCamera:0\r\nkey_of.key.zoom:46\r\nkey_key.sourclient.freelook:-96\r\n";

    pub const MODERN: &str = "version:4671\nao:true\ngraphicsMode:1\nfov:0.0\nresourcePacks:[\"vanilla\",\"fabric\",\"file/Bottom.zip\",\"file/Top Pack\"]\nincompatibleResourcePacks:[\"file/Bottom.zip\"]\nlang:de_de\nkey_key.attack:key.mouse.left\nkey_key.use:key.mouse.right\nkey_key.forward:key.keyboard.w\nkey_key.drop:key.keyboard.q\nkey_key.sprint:key.keyboard.left.control\nkey_key.hotbar.1:key.keyboard.1\nkey_key.chat:key.keyboard.t\nkey_key.pickItem:key.mouse.middle\nkey_key.socialInteractions:key.keyboard.p\nkey_key.spectatorOutlines:key.keyboard.unknown\nkey_key.saveToolbarActivator:key.keyboard.f20\nkey_key.zoom:key.mouse.5\n";

    #[test]
    fn eras() {
        assert_eq!(era_of_version("1.8.9"), Era::Legacy);
        assert_eq!(era_of_version("1.21.11"), Era::Modern);
        assert_eq!(era_of_version("26.3"), Era::Modern);
        assert_eq!(options_era(LEGACY), Era::Legacy);
        assert_eq!(options_era(MODERN), Era::Modern);
        // a 1.13+ file that has not been told its version still reads as modern by its key names
        assert_eq!(options_era("key_key.forward:key.keyboard.w\n"), Era::Modern);
        // .minecraft as the clients left it: lowercase lang and file/ packs, numeric keys, no version
        assert_eq!(options_era("lang:en_us\nincompatibleResourcePacks:[\"file/X.zip\"]\nkey_key.forward:17\n"), Era::Legacy);
    }

    #[test]
    fn key_table_round_trips() {
        for (code, _) in KEYS {
            assert_eq!(key_code(&key_name(*code)), Some(*code), "code {code}");
        }
        for code in [-100, -99, -98, -97, -96, -95] {
            assert_eq!(key_code(&key_name(code)), Some(code));
        }
        assert_eq!(key_name(-97), "key.mouse.4");
        assert_eq!(key_name(17), "key.keyboard.w");
        assert_eq!(key_name(999), "key.keyboard.unknown");
        assert_eq!(key_code("key.keyboard.f20"), None);
        assert_eq!(key_code("key.w"), Some(17));
        assert_eq!(key_code("scancode.42"), None);
    }

    #[test]
    fn a_new_profiles_keys_convert_both_ways_and_unknown_ones_are_left_out() {
        let to = |text: &str, era| carried_keys(text, era).into_iter().map(|(k, v)| format!("{}={v}", &k[4..])).collect::<Vec<_>>().join(" ");
        let old = "fov:0.5\nkey_key.attack:-100\nkey_key.use:-99\nkey_key.pickItem:-98\nkey_side:-97\nkey_key.sprint:45\nkey_off:0\nkey_odd:999\nkey_odd2:-300\nkey_blank:\n";
        assert_eq!(
            to(old, Era::Modern),
            "key.attack=key.mouse.left key.use=key.mouse.right key.pickItem=key.mouse.middle side=key.mouse.4 key.sprint=key.keyboard.x off=key.keyboard.unknown"
        );
        let new = "version:4671\nkey_key.attack:key.mouse.left\nkey_side:key.mouse.5\nkey_key.sprint:key.keyboard.x\nkey_off:key.keyboard.unknown\nkey_f20:key.keyboard.f20\nkey_scan:scancode.42\n";
        assert_eq!(to(new, Era::Legacy), "key.attack=-100 side=-96 key.sprint=45 off=0");
        assert_eq!(to(new, Era::Modern).split(' ').count(), 6, "the same era keeps every key as it is");
        assert_eq!(to("key_a:key.w\n", Era::Modern), "a=key.keyboard.w");
    }

    #[test]
    fn legacy_to_modern() {
        let c = convert_options(LEGACY, Era::Modern);
        let t = &c.text;
        assert!(t.starts_with("version:1446\r\n"), "{t}");
        for want in [
            "key_key.attack:key.mouse.left", "key_key.use:key.mouse.right", "key_key.pickItem:key.mouse.middle",
            "key_key.forward:key.keyboard.w", "key_key.sprint:key.keyboard.left.control",
            "key_key.hotbar.1:key.keyboard.1", "key_key.smoothCamera:key.keyboard.unknown",
            "key_key.sourclient.freelook:key.mouse.5", "key_of.key.zoom:key.keyboard.c",
            // order kept, prefixed, and every one also marked "use anyway" so modern does not drop it
            "resourcePacks:[\"vanilla\",\"file/Bottom.zip\",\"file/Top Pack\"]",
            "incompatibleResourcePacks:[\"file/Bottom.zip\",\"file/Top Pack\"]",
            "lang:en_us",
            // left for Mojang's own later fixes (2556 fancy graphics, 3214 ambient occlusion) to upgrade
            "ao:2", "fancyGraphics:true", "fov:0.125",
        ] {
            assert!(t.split("\r\n").any(|l| l == want), "missing {want} in\n{t}");
        }
        assert!(t.ends_with("\r\n") && !t.contains("\r\r"));
        assert_eq!(c.packs, vec!["Bottom.zip", "Top Pack"]);
        assert_eq!(c.keys_translated, 11);
        assert!(c.keys_dropped.is_empty());
    }

    #[test]
    fn modern_to_legacy() {
        let c = convert_options(MODERN, Era::Legacy);
        let t = &c.text;
        assert!(!t.contains("version:"), "{t}");
        for want in [
            "key_key.attack:-100", "key_key.use:-99", "key_key.pickItem:-98", "key_key.forward:17", "key_key.drop:16",
            "key_key.sprint:29", "key_key.hotbar.1:2", "key_key.chat:20", "key_key.spectatorOutlines:0",
            "key_key.zoom:-96", "key_key.socialInteractions:25", "key_key.saveToolbarActivator:0",
            "resourcePacks:[\"Bottom.zip\",\"Top Pack\"]", "incompatibleResourcePacks:[\"Bottom.zip\"]",
            "lang:de_DE", "ao:2", "fancyGraphics:true", "fov:0.0",
        ] {
            assert!(t.lines().any(|l| l == want), "missing {want} in\n{t}");
        }
        assert_eq!(c.keys_dropped, vec!["key_key.saveToolbarActivator (key.keyboard.f20)".to_string()]);
        assert_eq!(c.packs, vec!["Bottom.zip", "Top Pack"]);
    }

    #[test]
    fn same_era_and_round_trip() {
        // legacy into legacy is byte for byte
        assert_eq!(convert_options(LEGACY, Era::Legacy).text, LEGACY);
        // the shared .minecraft shape: only the stray file/ prefix, `vanilla` and the lang case change
        let mixed = "lang:en_us\nresourcePacks:[\"vanilla\"]\nincompatibleResourcePacks:[\"file/Mandalas.zip\"]\nkey_key.forward:17\n";
        assert_eq!(
            convert_options(mixed, Era::Legacy).text,
            "lang:en_US\nresourcePacks:[]\nincompatibleResourcePacks:[\"Mandalas.zip\"]\nkey_key.forward:17\n"
        );
        // modern into modern keeps its own version, binds and built-ins dropped to `vanilla`
        let m = convert_options(MODERN, Era::Modern);
        assert!(m.text.starts_with("version:4671\n"));
        assert!(m.text.lines().any(|l| l == "key_key.forward:key.keyboard.w"));
        assert!(m.text.lines().any(|l| l == "resourcePacks:[\"vanilla\",\"file/Bottom.zip\",\"file/Top Pack\"]"), "{}", m.text);
        // there and back: every 1.8.9 bind and the pack order survive the trip
        let back = convert_options(&convert_options(LEGACY, Era::Modern).text, Era::Legacy).text;
        for l in LEGACY.split("\r\n").filter(|l| l.starts_with("key_")) {
            assert!(back.split("\r\n").any(|b| b == l), "lost {l} in\n{back}");
        }
        assert!(back.contains("resourcePacks:[\"Bottom.zip\",\"Top Pack\"]"));
        // a file with no pack line gets none invented; an empty file stays empty
        assert!(!convert_options("fov:0.0\n", Era::Modern).text.contains("resourcePacks"));
        assert_eq!(convert_options("", Era::Legacy).text, "");
    }

    #[test]
    fn applied_pack_names() {
        assert_eq!(applied_packs(LEGACY), vec!["Bottom.zip", "Top Pack"]);
        assert_eq!(applied_packs(MODERN), vec!["Bottom.zip", "Top Pack"]);
        assert!(applied_packs("resourcePacks:not json\n").is_empty());
        assert!(applied_packs("").is_empty());
    }
}
