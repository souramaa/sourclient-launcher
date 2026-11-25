//! The network half of an interactive sign-in. signflow.rs runs the whole sign-in around these calls - the
//! dialog phases, the in-game reply file, the allow-list memory and its backend report, the sign-in window,
//! the replace-by-uuid into the roster and the DPAPI save; this file only talks to Microsoft, one ask per step:
//!
//! | ask                    | answer                         |
//! |------------------------|--------------------------------|
//! | `signin.interactive`   | `account`                      |
//! | `signin.fallbackBegin` | `start` (the device code)      |
//! | `signin.fallbackPoll`  | `account`                      |
//! | `signin.legacyCode`    | `account`                      |
//!
//! Every answer carries `outcome`: `ok`, `failed` + `message`, `allowlist` + `message` (what the caller's
//! fallback branches on) or `cancelled`.
//!
//! Opening the page is the caller's: the authorize URL goes to the `open` callback, which picks the sign-in
//! window or the system browser. Nothing here logs a URL, a code or a token - only the ask's name and its
//! outcome.

use crate::msauth::{AuthError, Chain, DeviceCode, MsaConfig, LEGACY_CLIENT_ID};
use serde_json::{json, Value};

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn blank(v: &str) -> bool {
    v.chars().all(char::is_whitespace)
}

pub fn device_json(d: &DeviceCode) -> Value {
    json!({
        "deviceCode": d.device_code,
        "userCode": d.user_code,
        "verificationUri": d.verification_uri,
        "message": d.message,
        "intervalSeconds": d.interval_seconds,
        "expiresInSeconds": d.expires_in_seconds,
    })
}

pub fn device_from(v: &Value) -> DeviceCode {
    DeviceCode {
        device_code: text(&v["deviceCode"]),
        user_code: text(&v["userCode"]),
        verification_uri: text(&v["verificationUri"]),
        message: text(&v["message"]),
        interval_seconds: v["intervalSeconds"].as_i64().unwrap_or(5),
        expires_in_seconds: v["expiresInSeconds"].as_i64().unwrap_or(900),
    }
}

