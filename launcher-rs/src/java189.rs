//! Which Java a Forge 1.8.9 profile starts on.
//!
//! Java 21 is the DEFAULT for 1.8.9. A profile that holds the player's OWN mods starts on Java 8 instead,
//! because a mod nobody here has tested may not survive Java 21; the launcher says so when a mod is added
//! (`profmods.rs`) and the profile's "Run on Java 21" switch keeps it on 21 anyway.
//!
//! What `profile.javaMajor` means on 1.8.9:
//! - absent / 0 - the default: Java 21, or Java 8 while the profile has its own mods;
//! - 21 (or 17, the old opt-in) - Java 21 whatever is in the mods folder;
//! - 8 - Java 8 (the player switched it off, or Java 21 crashed before the menu).
//!
//! Everything downstream (`javasel`, the core-mods ask) still reads the old shape, "21 = Java 21, anything else
//! = Java 8", so a launch runs [`effective`] over the profile first.

use serde_json::Value;
use std::path::Path;

/// `javaMajor` as stored for an explicit Java 8 choice.
pub const JAVA8: i64 = 8;

/// A Forge 1.8.9 profile (the only version this applies to).
pub fn applies(profile: &Value) -> bool {
    let version = profile["gameVersion"].as_str().unwrap_or("");
    let loader = profile["modLoader"].as_str().unwrap_or("");
    (version.is_empty() || version == "1.8.9") && (loader.is_empty() || loader.eq_ignore_ascii_case("forge"))
}

/// The player's own mod jars in this instance: everything switched on in `mods/` (and `mods/1.8.9/`) except what
/// Sour Client put there itself - the core mod, the included mods and the OptiFine it downloads.
pub fn own_mods(instance: &Path) -> Vec<String> {
    let managed: Vec<String> = crate::coremods::managed_runtime_files(instance);
    let mut out = Vec::new();
    for dir in [instance.join("mods"), instance.join("mods").join("1.8.9")] {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            if e.path().is_file() && file.to_lowercase().ends_with(".jar") && !ours(&file) && !managed.contains(&file) {
                out.push(file);
            }
        }
    }
    out.sort_by_key(|f| f.to_lowercase());
    out
}

fn ours(file: &str) -> bool {
    let lower = file.to_lowercase();
    ["sourclient-core-", "extra189-", "perf12111-", "perf263-", "optifine"].iter().any(|p| lower.starts_with(p))
}

/// What the profile asked for, before own mods are counted: Some(true) = Java 21, Some(false) = Java 8, None = default.
pub fn chosen(profile: &Value) -> Option<bool> {
    match profile["javaMajor"].as_i64().unwrap_or(0) {
        17 | 21 | 25 => Some(true),
        JAVA8 => Some(false),
        _ => None,
    }
}

/// True when this 1.8.9 profile starts on Java 21.
pub fn runs_on_21(profile: &Value, instance: &Path) -> bool {
    chosen(profile).unwrap_or_else(|| own_mods(instance).is_empty())
}

/// Why this profile starts on the Java it does, for the launch log. None off 1.8.9.
pub fn why(profile: &Value, instance: &Path) -> Option<String> {
    if !applies(profile) {
        return None;
    }
    Some(match (chosen(profile), own_mods(instance)) {
        (Some(true), _) => "Java 21 (the profile's switch is on)".into(),
        (Some(false), _) => "Java 8 (Run on Java 21 is off for this profile: switched off, or Java 21 crashed before the menu)".into(),
        (None, mods) if mods.is_empty() => "Java 21 (the default)".into(),
        (None, mods) => format!("Java 8 (the profile has its own mods: {})", mods.join(", ")),
    })
}

/// The `javaMajor` the launch path reads: 21 for Java 21, 0 for Java 8. Other versions come back unchanged.
pub fn effective(profile: &Value, instance: &Path) -> i64 {
    if !applies(profile) {
        return profile["javaMajor"].as_i64().unwrap_or(0);
    }
    if runs_on_21(profile, instance) { 21 } else { 0 }
}

/// A copy of `profile` with `javaMajor` replaced by [`effective`].
pub fn with_effective(profile: &Value, instance: &Path) -> Value {
    let mut p = profile.clone();
    if applies(profile) {
        if let Some(o) = p.as_object_mut() {
            o.insert("javaMajor".into(), Value::from(effective(profile, instance)));
        }
    }
    p
}

