//! Apple-chip Macs: 1.8.9 runs NATIVE (arm64) instead of Intel Java 8 under Rosetta, which was slow to load
//! and laggy in game.
//!
//! Mojang only ships LWJGL 2's Mac natives for Intel, so an arm64 JVM cannot load them. The same swap Prism Launcher
//! makes (its `org.lwjgl` 2.9.4-nightly-20150209 meta, `osx-arm64`): LWJGL 2.9.4-nightly-20150209 Java jars from
//! Mojang, arm64 `liblwjgl.dylib` + `openal.dylib` from MinecraftMachina's build, arm64 `libjinput-osx.jnilib` from
//! r58Playz/jinput-m1 - those two MIRRORED on our own downloads.sourclient.com/mac/arm64/, so a vanished
//! GitHub page cannot break a launch. Every file is pinned by the SHA-1 Prism pins, so a changed upstream file fails the download
//! instead of running. JNA 3.4.0 (Mojang's) has no arm64 native, so it becomes JNA 5.14.0 from Maven Central - the
//! game itself does not use it; our Ctrl+click fix does (`SourMacMouse`).
//!
//! The arm64 jars get their own `-arm64` file names, so they never overwrite the Intel ones a Rosetta launch uses.

use serde_json::{json, Value};

const LWJGL_V: &str = "2.9.4-nightly-20150209";

fn lwjgl_jar(artifact: &str, sha1: &str, size: u64) -> Value {
    let path = format!("org/lwjgl/lwjgl/{artifact}/{LWJGL_V}/{artifact}-{LWJGL_V}.jar");
    json!({
        "name": format!("org.lwjgl.lwjgl:{artifact}:{LWJGL_V}"),
        "downloads": {"artifact": {"path": path, "url": format!("https://libraries.minecraft.net/{path}"), "sha1": sha1, "size": size}}
    })
}

fn native(name: &str, path: &str, url: &str, sha1: &str) -> Value {
    json!({
        "name": name,
        "natives": {"osx": "natives-osx-arm64"},
        "extract": {"exclude": ["META-INF/"]},
        "downloads": {"classifiers": {"natives-osx-arm64": {"path": path, "url": url, "sha1": sha1}}}
    })
}

/// The libraries that replace 1.8.9's LWJGL 2 / JInput natives / JNA on an Apple chip.
fn lwjgl_set() -> Vec<Value> {
    vec![
        lwjgl_jar("lwjgl", "697517568c68e78ae0b4544145af031c81082dfe", 1047168),
        lwjgl_jar("lwjgl_util", "d51a7c040a721d13efdfbd34f8b257b2df882ad0", 173887),
        native(
            &format!("org.lwjgl.lwjgl:lwjgl-platform:{LWJGL_V}"),
            &format!("org/lwjgl/lwjgl/lwjgl-platform/{LWJGL_V}/lwjgl-platform-{LWJGL_V}-natives-osx-arm64.jar"),
            "https://downloads.sourclient.com/mac/arm64/lwjgl-platform-2.9.4-nightly-20150209-natives-osx-arm64.jar",
            "eff546c0b319d6ffc7a835652124c18089c67f36",
        ),
    ]
}

fn jinput_natives() -> Value {
    native(
        "net.java.jinput:jinput-platform:2.0.5",
        "net/java/jinput/jinput-platform/2.0.5/jinput-platform-2.0.5-natives-osx-arm64.jar",
        "https://downloads.sourclient.com/mac/arm64/jinput-platform-2.0.5-natives-osx-arm64.jar",
        "5189eb40db3087fb11ca063b68fa4f4c20b199dd",
    )
}

fn jna() -> Value {
    let path = "net/java/dev/jna/jna/5.14.0/jna-5.14.0.jar";
    json!({
        "name": "net.java.dev.jna:jna:5.14.0",
        "downloads": {"artifact": {"path": path, "url": format!("https://repo1.maven.org/maven2/{path}"),
            "sha1": "67bf3eaea4f0718cb376a181a629e5f88fa1c9dd", "size": 1878533u64}}
    })
}

fn name_of(lib: &Value) -> &str {
    lib["name"].as_str().unwrap_or("")
}