/// One sign-in ask, against whatever chain it is handed (the live one, or the tests' mock).
pub fn answer(
    chain: &Chain,
    ask: &Value,
    open: &dyn Fn(&str) -> Result<(), String>,
    cancelled: &dyn Fn() -> bool,
    new_id: &str,
    now_ms: i64,
) -> Value {
    let result: Result<Value, AuthError> = match text(&ask["cmd"]).as_str() {
        "signin.interactive" => {
            let cfg = MsaConfig {
                client_id: text(&ask["clientId"]),
                authority: text(&ask["authority"]),
                scopes: text(&ask["scopes"]),
                redirect_uri: text(&ask["redirectUri"]),
            };
            if blank(&cfg.client_id) {
                Err(AuthError::Other("No Microsoft client ID is configured yet.".into()))
            } else {
                chain
                    .interactive_authorize(&cfg, open, cancelled)
                    .and_then(|pair| chain.build_account(&cfg.client_id, &pair, false, new_id, now_ms))
                    .map(|account| json!({ "account": account }))
            }
        }
        "signin.fallbackBegin" => chain.begin_fallback().map(|d| json!({ "start": device_json(&d) })),
        "signin.fallbackPoll" => {
            let start = device_from(&ask["start"]);
            slog!("[SourAuth] allow-list fallback: waiting for the code to be approved");
            chain.poll_fallback(&start, cancelled).and_then(|pair| {
                slog!("[SourAuth] allow-list fallback: approved, building the account");
                chain.build_account(LEGACY_CLIENT_ID, &pair, true, new_id, now_ms)
            })
            .map(|account| json!({ "account": account }))
        }
        "signin.legacyCode" => {
            let code = text(&ask["code"]);
            if blank(&code) {
                Err(AuthError::Other("Microsoft did not return a sign-in code.".into()))
            } else {
                chain
                    .exchange_legacy_code(&code)
                    .and_then(|pair| chain.build_account(LEGACY_CLIENT_ID, &pair, true, new_id, now_ms))
                    .map(|account| json!({ "account": account }))
            }
        }
        other => Err(AuthError::Other(format!("The launcher shell has no sign-in step called {other}."))),
    };
    match result {
        Ok(mut fields) => {
            fields["outcome"] = json!("ok");
            fields
        }
        // The caller has already moved on; whatever the chain said on the way out is not news to anyone.
        Err(_) if cancelled() => json!({ "outcome": "cancelled" }),
        Err(AuthError::Allowlist(message)) => json!({ "outcome": "allowlist", "message": message }),
        Err(AuthError::Other(message)) => json!({ "outcome": "failed", "message": message }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::Client;
    use crate::msauth::tests::{browse_back, happy_chain, Mock};
    use std::cell::Cell;
    use std::sync::Mutex;

    fn chain_for(mock: &Mock) -> (Client, crate::msauth::Endpoints) {
        (Client::new().unwrap(), mock.ends())
    }

    const NO_OPEN: &dyn Fn(&str) -> Result<(), String> = &|_| panic!("nothing to open");

    #[test]
    fn the_fallback_round_trips_its_device_code_through_java() {
        let mut script = happy_chain();
        script.push(("/live/connect", vec![(200, r#"{"device_code":"DEV","user_code":"AB12","verification_uri":"https://www.microsoft.com/link","interval":1,"expires_in":60}"#.into())]));
        script.push(("/live/token", vec![(400, r#"{"error":"authorization_pending"}"#.into()), (200, r#"{"access_token":"LIVE","refresh_token":"LR","expires_in":3600}"#.into())]));
        let mock = Mock::start(script);
        let (client, ends) = chain_for(&mock);
        let chain = Chain { client: &client, ends: &ends, steps: None };

        let begun = answer(&chain, &json!({"cmd": "signin.fallbackBegin"}), NO_OPEN, &|| false, "x", 0);
        assert_eq!(begun["outcome"], "ok");
        assert_eq!(begun["start"]["userCode"], "AB12");
        assert_eq!(begun["start"]["verificationUri"], "https://login.live.com/oauth20_remoteconnect.srf?otc=AB12&prompt=select_account");
        // The caller holds the start between the two asks and hands it straight back.
        let polled = answer(&chain, &json!({"cmd": "signin.fallbackPoll", "start": begun["start"]}), NO_OPEN, &|| false, "new-id", 1_000);
        assert_eq!(polled["outcome"], "ok");
        let account = &polled["account"];
        assert_eq!((account["id"].as_str(), account["authFlow"].as_str(), account["refreshToken"].as_str()), (Some("new-id"), Some("legacy"), Some("LR")));
        assert_eq!(account["uuid"], "0123456789abcdef0123456789abcdef");
        let token_posts = mock.seen("/live/token");
        assert_eq!(token_posts.len(), 2);
        assert!(token_posts[0].body.contains("device_code=DEV"));
    }

    #[test]
    fn a_cancelled_poll_says_cancelled_and_stops_asking_microsoft() {
        let mut script = happy_chain();
        script.push(("/live/token", vec![(400, r#"{"error":"authorization_pending"}"#.into())]));
        let mock = Mock::start(script);
        let (client, ends) = chain_for(&mock);
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let start = json!({"deviceCode": "DEV", "userCode": "U", "verificationUri": "v", "message": "m", "intervalSeconds": 1, "expiresInSeconds": 60});
        let polls = Cell::new(0);
        let cancelled = || {
            polls.set(polls.get() + 1);
            polls.get() > 3
        };
        let got = answer(&chain, &json!({"cmd": "signin.fallbackPoll", "start": start}), NO_OPEN, &cancelled, "x", 0);
        assert_eq!(got, json!({"outcome": "cancelled"}));
        assert!(mock.seen("/live/token").len() <= 3, "no request after the cancel");
    }

    #[test]
    fn the_window_code_is_exchanged_for_a_legacy_account() {
        let mut script = happy_chain();
        script.push(("/live/token", vec![(200, r#"{"access_token":"LIVE","refresh_token":"LR","expires_in":3600}"#.into())]));
        let mock = Mock::start(script);
        let (client, ends) = chain_for(&mock);
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let got = answer(&chain, &json!({"cmd": "signin.legacyCode", "code": "M.C1"}), NO_OPEN, &|| false, "id", 0);
        assert_eq!((got["outcome"].as_str(), got["account"]["authFlow"].as_str()), (Some("ok"), Some("legacy")));
        let sent = &mock.seen("/live/token")[0].body;
        assert!(sent.contains("grant_type=authorization_code") && sent.contains("code=M.C1"));
        let blank_code = answer(&chain, &json!({"cmd": "signin.legacyCode", "code": " "}), NO_OPEN, &|| false, "id", 0);
        assert_eq!(blank_code, json!({"outcome": "failed", "message": "Microsoft did not return a sign-in code."}));
    }

    #[test]
    fn the_primary_opens_through_java_and_a_reasonless_403_is_the_allow_list() {
        let mut script = happy_chain();
        script[2] = ("/mclogin", vec![(403, r#"{"path":"/authentication/login_with_xbox"}"#.into())]);
        script.push(("/t/oauth2/v2.0/token", vec![(200, r#"{"access_token":"A","refresh_token":"R","expires_in":10}"#.into())]));
        let mock = Mock::start(script);
        let (client, ends) = chain_for(&mock);
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let ask = json!({"cmd": "signin.interactive", "clientId": "cid", "authority": format!("{}/t", mock.base), "scopes": "",
                         "redirectUri": format!("http://127.0.0.1:{port}/cb")});
        let browser = Mutex::new(None);
        let open = |url: &str| -> Result<(), String> {
            let url = url.to_string();
            *browser.lock().unwrap() = Some(std::thread::spawn(move || browse_back(&url, "code=C")));
            Ok(())
        };
        let got = answer(&chain, &ask, &open, &|| false, "id", 0);
        browser.lock().unwrap().take().expect("Java was asked to open the page").join().unwrap();
        assert_eq!(got["outcome"], "allowlist");
        assert!(text(&got["message"]).contains("client_id in use: cid"));

        let refused = answer(&chain, &json!({"cmd": "signin.interactive", "clientId": " "}), NO_OPEN, &|| false, "id", 0);
        assert_eq!(refused, json!({"outcome": "failed", "message": "No Microsoft client ID is configured yet."}));
        let unopened = |_: &str| -> Result<(), String> { Err("no browser here".into()) };
        let port2 = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut ask2 = ask.clone();
        ask2["redirectUri"] = json!(format!("http://127.0.0.1:{port2}/cb"));
        assert_eq!(answer(&chain, &ask2, &unopened, &|| false, "id", 0), json!({"outcome": "failed", "message": "no browser here"}));
    }

    #[test]
    fn the_device_code_survives_the_trip_through_json() {
        let d = DeviceCode { device_code: "D".into(), user_code: "U".into(), verification_uri: "V".into(), message: "M".into(), interval_seconds: 7, expires_in_seconds: 99 };
        let back = device_from(&device_json(&d));
        assert_eq!((back.device_code, back.user_code, back.verification_uri, back.message, back.interval_seconds, back.expires_in_seconds), ("D".into(), "U".into(), "V".into(), "M".into(), 7, 99));
    }
}
