//! The account's own backend calls: `GET /me` (developer flag and plan - what Gold and the dev surfaces
//! key off) and the reachability probe that decides whether the 24-hour offline plan may be trusted.
//!
//! The answers carry the lines for backend.log. The bearer token arrives in the ask and is never logged.

use serde_json::{json, Value};

/// `GET <base>/me` -> `{outcome: ok, developer, name, tier, lifetime}` / `refused` (an HTTP answer that
/// is not 200 - the backend IS reachable) / `failed` (no answer at all). Each with `log`.
pub fn me(get: &dyn Fn(&str, &str) -> Result<(u32, String), String>, base: &str, token: &str) -> Value {
    let (status, body) = match get(&format!("{base}/me"), &format!("Authorization: Bearer {token}")) {
        Ok(r) => r,
        Err(e) => return json!({ "outcome": "failed", "log": [format!("/me fetch failed: {e}")] }),
    };
    if status != 200 {
        return json!({ "outcome": "refused", "status": status, "log": [format!("/me -> {status} {body}")] });
    }
    let me: Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(e) => return json!({ "outcome": "failed", "log": [format!("/me fetch failed: {e}")] }),
    };
    let developer = me["developer"].as_bool().unwrap_or(false);
    let tier = me["plan"]["tier"].as_str().unwrap_or("").to_string();
    // `plan.lifetime` is the backend's flag; "lifetime" as a TIER is the legacy shape. Same thing to a buy button.
    let lifetime = me["plan"]["lifetime"].as_bool().unwrap_or(false) || tier.trim().eq_ignore_ascii_case("lifetime");
    let line = format!(
        "/me: developer={developer} tier={}{}",
        if tier.trim().is_empty() { "free" } else { tier.as_str() },
        if lifetime { " (lifetime)" } else { "" }
    );
    json!({
        "outcome": "ok",
        "developer": developer,
        "name": me["name"].as_str().unwrap_or(""),
        "tier": tier,
        "lifetime": lifetime,
        "log": [line],
    })
}

/// `backendUnreachable`: true only when the backend cannot be connected to at all. Any HTTP status, even an
/// error, is "reachable" - a refusal is an answer, not a reason to trust an old plan.
pub fn unreachable(head: &dyn Fn(&str) -> Result<u32, String>, base: &str) -> bool {
    head(&format!("{base}/")).is_err()
}

#[cfg(test)]
/// A generic request carried whole, used by the tests below to drive `http::Client::exchange_full`:
/// method, url, request headers and a base64 body out; status, response headers and a base64 body back.
/// `error` means no answer at all. Never logs a header (the bearer is one) or a body. `"redirects": "never"`
/// answers a 3xx as itself. `timeoutMs` is the request's own timeout (the launch-path name check is 6 s).
pub type SendFn<'a> = &'a dyn Fn(&str, &str, Option<&str>, Option<&[u8]>, crate::http::ReqOpts) -> Result<(u32, Vec<(String, String)>, Vec<u8>), String>;