/// True when this library list is an LWJGL 2 game (1.8.9 and older).
fn uses_lwjgl2(libs: &[Value]) -> bool {
    libs.iter().any(|l| {
        let n = name_of(l);
        n.starts_with("org.lwjgl.lwjgl:lwjgl:2.") || n.starts_with("org.lwjgl.lwjgl:lwjgl-platform:2.")
    })
}

/// Swap an LWJGL 2 game's Intel-only natives for arm64 ones (see the module note). Anything that is not LWJGL 2
/// comes back untouched. Order is kept: the new LWJGL set goes where the first LWJGL 2 entry was.
pub fn for_apple_chip(libs: Vec<Value>) -> Vec<Value> {
    if !uses_lwjgl2(&libs) {
        return libs;
    }
    let mut out = Vec::with_capacity(libs.len());
    let mut lwjgl_done = false;
    let mut jinput_done = false;
    let mut jna_done = false;
    for lib in libs {
        let n = name_of(&lib).to_string();
        if n.starts_with("org.lwjgl.lwjgl:") {
            if !lwjgl_done {
                out.extend(lwjgl_set());
                lwjgl_done = true;
            }
        } else if n.starts_with("net.java.jinput:jinput-platform:") {
            if !jinput_done {
                out.push(jinput_natives());
                jinput_done = true;
            }
        } else if n.starts_with("net.java.dev.jna:jna:") {
            if !jna_done {
                out.push(jna());
                jna_done = true;
            }
        } else {
            out.push(lib);
        }
    }
    out
}

/// Whether this launcher build is the Apple-chip one (the universal .app runs its arm64 slice there).
pub const APPLE_CHIP: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_lwjgl2_jinput_and_jna_and_leaves_the_rest() {
        let libs = vec![
            json!({"name": "com.mojang:netty:1.6"}),
            json!({"name": "net.java.jinput:jinput-platform:2.0.5", "natives": {"osx": "natives-osx"}}),
            json!({"name": "net.java.dev.jna:jna:3.4.0"}),
            json!({"name": "org.lwjgl.lwjgl:lwjgl:2.9.4-nightly-20150209", "rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}]}),
            json!({"name": "org.lwjgl.lwjgl:lwjgl_util:2.9.4-nightly-20150209"}),
            json!({"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.4-nightly-20150209", "natives": {"osx": "natives-osx"}}),
            json!({"name": "org.lwjgl.lwjgl:lwjgl:2.9.2-nightly-20140822", "rules": [{"action": "allow", "os": {"name": "osx"}}]}),
            json!({"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9.2-nightly-20140822", "natives": {"osx": "natives-osx"}}),
            json!({"name": "net.java.dev.jna:platform:3.4.0"}),
        ];
        let out = for_apple_chip(libs);
        let names: Vec<&str> = out.iter().map(name_of).collect();
        assert_eq!(
            names,
            vec![
                "com.mojang:netty:1.6",
                "net.java.jinput:jinput-platform:2.0.5",
                "net.java.dev.jna:jna:5.14.0",
                "org.lwjgl.lwjgl:lwjgl:2.9.4-nightly-20150209",
                "org.lwjgl.lwjgl:lwjgl_util:2.9.4-nightly-20150209",
                "org.lwjgl.lwjgl:lwjgl-platform:2.9.4-nightly-20150209",
                "net.java.dev.jna:platform:3.4.0",
            ]
        );
        // no rules on the new set: allowed on a Mac; natives point at the arm64 classifier with its own file name
        assert!(out[3]["rules"].is_null());
        assert_eq!(out[5]["natives"]["osx"], "natives-osx-arm64");
        assert!(out[5]["downloads"]["classifiers"]["natives-osx-arm64"]["path"].as_str().unwrap().ends_with("-natives-osx-arm64.jar"));
        assert!(out[1]["downloads"]["classifiers"]["natives-osx-arm64"]["sha1"].as_str().unwrap().len() == 40);
    }

    #[test]
    fn a_modern_game_is_untouched() {
        let libs = vec![json!({"name": "org.lwjgl:lwjgl:3.3.3"}), json!({"name": "net.java.dev.jna:jna:5.14.0"})];
        assert_eq!(for_apple_chip(libs.clone()), libs);
    }
}
