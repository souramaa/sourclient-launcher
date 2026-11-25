//! ThreatenGL's safety net.
//!
//! The bundled perf mod ThreatenGL (`perf12111-threatengl`) has no settings: on every OS but macOS it asks GLFW
//! for an OpenGL **4.6** core context, unconditionally. A driver with less - WSL's Mesa d3d12, older Intel, many
//! VMs, on Linux AND Windows - cannot make that context, so the game quits at window creation
//! (`GLFW error 65543`, "GLX: Failed to create context: GLXBadFBConfig" / "WGL: ... does not support OpenGL
//! version") before the player sees anything. Vanilla would have asked for 3.2 and run.
//!
//! So when a game exits with an error after ThreatenGL forced 4.6 AND the context failed, the instance gets a
//! marker file and every later launch of it leaves ThreatenGL out (coremods.rs `reaches`). The page says so
//! once. Deleting the marker brings it back - for after a driver update.

use std::path::{Path, PathBuf};

pub const THREATENGL_ID: &str = "perf12111-threatengl";
const MARKER: &str = "threatengl-off.txt";

/// `<instance>/sourclient/core-mods/threatengl-off.txt`.
pub fn marker(instance: &Path) -> PathBuf {
    instance.join("sourclient").join("core-mods").join(MARKER)
}

pub fn is_off(instance: &Path) -> bool {
    marker(instance).is_file()
}

/// The log of a start-up that died because ThreatenGL's 4.6 context could not be made. Both halves are needed:
/// a context failure without ThreatenGL's line is some other problem this cannot fix.
pub fn threatengl_killed_it(log: &str) -> bool {
    let forced = log.contains("Threatened Minecraft to use GLFW_CONTEXT_VERSION_MAJOR 4");
    let context_failed = log.contains("65543") // GLFW_VERSION_UNAVAILABLE
        || log.contains("Failed to create context")
        || log.contains("Failed to create OpenGL context")
        || log.contains("does not support OpenGL version")
        || log.contains("GLXBadFBConfig");
    forced && context_failed
}

/// The newest `logs/launcher-*.log` (the game's own output as the launcher captured it), read from its tail.
fn newest_game_log(instance: &Path) -> Option<String> {
    let dir = instance.join("logs");
    let newest = std::fs::read_dir(&dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with("launcher-") && n.ends_with(".log")
        })
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())?;
    let bytes = std::fs::read(newest.path()).ok()?;
    // Start-up is near the top, the failure near the end; a crashed start-up log is small anyway.
    let keep = 4 * 1024 * 1024;
    let from = bytes.len().saturating_sub(keep);
    Some(String::from_utf8_lossy(&bytes[from..]).into_owned())
}

/// After a game exits: if it was this failure, write the marker and return true (the caller tells the player).
/// Never fires for a player's own stop, and only once per instance.
///
/// The exit code is NOT a condition. Measured in WSL: Minecraft shows the context error in a message box
/// ("GLFW error 65543 ... Please make sure you have up-to-date drivers") and, once the player presses OK, exits
/// with **0**. The log is the evidence instead: a game whose GL context failed never drew a frame, so this cannot
/// mistake a real play session for the failure.
pub fn after_exit(instance: &Path, exit_code: i32, stopped_by_player: bool) -> bool {
    if stopped_by_player || is_off(instance) {
        return false;
    }
    let Some(log) = newest_game_log(instance) else { return false };
    if !threatengl_killed_it(&log) {
        return false;
    }
    let path = marker(instance);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let note = format!(
        "ThreatenGL is left out of this profile: on {} the graphics driver could not create the OpenGL 4.6 context it \
         forces, and the game quit at start-up (exit {exit_code}).\nDelete this file to try ThreatenGL again, e.g. after \
         a driver update.\n",
        std::env::consts::OS
    );
    std::fs::write(&path, note).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WSL_1211: &str = "[12:11:10] [Render thread/INFO]: Threatened Minecraft to use GLFW_CONTEXT_VERSION_MAJOR 4\n\
        [12:11:10] [Render thread/INFO]: Threatened Minecraft to use GLFW_CONTEXT_VERSION_MINOR 6\n\
        [12:11:10] [Render thread/ERROR]: GLFW error 65543: GLX: Failed to create context: GLXBadFBConfig\n";

    #[test]
    fn the_wsl_failure_is_recognised() {
        assert!(threatengl_killed_it(WSL_1211));
    }

    #[test]
    fn windows_wording_is_recognised() {
        let log = "Threatened Minecraft to use GLFW_CONTEXT_VERSION_MAJOR 4\nGLFW error 65543: WGL: Driver does not support OpenGL version 4.6\n";
        assert!(threatengl_killed_it(log));
    }

    #[test]
    fn a_context_failure_without_threatengl_is_not_ours() {
        assert!(!threatengl_killed_it("GLFW error 65543: GLX: Failed to create context: GLXBadFBConfig\n"));
    }

    #[test]
    fn threatengl_on_a_good_driver_is_not_a_failure() {
        assert!(!threatengl_killed_it("Threatened Minecraft to use GLFW_CONTEXT_VERSION_MAJOR 4\nOpenGL Version: 4.6 (Core Profile)\n"));
    }

    #[test]
    fn after_exit_writes_the_marker_once_and_only_for_this_crash() {
        let dir = std::env::temp_dir().join(format!("sc-glfallback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("logs")).unwrap();
        std::fs::write(dir.join("logs").join("launcher-20261116-121054.log"), WSL_1211).unwrap();
        assert!(!after_exit(&dir, 1, true), "a player's own stop never switches it off");
        assert!(!is_off(&dir));
        // Minecraft exits 0 after the player presses OK on its driver message box.
        assert!(after_exit(&dir, 0, false));
        assert!(is_off(&dir));
        assert!(!after_exit(&dir, 1, false), "only once");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