#[cfg(test)]
pub fn call(send: SendFn, ask: &Value) -> Value {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let method = ask["method"].as_str().unwrap_or("GET");
    let url = ask["url"].as_str().unwrap_or("");
    let headers: Vec<String> = ask["headers"]
        .as_array()
        .map(|pairs| {
            pairs
                .iter()
                .filter_map(|p| Some(format!("{}: {}", p.get(0)?.as_str()?, p.get(1)?.as_str()?)))
                // CR/LF in a header would let a value smuggle a second header in.
                .filter(|line| !line.contains('\r') && !line.contains('\n'))
                .collect()
        })
        .unwrap_or_default();
    let header = headers.join("\r\n");
    let body = match ask["body"].as_str() {
        Some(text) => match b64.decode(text) {
            Ok(bytes) => Some(bytes),
            Err(e) => return json!({ "error": format!("bad request body: {e}") }),
        },
        None => None,
    };
    let opts = crate::http::ReqOpts {
        follow: ask["redirects"].as_str() != Some("never"),
        timeout_ms: ask["timeoutMs"].as_i64().and_then(|ms| i32::try_from(ms).ok()),
        range_from: None,
    };
    match send(method, url, if header.is_empty() { None } else { Some(&header) }, body.as_deref(), opts) {
        Ok((status, headers, bytes)) => json!({
            "status": status,
            "headers": headers.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
            "body": b64.encode(&bytes),
        }),
        Err(e) => json!({ "error": e }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::Client;
    use crate::msauth::tests::Mock;

    #[test]
    fn a_call_carries_method_headers_and_bytes_both_ways() {
        use base64::Engine;
        let b64 = base64::engine::general_purpose::STANDARD;
        let mock = Mock::start(vec![("/cosmetics/x", vec![(201, "\u{1}raw".into())])]);
        let client = Client::new().unwrap();
        let send = |m: &str, u: &str, h: Option<&str>, b: Option<&[u8]>, o: crate::http::ReqOpts| client.exchange_full(m, u, h, b, o);
        let ask = json!({"method": "PUT", "url": format!("{}/cosmetics/x", mock.base),
                         "headers": [["Authorization", "Bearer S"], ["Content-Type", "application/json"], ["X-Bad", "a\r\nX-Smuggled: 1"]],
                         "body": b64.encode(br#"{"a":1}"#)});
        let got = call(&send, &ask);
        assert_eq!(got["status"], 201);
        assert_eq!(b64.decode(got["body"].as_str().unwrap()).unwrap(), b"\x01raw");
        let headers = got["headers"].as_array().unwrap();
        assert!(headers.iter().any(|h| h[0] == "Content-Type" && h[1] == "application/json"), "{headers:?}");
        let seen = &mock.seen("/cosmetics/x")[0];
        assert_eq!((seen.method.as_str(), seen.body.as_str()), ("PUT", r#"{"a":1}"#));
        assert_eq!(seen.headers["authorization"], "Bearer S");
        assert!(!seen.headers.contains_key("x-smuggled") && !seen.headers.contains_key("x-bad"));
        let dead = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://127.0.0.1:{}/", l.local_addr().unwrap().port())
        };
        assert!(call(&send, &json!({"method": "GET", "url": dead}))["error"].is_string());
    }

    #[test]
    fn the_callers_timeout_is_the_requests_deadline() {
        // A server that accepts and never answers: the 6 s launch-path check must not wait out WinHTTP's 30 s.
        // WinHTTP rounds the deadline up to a ~4 s tick (measured: 200/1500/3000 ms -> 4.0 s, 6000 -> 8.0 s,
        // none -> held until the server hung up), so this asserts "well under 30 s", not the exact figure.
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/minecraft/profile", silent.local_addr().unwrap().port());
        std::thread::spawn(move || {
            if let Ok((stream, _)) = silent.accept() {
                std::thread::sleep(std::time::Duration::from_secs(20));
                drop(stream);
            }
        });
        let client = Client::new().unwrap();
        let send = |m: &str, u: &str, h: Option<&str>, b: Option<&[u8]>, o: crate::http::ReqOpts| client.exchange_full(m, u, h, b, o);
        let started = std::time::Instant::now();
        let got = call(&send, &json!({"method": "GET", "url": url, "timeoutMs": 400}));
        assert!(got["error"].as_str().is_some_and(|e| e.contains("timed out")), "{got}");
        assert!(started.elapsed() < std::time::Duration::from_secs(7), "took {:?}", started.elapsed());
    }

    #[test]
    fn redirects_never_answers_the_redirect_and_sends_nothing_on() {
        let mock = Mock::start(vec![("/skin", vec![(302, String::new())]), ("/landing", vec![(200, "landed".into())])]);
        let client = Client::new().unwrap();
        let send = |m: &str, u: &str, h: Option<&str>, b: Option<&[u8]>, o: crate::http::ReqOpts| client.exchange_full(m, u, h, b, o);
        let ask = |never: bool| {
            let mut a = json!({"method": "GET", "url": format!("{}/skin", mock.base), "headers": [["Authorization", "Bearer MC"]]});
            if never {
                a["redirects"] = json!("never");
            }
            a
        };
        let held = call(&send, &ask(true));
        assert_eq!(held["status"], 302);
        assert!(held["headers"].as_array().unwrap().iter().any(|h| h[0].as_str().unwrap().eq_ignore_ascii_case("location") && h[1] == "/landing"), "{held}");
        assert!(mock.seen("/landing").is_empty(), "never = nothing sent to the redirect target");
        // Without the flag WinHTTP follows redirects, which is what every other route wants.
        let followed = call(&send, &ask(false));
        assert_eq!(followed["status"], 200);
        assert_eq!(mock.seen("/landing").len(), 1);
    }

    #[test]
    fn me_reads_the_plan_and_sends_the_bearer() {
        let mock = Mock::start(vec![("/me", vec![(200, r#"{"name":"NovaRunner","developer":true,"plan":{"tier":"gold","lifetime":true}}"#.into())])]);
        let client = Client::new().unwrap();
        let get = |url: &str, header: &str| client.exchange("GET", url, Some(header), None);
        let got = me(&get, &mock.base, "SESSION");
        assert_eq!(got, json!({"outcome": "ok", "developer": true, "name": "NovaRunner", "tier": "gold", "lifetime": true,
                               "log": ["/me: developer=true tier=gold (lifetime)"]}));
        assert_eq!(mock.seen("/me")[0].headers["authorization"], "Bearer SESSION");
        assert!(!got.to_string().contains("SESSION"), "the token is not in the answer");
    }

    #[test]
    fn the_legacy_lifetime_tier_and_a_free_account_read_as_java() {
        let mock = Mock::start(vec![("/me", vec![(200, r#"{"plan":{"tier":"lifetime"}}"#.into()), (200, r#"{"name":"x"}"#.into())])]);
        let client = Client::new().unwrap();
        let get = |url: &str, header: &str| client.exchange("GET", url, Some(header), None);
        let legacy = me(&get, &mock.base, "t");
        assert_eq!((legacy["lifetime"].as_bool(), legacy["developer"].as_bool()), (Some(true), Some(false)));
        let free = me(&get, &mock.base, "t");
        assert_eq!(free["log"][0], "/me: developer=false tier=free");
    }

    #[test]
    fn a_refusal_is_reachable_and_no_connection_is_not() {
        let mock = Mock::start(vec![("/me", vec![(401, r#"{"error":"expired"}"#.into())])]);
        let client = Client::new().unwrap();
        let get = |url: &str, header: &str| client.exchange("GET", url, Some(header), None);
        assert_eq!(me(&get, &mock.base, "t"), json!({"outcome": "refused", "status": 401, "log": ["/me -> 401 {\"error\":\"expired\"}"]}));
        let head = |url: &str| client.exchange("HEAD", url, None, None).map(|(s, _)| s);
        assert!(!unreachable(&head, &mock.base), "a 404 on / is still an answer");
        let dead = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://127.0.0.1:{}", l.local_addr().unwrap().port())
        };
        assert!(unreachable(&head, &dead));
        let failed = me(&get, &dead, "t");
        assert_eq!(failed["outcome"], "failed");
    }
}