/// The `profiles.java8` push when adding mods has just moved a default 1.8.9 profile from Java 21 to Java 8
/// (`had_own` = the profile held own mods before the add). The page asks whether to keep Java 21.
pub fn moved_notice(profile: &Value, instance: &Path, had_own: bool) -> Option<Value> {
    if !applies(profile) || chosen(profile).is_some() || had_own {
        return None;
    }
    let mods = own_mods(instance);
    if mods.is_empty() {
        return None;
    }
    Some(serde_json::json!({
        "type": "profiles.java8",
        "profileId": profile["id"].as_str().unwrap_or(""),
        "name": profile["name"].as_str().unwrap_or(""),
        "mods": mods,
    }))
}

/// What `profiles.save` stores for the switch: None (= the default) when the switch matches what the
/// profile would do anyway, so adding a mod later still moves a default profile to Java 8.
pub fn stored_for_switch(on: bool, instance: &Path) -> Option<i64> {
    let default_21 = own_mods(instance).is_empty();
    if on == default_21 {
        None
    } else if on {
        Some(21)
    } else {
        Some(JAVA8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn instance(name: &str, mods: &[&str]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sour-java189-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("mods").join("1.8.9")).unwrap();
        for m in mods {
            std::fs::write(dir.join("mods").join(m), b"x").unwrap();
        }
        dir
    }

    #[test]
    fn default_is_java21_until_own_mods_arrive() {
        let p = json!({ "gameVersion": "1.8.9", "modLoader": "Forge" });
        let clean = instance("clean", &["OptiFine_1.8.9_HD_U_M5 (1).jar", "sourclient-core-game-side-SourClient-1.8.9.jar"]);
        assert!(own_mods(&clean).is_empty());
        assert_eq!(effective(&p, &clean), 21);
        let modded = instance("modded", &["OptiFine_1.8.9_HD_U_M5.jar", "Skyblock-Addons-1.7.jar"]);
        assert_eq!(own_mods(&modded), vec!["Skyblock-Addons-1.7.jar"]);
        assert_eq!(effective(&p, &modded), 0);
        // the switch on keeps 21 with own mods; off keeps 8 without them
        assert_eq!(effective(&json!({ "gameVersion": "1.8.9", "modLoader": "Forge", "javaMajor": 21 }), &modded), 21);
        assert_eq!(effective(&json!({ "gameVersion": "1.8.9", "modLoader": "Forge", "javaMajor": 8 }), &clean), 0);
        // a disabled mod is not in mods/ at all, so it does not count
        assert_eq!(stored_for_switch(true, &clean), None);
        assert_eq!(stored_for_switch(false, &clean), Some(JAVA8));
        assert_eq!(stored_for_switch(true, &modded), Some(21));
        assert_eq!(stored_for_switch(false, &modded), None);
        let _ = std::fs::remove_dir_all(clean);
        let _ = std::fs::remove_dir_all(modded);
    }

    #[test]
    fn adding_the_first_own_mod_says_so_once() {
        let p = json!({ "id": "a", "name": "Bedwars", "gameVersion": "1.8.9", "modLoader": "Forge" });
        let dir = instance("notice", &["OptiFine_1.8.9_HD_U_L5.jar"]);
        assert_eq!(moved_notice(&p, &dir, false), None);
        std::fs::write(dir.join("mods").join("Patcher.jar"), b"x").unwrap();
        let n = moved_notice(&p, &dir, false).unwrap();
        assert_eq!((n["type"].as_str(), n["profileId"].as_str()), (Some("profiles.java8"), Some("a")));
        // already had own mods, or the player chose a Java: nothing to say
        assert_eq!(moved_notice(&p, &dir, true), None);
        assert_eq!(moved_notice(&json!({ "gameVersion": "1.8.9", "javaMajor": 21 }), &dir, false), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn other_versions_are_untouched() {
        let dir = instance("modern", &["sodium.jar"]);
        assert_eq!(effective(&json!({ "gameVersion": "1.21.11", "modLoader": "Fabric", "javaMajor": 25 }), &dir), 25);
        assert_eq!(effective(&json!({ "gameVersion": "1.21.11", "modLoader": "Fabric" }), &dir), 0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
