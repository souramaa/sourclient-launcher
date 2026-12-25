//! The page's actions: the one list that routes each action name to the module that answers it.
//!
//! - state-only actions (no backend, no game): terms.status, firstRun.step, privacy.answered, shell.guideSeen
//! - the Screenshots tab (shots.rs): screenshots.*; Playtime (playtime.rs): playtime.*;
//!   Appearance (appearance.rs): appearance.*; import from another client (imports.rs)
//! - the account menu (accounts.rs + heads.rs): account.list, account.switch, account.remove
//! - the Profiles page (profiles.rs): profiles.data / icons / select / save / create / delete / setIcon /
//!   clearIcon / openFolder / openModsFolder

use crate::state::StateHub;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

/// The terms version plus "+mc-eula": accepting both is the first-run gate.
pub const FIRST_RUN_GATE_VERSION: &str = "2026-08-21.2+mc-eula";
/// `SourBackendService.TERMS_VERSION`: the document the backend's record is about.
pub const TERMS_VERSION: &str = "2026-08-21.2";

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    let hub = app.state::<StateHub>();
    let answer = match action {
        "terms.status" => {
            let accepted = hub.get(&["settings", "acceptedTermsVersion"]);
            let accepted = accepted.as_ref().and_then(Value::as_str).unwrap_or("");
            let step = hub.get(&["settings", "firstRunStep"]).and_then(|v| v.as_i64()).unwrap_or(0);
            Ok(json!({
                "ok": true,
                "ask": accepted != FIRST_RUN_GATE_VERSION,
                "version": FIRST_RUN_GATE_VERSION,
                "resumeStep": step,
            })
            .to_string())
        }
        "firstRun.step" => set(app, &["settings", "firstRunStep"], json!(int_value(request.get("step")))).await,
        "privacy.answered" => set(app, &["settings", "publicProfileConsentSeen"], json!(true)).await,
        "shell.guideSeen" => set(app, &["settings", "firstRunGuideSeen"], json!(true)).await,
        // account.list / switch / remove (accounts.rs); Add account end to end (signflow.rs).
        a @ ("account.add" | "account.cancelSignIn" | "account.pasteBegin" | "account.pasteUrl") if crate::signflow::enabled() => return crate::signflow::handle(app, a, request).await,
        a if a.starts_with("account.") => return crate::accounts::handle(app, a, request).await,
        // Opt-in with the same switch: Home's data and its profile picker (home.rs).
        // The whole first-run gate locally (Terms + the Minecraft EULA line); the backend records the Terms version.
        "terms.accept" if crate::accounts::enabled() => {
            let saved = set(app, &["settings", "acceptedTermsVersion"], json!(FIRST_RUN_GATE_VERSION)).await;
            let app = app.clone();
            tauri::async_runtime::spawn(async move { crate::privacy::record_terms(&app, TERMS_VERSION).await });
            saved
        }
        "privacy.status" | "privacy.get" | "privacy.save" => return crate::privacy::handle(app, action, request).await,
        "perf.get" | "perf.set" => return crate::perfshare::handle(app, action, request).await,
        "report.categories" | "report.submit" => return crate::report::handle(app, action, request).await,
        "creators.data" | "creators.redeem" | "creators.nudged" => return crate::creators::handle(app, action, request).await,
        "discord.link.status" | "discord.link.remove" | "discord.link.request" | "discord.link.confirm" | "discord.link.dismiss" => return crate::discordlink::handle(app, action, request).await,
        "notifs.get" | "notifs.act" | "notifs.prefs" | "notifs.badge" => return crate::notifs::handle(app, action, request).await,
        a if a.starts_with("skin.") => return crate::skin::handle(app, a, request).await,
        a if a.starts_with("cloak.") || a.starts_with("goldcloak.") || a.starts_with("storecloak.") || a.starts_with("storeacc.") || a == "cosmetics.preview" => return crate::cloak::handle(app, a, request).await,
        a if a.starts_with("friends.") => return crate::friends::handle(app, a, request).await,
        "standing.get" | "standing.ack" => return crate::standing::handle(app, action, request).await,
        "home.serverStatus" => return crate::serverping::handle(app, action, request).await,
        "home.data" | "home.serverIcons" | "home.worlds" | "home.setProfile" | "shell.boot" | "shell.setNavOpen" | "shell.open" => return crate::home::handle(app, action, request).await,
        a if a.starts_with("screenshots.") => return crate::shots::handle(app, a, request).await,
        a if a.starts_with("playtime.") => return crate::playtime::handle(app, a, request).await,
        a if a.starts_with("appearance.") => return crate::appearance::handle(app, a, request).await,
        "mods.installed" | "mods.install" | "mods.checkUpdates" | "mods.update" | "mods.updateAll" | "mods.rollback" | "mods.pin"
        | "mods.policy.get" | "mods.policy.set" | "mods.diagnose" | "mods.fixReport" | "mods.undoFixes" | "mods.pickUpDownload" => return crate::modlocal::handle(app, action, request).await,
        "modpack.pick" | "modpack.inspect" | "modpack.import" => return crate::modpack::handle(app, action, request).await,
        a if a.starts_with("mods.") => return crate::modrinth::handle(app, a, request).await,
        "profiles.addMods" | "profiles.toggleMod" | "profiles.removeMod" | "profiles.refreshMods" => return crate::profmods::handle(app, action, request).await,
        a if a.starts_with("packs.") => return crate::packs::handle(app, a, request).await,
        "profiles.duplicate" | "profiles.export" => return crate::profcopy::handle(app, action, request).await,
        "profiles.importSources" | "profiles.import" => return crate::imports::handle(app, action, request).await,
        // The Profiles page (profiles.rs).
        a if a.starts_with("profiles.") => return crate::profiles::handle(app, a, request).await,
        a if a.starts_with("settings.") => return crate::settings::handle(app, a, request).await,
        // The Play button (play.rs).
        "gamelog.read" | "gamelog.list" | "gamelog.save" | "gamelog.folder" | "gamelog.history" | "gamelog.file" => return crate::gamelog::handle(app, action, request).await,
        "launch.start" | "launch.cancel" | "launch.state" | "launch.joinRunning" => return crate::play::handle(app, action, request).await,
        "shell.updateState" | "shell.applyUpdate" => return crate::update::page(app, action, request).await,
        "linux.extras" | "linux.installExtras" => return crate::linuxtools::handle(app, action, request).await,
        // A page script error (the page's window.onerror / unhandledrejection, at most 20 a session). Without this a
        // dead click logs nothing anywhere.
        "page.error" => {
            let text: String = request["text"].as_str().unwrap_or("").chars().take(600).collect();
            slog!("[page] {}", text.replace(['\r', '\n'], " | "));
            Ok(json!({ "ok": true }).to_string())
        }
        // A start-up milestone from the page (its first frame, the account settling): a `[startup]` line (timing.rs).
        "page.mark" => {
            let name: String = request["name"].as_str().unwrap_or("").chars().take(80).collect();
            crate::timing::line(&format!("page: {}", name.replace(['\r', '\n'], " ")));
            Ok(json!({ "ok": true }).to_string())
        }
        _ => return None,
    };
    Some(answer)
}

/// Write now (state.json is the shell's alone).
pub(crate) async fn set(app: &AppHandle, path: &[&str], value: Value) -> Result<String, String> {
    app.state::<StateHub>().set(path, value).map_err(|e| format!("500: could not save: {e}"))?;
    Ok(json!({ "ok": true }).to_string())
}

/// Several changes, each written to the file in order.
pub(crate) async fn set_many(app: &AppHandle, changes: Vec<(Vec<String>, Value)>) -> Result<(), String> {
    let hub = app.state::<StateHub>();
    for (path, value) in changes {
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        hub.set(&path, value).map_err(|e| format!("500: could not save: {e}"))?;
    }
    Ok(())
}

/// `Jsons.intValue(x, 0)`: a number (truncated), or a string `Integer.parseInt` accepts, else 0.
pub fn int_value(raw: Option<&Value>) -> i64 {
    match raw {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.parse::<i32>().map(i64::from).unwrap_or(0),
        _ => 0,
    }
}
