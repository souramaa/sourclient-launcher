//! The Microsoft -> Xbox -> XSTS -> Minecraft sign-in chain.
//!
//! Two flows, deliberately both:
//! - **msa**: our own registration, v2.0 endpoints, `xboxlive.signin`, RpsTicket `d=`.
//! - **legacy**: the official launcher's client `00000000402b5328`, login.live.com, `MBI_SSL`, RpsTicket `t=`.
//!   Engages only on [`AuthError::Allowlist`] - never on a suspension or any reason the service names.
//!
//! Tokens never go into an error string: every quoted body goes through [`redact_secrets`] first.

// Not every step here has a caller (the other flow's helpers, test hooks).
#![allow(dead_code)]

use crate::http::Client;
use serde_json::{json, Map, Value};
use std::time::{Duration, Instant};

pub const DEFAULT_AUTHORITY: &str = "https://login.microsoftonline.com/consumers/";
pub const DEFAULT_SCOPES: &str = "xboxlive.signin xboxlive.offline_access";
pub const LEGACY_CLIENT_ID: &str = "00000000402b5328";
pub const LEGACY_SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";
pub const LEGACY_DESKTOP_REDIRECT: &str = "https://login.live.com/oauth20_desktop.srf";
pub const FLOW_LEGACY: &str = "legacy";
pub const FLOW_MSA: &str = "msa";
const FALLBACK_LOOPBACK_PORT: u16 = 53682;
const MAX_TRANSIENT_RETRIES: u32 = 3;

/// Where each step goes. [`Endpoints::live`] is production; tests point every field at a local server.
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub xbl_user_auth: String,
    pub xsts: String,
    pub mc_login: String,
    pub mc_entitlements: String,
    pub mc_profile: String,
    pub legacy_device_code: String,
    pub legacy_token: String,
    pub legacy_authorize: String,
    /// Waits are multiplied by this (1.0 live; 0 in tests so a poll interval or a retry costs nothing).
    pub time_scale: f64,
}

impl Endpoints {
    pub fn live() -> Endpoints {
        Endpoints {
            xbl_user_auth: "https://user.auth.xboxlive.com/user/authenticate".into(),
            xsts: "https://xsts.auth.xboxlive.com/xsts/authorize".into(),
            mc_login: "https://api.minecraftservices.com/authentication/login_with_xbox".into(),
            mc_entitlements: "https://api.minecraftservices.com/entitlements/mcstore".into(),
            mc_profile: "https://api.minecraftservices.com/minecraft/profile".into(),
            legacy_device_code: "https://login.live.com/oauth20_connect.srf".into(),
            legacy_token: "https://login.live.com/oauth20_token.srf".into(),
            legacy_authorize: "https://login.live.com/oauth20_authorize.srf".into(),
            time_scale: 1.0,
        }
    }

    fn sleep(&self, ms: u64) {
        let scaled = (ms as f64 * self.time_scale) as u64;
        if scaled > 0 {
            std::thread::sleep(Duration::from_millis(scaled));
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AuthError {
    /// The allow-list 403 at login_with_xbox (a 403 carrying no `details.reason`). The ONLY error the
    /// fallback may engage on. Match the variant, never the text.
    Allowlist(String),
    Other(String),
}

impl AuthError {
    pub fn message(&self) -> &str {
        match self {
            AuthError::Allowlist(m) | AuthError::Other(m) => m,
        }
    }
}

impl From<String> for AuthError {
    fn from(m: String) -> Self {
        AuthError::Other(m)
    }
}

type Result<T> = std::result::Result<T, AuthError>;

/// A started device-code sign-in.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
    pub interval_seconds: i64,
    pub expires_in_seconds: i64,
}

/// An access token and its refresh token.
#[derive(Debug, Clone, PartialEq)]
pub struct TokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_seconds: i64,
}

/// Settings the msa flow reads (client id, authority, scopes, redirect URI).
#[derive(Debug, Clone, Default)]
pub struct MsaConfig {
    pub client_id: String,
    pub authority: String,
    pub scopes: String,
    pub redirect_uri: String,
}

impl MsaConfig {
    pub fn authority(&self) -> String {
        normalize_authority(&self.authority)
    }
    pub fn scopes(&self) -> String {
        normalized_scopes(&self.scopes)
    }
    fn token_endpoint(&self) -> String {
        format!("{}oauth2/v2.0/token", self.authority())
    }
    fn device_code_endpoint(&self) -> String {
        format!("{}oauth2/v2.0/devicecode", self.authority())
    }
    fn authorize_endpoint(&self) -> String {
        format!("{}oauth2/v2.0/authorize", self.authority())
    }
}

/// An optional per-step observer: name, HTTP status, pass, a non-secret note.
pub type Steps<'a> = Option<&'a dyn Fn(&str, u32, bool, &str)>;

pub struct Chain<'a> {
    pub client: &'a Client,
    pub ends: &'a Endpoints,
    pub steps: Steps<'a>,
}

const FORM: &str = "Content-Type: application/x-www-form-urlencoded";
const JSON_XBL: &str = "Content-Type: application/json\r\nAccept: application/json\r\nx-xbl-contract-version: 1";
const JSON: &str = "Content-Type: application/json\r\nAccept: application/json";

impl Chain<'_> {
    fn step(&self, name: &str, status: u32, pass: bool, note: &str) {
        if let Some(f) = self.steps {
            f(name, status, pass, note);
        }
    }

    fn post_form(&self, url: &str, fields: &[(&str, &str)]) -> Result<(u32, String)> {
        let body = form(fields);
        Ok(self.client.exchange("POST", url, Some(FORM), Some(body.as_bytes()))?)
    }

    /// Retries transient faults only (network, 429, 5xx), three tries, waiting 1 s then 2 s.
    fn send_with_retry(&self, method: &str, url: &str, header: &str, body: Option<&[u8]>, step: &str) -> Result<(u32, String)> {
        let mut last_io = String::new();
        for attempt in 1..=MAX_TRANSIENT_RETRIES {
            match self.client.exchange(method, url, Some(header), body) {
                Ok((s, b)) => {
                    if (s == 429 || s >= 500) && attempt < MAX_TRANSIENT_RETRIES {
                        self.ends.sleep(1000 * attempt as u64);
                        continue;
                    }
                    return Ok((s, b));
                }
                Err(e) => {
                    last_io = e;
                    if attempt >= MAX_TRANSIENT_RETRIES {
                        break;
                    }
                    self.ends.sleep(1000 * attempt as u64);
                }
            }
        }
        Err(AuthError::Other(format!(
            "{step} failed: no usable response after {MAX_TRANSIENT_RETRIES} attempts{}",
            if last_io.is_empty() { String::new() } else { format!(" (IOException: {last_io})") }
        )))
    }

    // ---- msa: our own registration --------------------------------------------------------------

    /// Starts a device-code sign-in.
    pub fn begin_device(&self, cfg: &MsaConfig) -> Result<DeviceCode> {
        let (status, body) = self.post_form(&cfg.device_code_endpoint(), &[("client_id", &cfg.client_id), ("scope", DEFAULT_SCOPES)])?;
        ensure_success(status, &body, "device code request")?;
        let m = parse(&body);
        Ok(DeviceCode {
            device_code: s(&m, "device_code"),
            user_code: s(&m, "user_code"),
            verification_uri: s(&m, "verification_uri"),
            message: s(&m, "message"),
            interval_seconds: int(&m, "interval", 5),
            expires_in_seconds: int(&m, "expires_in", 900),
        })
    }

    /// Polls for the Microsoft tokens. `cancelled` is checked each round (the sign-in's Cancel).
    pub fn poll_device(&self, cfg: &MsaConfig, start: &DeviceCode, cancelled: &dyn Fn() -> bool) -> Result<TokenPair> {
        let deadline = Instant::now() + Duration::from_secs(start.expires_in_seconds.max(0) as u64);
        while Instant::now() < deadline {
            self.ends.sleep(start.interval_seconds.max(1) as u64 * 1000);
            if cancelled() {
                return Err(AuthError::Other("Sign-in cancelled.".into()));
            }
            let (status, body) = self.post_form(
                &cfg.token_endpoint(),
                &[("grant_type", "urn:ietf:params:oauth:grant-type:device_code"), ("client_id", &cfg.client_id), ("device_code", &start.device_code)],
            )?;
            let m = parse(&body);
            if (200..300).contains(&status) {
                return Ok(pair(&m, ""));
            }
            match poll_error(&self.ends, &s(&m, "error"))? {
                true => continue,
                false => return Err(AuthError::Other(format!("Microsoft sign-in failed: {}", s(&m, "error")))),
            }
        }
        Err(AuthError::Other("Microsoft sign-in timed out.".into()))
    }

    /// Exchanges an auth code for tokens (the interactive PKCE flow's last step).
    pub fn exchange_code(&self, cfg: &MsaConfig, redirect_uri: &str, verifier: &str, code: &str) -> Result<TokenPair> {
        let scopes = cfg.scopes();
        let (status, body) = self.post_form(
            &cfg.token_endpoint(),
            &[("client_id", &cfg.client_id), ("grant_type", "authorization_code"), ("code", code), ("redirect_uri", redirect_uri), ("code_verifier", verifier), ("scope", &scopes)],
        )?;
        ensure_success(status, &body, "interactive token exchange")?;
        Ok(pair(&parse(&body), ""))
    }

    /// Refreshes the Microsoft tokens.
    pub fn refresh_msa(&self, cfg: &MsaConfig, refresh_token: &str) -> Result<TokenPair> {
        if java_blank(&cfg.client_id) {
            return Err(AuthError::Other("No Microsoft client ID is configured.".into()));
        }
        let scopes = cfg.scopes();
        let (status, body) = self.post_form(
            &cfg.token_endpoint(),
            &[("client_id", &cfg.client_id), ("grant_type", "refresh_token"), ("refresh_token", refresh_token), ("scope", &scopes)],
        )?;
        ensure_success(status, &body, "token refresh")?;
        Ok(pair(&parse(&body), ""))
    }

    // ---- legacy: the allow-list fallback ---------------------------------------------------------

    /// Starts a device-code sign-in on the legacy client.
    pub fn begin_fallback(&self) -> Result<DeviceCode> {
        let (status, body) = self.post_form(&self.ends.legacy_device_code, &[("client_id", LEGACY_CLIENT_ID), ("scope", LEGACY_SCOPE), ("response_type", "device_code")])?;
        slog!("[SourAuth] allow-list fallback: requesting a device code");
        ensure_success(status, &body, "fallback device code request")?;
        let m = parse(&body);
        let user_code = s(&m, "user_code");
        if java_blank(&user_code) {
            return Err(AuthError::Other(format!("Fallback sign-in did not return a user code. Response shape unexpected: {}", redact_secrets(&body))));
        }
        let uri = account_picker_uri(&s(&m, "verification_uri"), &user_code);
        Ok(DeviceCode {
            device_code: s(&m, "device_code"),
            message: format!("Go to {uri} and enter the code {user_code} to sign in."),
            user_code,
            verification_uri: uri,
            interval_seconds: int(&m, "interval", 5),
            expires_in_seconds: int(&m, "expires_in", 900),
        })
    }

    /// Polls for the legacy client's tokens.
    pub fn poll_fallback(&self, start: &DeviceCode, cancelled: &dyn Fn() -> bool) -> Result<TokenPair> {
        let deadline = Instant::now() + Duration::from_secs(start.expires_in_seconds.max(0) as u64);
        while Instant::now() < deadline {
            self.ends.sleep(start.interval_seconds.max(1) as u64 * 1000);
            if cancelled() {
                return Err(AuthError::Other("Sign-in cancelled.".into()));
            }
            let (status, body) = self.post_form(
                &self.ends.legacy_token,
                &[("client_id", LEGACY_CLIENT_ID), ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"), ("device_code", &start.device_code)],
            )?;
            let m = parse(&body);
            if (200..300).contains(&status) {
                let p = pair(&m, "");
                if java_blank(&p.access_token) {
                    return Err(AuthError::Other("Fallback sign-in returned no access token.".into()));
                }
                // May carry no refresh token: the account then works until it expires, then asks again.
                return Ok(p);
            }
            let error = s(&m, "error");
            match poll_error(&self.ends, &error)? {
                true => continue,
                false => {
                    return Err(AuthError::Other(format!(
                        "Fallback sign-in failed: {}",
                        if java_blank(&error) { redact_secrets(&body) } else { error }
                    )))
                }
            }
        }
        Err(AuthError::Other("Fallback sign-in timed out.".into()))
    }

    /// The legacy client's login page, caught by the sign-in window.
    pub fn legacy_authorize_url(&self, pick_account: bool) -> String {
        format!(
            "{}?client_id={}&response_type=code&scope={}&redirect_uri={}{}",
            self.ends.legacy_authorize,
            enc(LEGACY_CLIENT_ID),
            enc(LEGACY_SCOPE),
            enc(LEGACY_DESKTOP_REDIRECT),
            if pick_account { "&prompt=select_account" } else { "" }
        )
    }

    /// Completes a legacy code login, up to the tokens.
    pub fn exchange_legacy_code(&self, code: &str) -> Result<TokenPair> {
        if java_blank(code) {
            return Err(AuthError::Other("Microsoft did not return a sign-in code.".into()));
        }
        slog!("[SourAuth] sign-in window: exchanging the code");
        let (status, body) = self.post_form(
            &self.ends.legacy_token,
            &[("client_id", LEGACY_CLIENT_ID), ("grant_type", "authorization_code"), ("code", code), ("redirect_uri", LEGACY_DESKTOP_REDIRECT), ("scope", LEGACY_SCOPE)],
        )?;
        ensure_success(status, &body, "sign-in window code exchange")?;
        let p = pair(&parse(&body), "");
        if java_blank(&p.access_token) {
            return Err(AuthError::Other("Microsoft returned no access token for the sign-in code.".into()));
        }
        Ok(p)
    }

    /// Refreshes the legacy tokens; keeps the old refresh token when the endpoint does not rotate it.
    pub fn refresh_legacy(&self, refresh_token: &str) -> Result<TokenPair> {
        if java_blank(refresh_token) {
            return Err(AuthError::Other("This account has no refresh token. Sign in again.".into()));
        }
        let (status, body) = self.post_form(
            &self.ends.legacy_token,
            &[("client_id", LEGACY_CLIENT_ID), ("grant_type", "refresh_token"), ("refresh_token", refresh_token), ("scope", LEGACY_SCOPE)],
        )?;
        ensure_success(status, &body, "fallback token refresh")?;
        Ok(pair(&parse(&body), refresh_token))
    }

    // ---- Xbox -> Minecraft -----------------------------------------------------------------------

    /// The account object in state.json's shape, tokens in PLAIN text (the store protects them on the way to
    /// disk).
    pub fn build_account(&self, client_id: &str, tokens: &TokenPair, legacy: bool, new_id: &str, now_ms: i64) -> Result<Value> {
        let (user_token, xuid) = self.authenticate_xbox(&tokens.access_token, legacy)?;
        let (xsts, uhs) = self.authorize_xsts(&user_token)?;
        let mc_token = self.login_minecraft(client_id, &uhs, &xsts)?;
        let owns = self.fetch_entitlements(&mc_token);
        let (uuid, name) = self.fetch_profile(&mc_token)?;
        self.step(
            "Minecraft ownership",
            200,
            true,
            if owns { "entitlements present; profile resolved" } else { "entitlements empty but profile resolved (owned)" },
        );
        Ok(json!({
            "id": new_id,
            "displayName": name,
            "email": "",
            "type": "Microsoft",
            "remembered": true,
            "note": "Real Microsoft \u{2192} Xbox \u{2192} Minecraft auth complete",
            "uuid": uuid,
            "xuid": xuid,
            "accessToken": mc_token,
            "refreshToken": tokens.refresh_token,
            "accessTokenExpiresAt": now_ms + tokens.expires_in_seconds * 1000,
            "minecraftOwned": true,
            "authFlow": if legacy { FLOW_LEGACY } else { FLOW_MSA },
        }))
    }

    fn authenticate_xbox(&self, ms_token: &str, legacy: bool) -> Result<(String, String)> {
        let payload = json!({
            "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("{}{ms_token}", if legacy { "t=" } else { "d=" }) },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        })
        .to_string();
        let (status, body) = self.send_with_retry("POST", &self.ends.xbl_user_auth, JSON_XBL, Some(payload.as_bytes()), "Xbox user auth")?;
        let ok = status / 100 == 2;
        self.step("XBL user auth", status, ok, &if ok { "user token issued".to_string() } else { redact_secrets(&body) });
        ensure_success(status, &body, "Xbox user auth")?;
        let m = parse(&body);
        let first = first_xui(&m);
        let token = s(&m, "Token");
        if java_blank(&token) {
            return Err(AuthError::Other(format!(
                "Xbox user auth succeeded (HTTP {status}) but returned no Token field. Response shape unexpected: {}",
                redact_secrets(&body)
            )));
        }
        Ok((token, s(&first, "xid")))
    }

    fn authorize_xsts(&self, user_token: &str) -> Result<(String, String)> {
        let payload = json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [user_token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        })
        .to_string();
        let (status, body) = self.send_with_retry("POST", &self.ends.xsts, JSON_XBL, Some(payload.as_bytes()), "XSTS authorize")?;
        if status / 100 != 2 {
            let xerr = parse(&body).get("XErr").and_then(json_long).unwrap_or(0);
            let reason = describe_xsts_xerr(xerr);
            self.step("XSTS authorize", status, false, &format!("{}XErr={xerr}", reason.map(|r| format!("{r} ")).unwrap_or_default()));
            return Err(AuthError::Other(format!(
                "XSTS authorize failed with HTTP {status}{}{}. This is an Xbox account issue, NOT the Minecraft allow-list.\n{}",
                if xerr == 0 { String::new() } else { format!(" (XErr={xerr})") },
                reason.map(|r| format!(" \u{2014} {r}")).unwrap_or_default(),
                redact_secrets(&body)
            )));
        }
        self.step("XSTS authorize", status, true, "XSTS token issued (SandboxId=RETAIL)");
        let m = parse(&body);
        let token = s(&m, "Token");
        if java_blank(&token) {
            return Err(AuthError::Other(format!("XSTS authorize succeeded (HTTP {status}) but returned no Token field: {}", redact_secrets(&body))));
        }
        Ok((token, s(&first_xui(&m), "uhs")))
    }

    fn login_minecraft(&self, client_id: &str, uhs: &str, xsts: &str) -> Result<String> {
        let payload = json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts}"), "ensureLegacyEnabled": true }).to_string();
        let (status, body) = self.send_with_retry("POST", &self.ends.mc_login, JSON, Some(payload.as_bytes()), "Minecraft login")?;
        if status == 403 {
            let reason = json_reason(&body);
            if reason.as_deref().is_some_and(|r| r.to_uppercase().contains("SUSPENDED")) {
                self.step("Minecraft login_with_xbox", 403, false, "ACCOUNT_SUSPENDED \u{2014} Minecraft account is suspended");
                return Err(AuthError::Other(format!(
                    "This Minecraft account is SUSPENDED.\n\nMicrosoft, Xbox Live and XSTS all signed in fine \u{2014} Minecraft's own service refused the final step because the account is under suspension. That is a Mojang/Minecraft account action; nothing in the launcher or the client can work around it, and reinstalling will not change it.\n\nWhat you can do: sign in with a different account to play now, and appeal the suspension with Minecraft support.\n\nDetails: HTTP 403 {}",
                    redact_secrets(&body)
                )));
            }
            if let Some(r) = reason {
                self.step("Minecraft login_with_xbox", 403, false, &format!("403 {r}"));
                return Err(AuthError::Other(format!(
                    "Minecraft refused the final sign-in step (HTTP 403), reason: {r}.\n\nThis is an account-side refusal from Minecraft services, not an allow-list problem \u{2014} the appID gate does not send a reason.\n\nDetails: HTTP 403 {}",
                    redact_secrets(&body)
                )));
            }
            self.step("Minecraft login_with_xbox", 403, false, "ALLOWLIST 403 \u{2014} appID not on Minecraft API allow-list");
            return Err(AuthError::Allowlist(format!(
                "ALLOWLIST 403 at login_with_xbox.\n\nMicrosoft, Xbox Live, and XSTS all succeeded \u{2014} Minecraft services refused the final token exchange with HTTP 403. With a valid XSTS token in hand, the only cause of a 403 here is the Azure application allow-list for the Minecraft API (https://aka.ms/mce-reviewappid).\n\nIf this appID was just approved and you still see this: the approval has not propagated yet (retry later), or the appID that was allow-listed does not match the client_id this build is using.\nclient_id in use: {client_id}\n\nDetails: HTTP 403 {}",
                redact_secrets(&body)
            )));
        }
        if status == 401 {
            self.step("Minecraft login_with_xbox", 401, false, "identityToken rejected (malformed/expired)");
            return Err(AuthError::Other(format!(
                "Minecraft login_with_xbox returned HTTP 401 \u{2014} the XBL3.0 identity token was rejected as malformed or expired. This is a token-formatting/timing issue, not the allow-list. Details: {}",
                redact_secrets(&body)
            )));
        }
        let ok = status / 100 == 2;
        self.step("Minecraft login_with_xbox", status, ok, &if ok { "Minecraft access token issued".to_string() } else { redact_secrets(&body) });
        ensure_success(status, &body, "Minecraft login")?;
        let token = s(&parse(&body), "access_token");
        if java_blank(&token) {
            return Err(AuthError::Other(format!("Minecraft login succeeded (HTTP {status}) but returned no access_token: {}", redact_secrets(&body))));
        }
        Ok(token)
    }

    /// Informational only - never fails the sign-in (ownership is the profile's answer).
    fn fetch_entitlements(&self, mc_token: &str) -> bool {
        let header = format!("Authorization: Bearer {mc_token}\r\nAccept: application/json");
        let Ok((status, body)) = self.send_with_retry("GET", &self.ends.mc_entitlements, &header, None, "Minecraft entitlements") else {
            return false;
        };
        let ok = status / 100 == 2;
        let owns = ok && parse(&body).get("items").and_then(Value::as_array).map(|a| !a.is_empty()).unwrap_or(false);
        self.step(
            "Minecraft entitlements",
            status,
            ok,
            if ok { if owns { "items present" } else { "no items (informational)" } } else { "non-2xx (informational, ignored)" },
        );
        owns
    }

    fn fetch_profile(&self, mc_token: &str) -> Result<(String, String)> {
        let header = format!("Authorization: Bearer {mc_token}\r\nAccept: application/json");
        let (status, body) = self.send_with_retry("GET", &self.ends.mc_profile, &header, None, "Minecraft profile")?;
        if status == 404 {
            self.step("Minecraft profile", 404, false, "no Java Edition profile on this account (not owned)");
            return Err(AuthError::Other("This Microsoft account doesn't own Minecraft: Java Edition. Sign in with the account that bought it.".into()));
        }
        let ok = status / 100 == 2;
        self.step("Minecraft profile", status, ok, &if ok { "profile resolved".to_string() } else { redact_secrets(&body) });
        ensure_success(status, &body, "Minecraft profile")?;
        let m = parse(&body);
        let (id, name) = (s(&m, "id"), s(&m, "name"));
        if java_blank(&id) || java_blank(&name) {
            return Err(AuthError::Other(format!("Minecraft profile succeeded (HTTP {status}) but was missing id/name: {}", redact_secrets(&body))));
        }
        Ok((id, name))
    }

    /// The current profile name: ONE request, no retry - the profile endpoint is the one Minecraft services
    /// suspended an account over when it was polled. None for anything but a 200 with a name.
    pub fn current_profile_name(&self, mc_token: &str) -> Option<String> {
        if java_blank(mc_token) {
            return None;
        }
        let header = format!("Authorization: Bearer {mc_token}\r\nAccept: application/json");
        let (status, body) = self.client.exchange("GET", &self.ends.mc_profile, Some(&header), None).ok()?;
        if status != 200 {
            return None;
        }
        Some(s(&parse(&body), "name")).filter(|n| !java_blank(n))
    }
}

/// The device-code poll's error answers: Ok(true) = ask again, Ok(false) = unknown (caller words it),
/// Err = a known refusal. Shared by both flows, whose wording for these four is the same.
fn poll_error(ends: &Endpoints, error: &str) -> Result<bool> {
    match error {
        "authorization_pending" => Ok(true),
        "slow_down" => {
            ends.sleep(2_000);
            Ok(true)
        }
        "authorization_declined" => Err(AuthError::Other("Microsoft sign-in was declined.".into())),
        "bad_verification_code" => Err(AuthError::Other("Microsoft sign-in returned an invalid device code.".into())),
        "expired_token" => Err(AuthError::Other("Microsoft sign-in expired before completion.".into())),
        _ => Ok(false),
    }
}

fn pair(m: &Map<String, Value>, keep_refresh: &str) -> TokenPair {
    let rotated = s(m, "refresh_token");
    TokenPair {
        access_token: s(m, "access_token"),
        refresh_token: if java_blank(&rotated) && !keep_refresh.is_empty() { keep_refresh.to_string() } else { rotated },
        expires_in_seconds: int(m, "expires_in", 3600),
    }
}

fn first_xui(m: &Map<String, Value>) -> Map<String, Value> {
    m.get("DisplayClaims")
        .and_then(|c| c.get("xui"))
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn ensure_success(status: u32, body: &str, label: &str) -> Result<()> {
    if !(200..300).contains(&status) {
        let b = redact_secrets(body);
        return Err(AuthError::Other(format!("{label} failed with HTTP {status}{}", if java_blank(&b) { String::new() } else { format!("\n{b}") })));
    }
    Ok(())
}

/// A plain sentence for an XSTS `XErr` code.
pub fn describe_xsts_xerr(xerr: i64) -> Option<&'static str> {
    match xerr {
        2148916233 => Some("the Microsoft account has no Xbox account \u{2014} create one at xbox.com, then retry"),
        2148916235 => Some("Xbox Live is not available in this account's country/region"),
        2148916236 | 2148916237 => Some("the account needs adult verification (South Korea)"),
        2148916238 => Some("the account is a child (<18) and must be added to a Family group by an adult"),
        _ => None,
    }
}

/// The body's `reason`: a scan, not a parse - this runs on a body that already failed once.
pub fn json_reason(body: &str) -> Option<String> {
    let key = body.find("\"reason\"")?;
    let colon = key + 8 + body[key + 8..].find(':')?;
    let open = colon + 1 + body[colon + 1..].find('"')?;
    let close = open + 1 + body[open + 1..].find('"')?;
    let v = body[open + 1..close].trim();
    (!v.is_empty()).then(|| v.to_string())
}

/// Token values masked in both JSON (`"access_token": "***"`) and form (`code=***`) shapes.
pub fn redact_secrets(body: &str) -> String {
    const KEYS: [&str; 5] = ["access_token", "refresh_token", "id_token", "code", "client_secret"];
    let lower = body.to_ascii_lowercase();
    let bytes = body.as_bytes();
    let mut out = String::with_capacity(body.len());
    let mut i = 0;
    'outer: while i < body.len() {
        for k in KEYS {
            // JSON: "key" \s* : \s* "value"
            if lower[i..].starts_with(&format!("\"{k}\"")) {
                let mut j = i + k.len() + 2;
                while j < body.len() && (bytes[j] as char).is_whitespace() {
                    j += 1;
                }
                if j < body.len() && bytes[j] == b':' {
                    j += 1;
                    while j < body.len() && (bytes[j] as char).is_whitespace() {
                        j += 1;
                    }
                    if j < body.len() && bytes[j] == b'"' {
                        if let Some(end) = body[j + 1..].find('"') {
                            out.push_str(&body[i..=j]);
                            out.push_str("***\"");
                            i = j + 1 + end + 1;
                            continue 'outer;
                        }
                    }
                }
            }
            // form: key=value up to & or whitespace
            if lower[i..].starts_with(&format!("{k}=")) {
                let start = i + k.len() + 1;
                let mut j = start;
                while j < body.len() && bytes[j] != b'&' && !(bytes[j] as char).is_whitespace() {
                    j += 1;
                }
                out.push_str(&body[i..start]);
                out.push_str("***");
                i = j;
                continue 'outer;
            }
        }
        let ch = body[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Straight to oauth20_remoteconnect.srf with the code pre-filled and the picker forced.
pub fn account_picker_uri(verification_uri: &str, user_code: &str) -> String {
    let mut base = if java_blank(verification_uri) { "https://login.live.com/oauth20_remoteconnect.srf".to_string() } else { verification_uri.to_string() };
    if base.contains("microsoft.com/link") {
        base = "https://login.live.com/oauth20_remoteconnect.srf".into();
    }
    let sep = if base.contains('?') { "&" } else { "?" };
    format!("{base}{sep}otc={}&prompt=select_account", enc(user_code))
}

/// A loopback redirect URI, split into its parts.
#[derive(Debug, Clone, PartialEq)]
pub struct Loopback {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Loopback {
    pub fn uri(&self) -> String {
        format!("{}://{}:{}{}", self.scheme, self.host, self.port, self.path)
    }
}

/// An explicit port with no path is taken literally (some registrations list a bare
/// `http://localhost:<port>`, and Microsoft matches the path exactly); no port and no path gets `/callback`.
pub fn create_redirect(configured: &str) -> Loopback {
    let fallback = Loopback { scheme: "http".into(), host: "localhost".into(), port: FALLBACK_LOOPBACK_PORT, path: "/callback".into() };
    let raw = java_trim(configured);
    let raw = if raw.is_empty() { "http://localhost" } else { raw };
    let Some((scheme, rest)) = raw.split_once("://") else { return fallback };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let path = path.split(['?', '#']).next().unwrap_or("");
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => match p.parse::<u16>() {
            Ok(p) if p > 0 => (h, Some(p)),
            _ => return fallback,
        },
        None => (authority, None),
    };
    let host = if host.is_empty() { "localhost" } else { host };
    let pathless = path.is_empty() || path == "/";
    let path = if pathless { if port.is_some() { "" } else { "/callback" } } else { path };
    Loopback { scheme: scheme.to_string(), host: host.to_string(), port: port.unwrap_or(FALLBACK_LOOPBACK_PORT), path: path.to_string() }
}

/// The interactive (PKCE, loopback) authorize URL. `prompt=select_account` always: without it Microsoft
/// silently hands back whatever account the browser is already signed into.
pub fn authorize_url(cfg: &MsaConfig, redirect: &Loopback, challenge: &str) -> String {
    format!(
        "{}?client_id={}&response_type=code&redirect_uri={}&response_mode=query&scope={}&prompt=select_account&code_challenge={}&code_challenge_method=S256",
        cfg.authorize_endpoint(),
        enc(&cfg.client_id),
        enc(&redirect.uri()),
        enc(&cfg.scopes()),
        enc(challenge)
    )
}

impl Chain<'_> {
    /// PKCE through a one-shot loopback server. `open` shows the page (the launcher's sign-in window, or the
    /// system browser); `cancelled` is polled. Five minutes.
    pub fn interactive_authorize(&self, cfg: &MsaConfig, open: &dyn Fn(&str) -> std::result::Result<(), String>, cancelled: &dyn Fn() -> bool) -> Result<TokenPair> {
        let redirect = create_redirect(&cfg.redirect_uri);
        let (verifier, challenge) = pkce()?;
        let listener = std::net::TcpListener::bind((redirect.host.as_str(), redirect.port))
            .map_err(|e| AuthError::Other(format!("Could not listen for the Microsoft callback on {}: {e}", redirect.uri())))?;
        listener.set_nonblocking(true).map_err(|e| AuthError::Other(e.to_string()))?;
        open(&authorize_url(cfg, &redirect, &challenge))?;
        // Diagnostic only: never a toast - it is the address listening for an auth code.
        slog!("[SourAuth] waiting for the browser callback on {}", redirect.uri());
        let context = if redirect.path.is_empty() { "/".to_string() } else { redirect.path.clone() };
        let deadline = Instant::now() + Duration::from_secs(5 * 60);
        let query = loop {
            if Instant::now() >= deadline {
                return Err(AuthError::Other("Interactive sign-in timed out waiting for the Microsoft callback.".into()));
            }
            if cancelled() {
                return Err(AuthError::Other("Sign-in cancelled.".into()));
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    if let Some(q) = serve_callback(stream, &context) {
                        break q;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(100)),
                Err(e) => return Err(AuthError::Other(format!("Microsoft callback failed: {e}"))),
            }
        };
        let get = |k: &str| query.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
        if let Some(error) = get("error") {
            return Err(AuthError::Other(format!("Microsoft sign-in failed: {}", get("error_description").unwrap_or(error))));
        }
        let code = get("code").unwrap_or_default();
        if java_blank(&code) {
            return Err(AuthError::Other("Microsoft sign-in did not return an authorization code.".into()));
        }
        self.exchange_code(cfg, &redirect.uri(), &verifier, &code)
    }
}

/// One loopback request: the query if it hit the context path (a prefix match), with
/// the result page written back. None for anything else (a favicon), which gets a 404 and is not counted.
fn serve_callback(mut stream: std::net::TcpStream, context: &str) -> Option<Vec<(String, String)>> {
    use std::io::{BufRead, BufReader, Write};
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut line = String::new();
    BufReader::new(stream.try_clone().ok()?).read_line(&mut line).ok()?;
    let target = line.split_whitespace().nth(1).unwrap_or("");
    let (path, raw_query) = target.split_once('?').unwrap_or((target, ""));
    if !path.starts_with(context) {
        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return None;
    }
    let query = parse_query(raw_query);
    let has = |k: &str| query.iter().any(|(key, _)| key == k);
    let failed = has("error") || !has("code");
    let find = |k: &str| query.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
    let detail = find("error_description").or_else(|| find("error")).unwrap_or_default();
    let page = callback_page(failed, &detail);
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        page.len()
    );
    let _ = stream.write_all(page.as_bytes());
    Some(query)
}

const MARK_PNG: &[u8] = include_bytes!("../../src/main/resources/brand/mark.png");
const SCENE_JPG: &[u8] = include_bytes!("../../src/main/resources/backgrounds/sour-default-background.jpg");

/// The page Microsoft drops the player on.
pub fn callback_page(failed: bool, detail: &str) -> String {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let heading = if failed { "Sign-in didn't finish" } else { "You're signed in" };
    let body = if failed {
        "Microsoft didn't hand back an authorisation. Close this tab and try again from the launcher."
    } else {
        "You can close this tab and head back to the launcher."
    };
    let note = if failed && !java_blank(detail) { format!("<p class=\"detail\">{}</p>", escape_html(detail)) } else { String::new() };
    let accent = if failed { "#E5534B" } else { "#4CAF50" };
    let mark = format!("<img class=\"mark\" src=\"data:image/png;base64,{}\" alt=\"\">", b64.encode(MARK_PNG));
    let scene = format!("url('data:image/jpeg;base64,{}')", b64.encode(SCENE_JPG));
    CALLBACK_TEMPLATE
        .replace("%ACCENT%", accent)
        .replace("%SCENE%", &scene)
        .replace("%MARK%", &mark)
        .replace("%HEADING%", heading)
        .replace("%BODY%", body)
        .replace("%NOTE%", &note)
}

fn escape_html(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const CALLBACK_TEMPLATE: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>SourClient</title>
<style>
  :root { --accent: %ACCENT%; }
  * { box-sizing: border-box; }
  html, body { height: 100%; margin: 0; }
  body {
    display: flex; align-items: center; justify-content: center;
    background: #0B0F14; color: #E6EDF3; padding: 24px;
    font-family: "Segoe UI", -apple-system, BlinkMacSystemFont, Roboto, Arial, sans-serif;
    -webkit-font-smoothing: antialiased;
    position: relative; overflow: hidden;
  }
  .scene {
    position: fixed; inset: -60px; z-index: 0;
    background: %SCENE% center/cover no-repeat;
    filter: blur(26px) saturate(.85) brightness(.42);
  }
  .scrim { position: fixed; inset: 0; z-index: 1;
    background: radial-gradient(120% 90% at 50% 40%, rgba(11,15,20,.35) 0%, rgba(11,15,20,.88) 70%); }
  .card {
    position: relative; z-index: 2;
    width: 100%; max-width: 460px; text-align: center;
    background: rgba(17,22,28,.86); border: 1px solid rgba(230,237,243,.10);
    border-radius: 16px; padding: 40px 36px 34px;
    box-shadow: 0 24px 60px rgba(0,0,0,.55);
    overflow: hidden;
    -webkit-backdrop-filter: blur(6px); backdrop-filter: blur(6px);
  }
  .card::before {
    content: ""; position: absolute; inset: 0 0 auto 0; height: 2px; background: var(--accent);
  }
  .mark { width: 64px; height: 64px; margin: 0 auto 22px; display: block; }
  h1 { margin: 0 0 10px; font-size: 22px; font-weight: 600; letter-spacing: -.01em; }
  p { margin: 0; font-size: 14.5px; line-height: 1.6; color: #9AA4AE; }
  .detail {
    margin-top: 16px; padding: 10px 12px; border-radius: 8px;
    background: rgba(229,83,75,.10); color: #E5534B;
    font-size: 12.5px; word-break: break-word;
  }
  @media (prefers-reduced-motion: no-preference) {
    .card { animation: rise .32s cubic-bezier(.22,.61,.36,1) both; }
    @keyframes rise { from { opacity: 0; transform: translateY(8px); } }
  }
</style></head>
<body>
  <div class="scene"></div>
  <div class="scrim"></div>
  <main class="card">
    %MARK%
    <h1>%HEADING%</h1>
    <p>%BODY%</p>
    %NOTE%
  </main>
</body></html>
"#;

/// A PKCE code verifier (48 random bytes, base64url, no padding) and its challenge (SHA-256 of it).
pub fn pkce() -> std::result::Result<(String, String), String> {
    use base64::Engine;
    use sha2::Digest;
    let mut bytes = [0u8; 48];
    random(&mut bytes)?;
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let verifier = b64.encode(bytes);
    let challenge = b64.encode(sha2::Sha256::digest(verifier.as_bytes()));
    Ok((verifier, challenge))
}

pub(crate) fn random(buf: &mut [u8]) -> std::result::Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
        unsafe { BCryptGenRandom(None, buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(|e| format!("no random source: {e}"))
    }
    #[cfg(not(windows))]
    {
        getrandom::getrandom(buf).map_err(|e| format!("no random source: {e}"))
    }
}

/// The scopes, normalized.
pub fn normalized_scopes(raw: &str) -> String {
    let cleaned = raw.replace(',', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        DEFAULT_SCOPES.to_string()
    } else {
        cleaned
    }
}

/// The authority URL, normalized.
pub fn normalize_authority(authority: &str) -> String {
    if java_blank(authority) {
        DEFAULT_AUTHORITY.to_string()
    } else if authority.ends_with('/') {
        authority.to_string()
    } else {
        format!("{authority}/")
    }
}

/// Form encoding: alphanumerics and `.-*_` kept, space as `+`, everything else `%XX`.
pub fn enc(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn form(fields: &[(&str, &str)]) -> String {
    fields.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&")
}

/// Form decoding: `+` is a space, `%XX` a byte.
pub fn url_decode(value: &str) -> String {
    let b = value.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or(()) {
                    Ok(v) => {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A query string as key/value pairs.
pub fn parse_query(raw: &str) -> Vec<(String, String)> {
    if java_blank(raw) {
        return vec![];
    }
    raw.split('&')
        .map(|pair| match pair.find('=') {
            Some(i) if i > 0 => (url_decode(&pair[..i]), url_decode(&pair[i + 1..])),
            _ => (url_decode(pair), String::new()),
        })
        .collect()
}

fn parse(body: &str) -> Map<String, Value> {
    serde_json::from_str::<Value>(body).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

/// A string as-is, a number or boolean as text, anything else "".
fn s(m: &Map<String, Value>, key: &str) -> String {
    match m.get(key) {
        Some(Value::String(v)) => v.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn json_long(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| v.as_str().and_then(|t| t.trim().parse().ok()))
}

fn int(m: &Map<String, Value>, key: &str, fallback: i64) -> i64 {
    m.get(key).and_then(json_long).unwrap_or(fallback)
}

fn java_trim(v: &str) -> &str {
    v.trim_matches(|c: char| c <= ' ')
}

fn java_blank(v: &str) -> bool {
    v.chars().all(char::is_whitespace)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// A recorded request: method, path, headers (lower-cased names), body.
    #[derive(Debug, Clone)]
    pub struct Seen {
        pub method: String,
        pub path: String,
        pub headers: HashMap<String, String>,
        pub body: String,
    }

    /// A local HTTP/1.1 server answering scripted (status, body) per path, in order; the last answer repeats.
    pub struct Mock {
        pub base: String,
        pub seen: Arc<Mutex<Vec<Seen>>>,
    }

    impl Mock {
        pub fn start(script: Vec<(&str, Vec<(u32, String)>)>) -> Mock {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
            let seen = Arc::new(Mutex::new(Vec::new()));
            let mut answers: HashMap<String, (Vec<(u32, String)>, usize)> = script.into_iter().map(|(p, a)| (p.to_string(), (a, 0))).collect();
            let log = seen.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut stream) = stream else { continue };
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_err() || line.is_empty() {
                        continue;
                    }
                    let mut parts = line.split_whitespace();
                    let method = parts.next().unwrap_or("").to_string();
                    let full = parts.next().unwrap_or("").to_string();
                    let path = full.split('?').next().unwrap_or("").to_string();
                    let mut headers = HashMap::new();
                    loop {
                        let mut h = String::new();
                        reader.read_line(&mut h).unwrap();
                        let h = h.trim_end();
                        if h.is_empty() {
                            break;
                        }
                        if let Some((k, v)) = h.split_once(':') {
                            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                        }
                    }
                    let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
                    let mut body = vec![0u8; len];
                    reader.read_exact(&mut body).unwrap();
                    log.lock().unwrap().push(Seen { method, path: full.clone(), headers, body: String::from_utf8_lossy(&body).into_owned() });
                    let (status, reply) = match answers.get_mut(&path) {
                        Some((list, i)) => {
                            let a = list[(*i).min(list.len() - 1)].clone();
                            *i += 1;
                            a
                        }
                        None => (404, "{}".to_string()),
                    };
                    // A 3xx points at /landing, for the redirect-policy test.
                    let location = if (300..400).contains(&status) { "Location: /landing\r\n" } else { "" };
                    let _ = write!(stream, "HTTP/1.1 {status} X\r\n{location}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
                }
            });
            Mock { base, seen }
        }

        pub fn ends(&self) -> Endpoints {
            let b = &self.base;
            Endpoints {
                xbl_user_auth: format!("{b}/xbl"),
                xsts: format!("{b}/xsts"),
                mc_login: format!("{b}/mclogin"),
                mc_entitlements: format!("{b}/ent"),
                mc_profile: format!("{b}/profile"),
                legacy_device_code: format!("{b}/live/connect"),
                legacy_token: format!("{b}/live/token"),
                legacy_authorize: format!("{b}/live/authorize"),
                time_scale: 0.0,
            }
        }

        pub fn seen(&self, path: &str) -> Vec<Seen> {
            self.seen.lock().unwrap().iter().filter(|s| s.path.split('?').next() == Some(path)).cloned().collect()
        }
    }

    pub fn happy_chain() -> Vec<(&'static str, Vec<(u32, String)>)> {
        vec![
            ("/xbl", vec![(200, r#"{"Token":"USERTOK","DisplayClaims":{"xui":[{"uhs":"UHS1","xid":"2535400000000001"}]}}"#.into())]),
            ("/xsts", vec![(200, r#"{"Token":"XSTSTOK","DisplayClaims":{"xui":[{"uhs":"UHS2"}]}}"#.into())]),
            ("/mclogin", vec![(200, r#"{"access_token":"MCTOK","expires_in":86400}"#.into())]),
            ("/ent", vec![(200, r#"{"items":[{"name":"game_minecraft"}]}"#.into())]),
            ("/profile", vec![(200, r#"{"id":"0123456789abcdef0123456789abcdef","name":"Tester"}"#.into())]),
        ]
    }

    fn form_of(body: &str) -> HashMap<String, String> {
        parse_query(body).into_iter().collect()
    }

    #[test]
    fn device_code_then_the_whole_chain_builds_the_account() {
        let mut script = happy_chain();
        script.push(("/consumers/oauth2/v2.0/devicecode", vec![(200, r#"{"device_code":"DEV","user_code":"ABCD-1234","verification_uri":"https://microsoft.com/devicelogin","message":"Go","interval":1,"expires_in":60}"#.into())]));
        script.push((
            "/consumers/oauth2/v2.0/token",
            vec![(400, r#"{"error":"authorization_pending"}"#.into()), (400, r#"{"error":"slow_down"}"#.into()), (200, r#"{"access_token":"MSTOK","refresh_token":"REFRESH","expires_in":3600}"#.into())],
        ));
        let mock = Mock::start(script);
        let ends = mock.ends();
        let client = Client::new().unwrap();
        let steps: Mutex<Vec<String>> = Mutex::new(vec![]);
        let record = |n: &str, st: u32, ok: bool, _: &str| steps.lock().unwrap().push(format!("{n} {st} {ok}"));
        let chain = Chain { client: &client, ends: &ends, steps: Some(&record) };
        let cfg = MsaConfig { client_id: "my-client".into(), authority: format!("{}/consumers", mock.base), ..Default::default() };
        let start = chain.begin_device(&cfg).unwrap();
        assert_eq!((start.user_code.as_str(), start.interval_seconds, start.expires_in_seconds), ("ABCD-1234", 1, 60));
        let tokens = chain.poll_device(&cfg, &start, &|| false).unwrap();
        assert_eq!(tokens, TokenPair { access_token: "MSTOK".into(), refresh_token: "REFRESH".into(), expires_in_seconds: 3600 });
        let account = chain.build_account("my-client", &tokens, false, "new-id", 1_000).unwrap();
        assert_eq!(
            account,
            json!({"id":"new-id","displayName":"Tester","email":"","type":"Microsoft","remembered":true,
                   "note":"Real Microsoft \u{2192} Xbox \u{2192} Minecraft auth complete","uuid":"0123456789abcdef0123456789abcdef",
                   "xuid":"2535400000000001","accessToken":"MCTOK","refreshToken":"REFRESH","accessTokenExpiresAt":3_601_000,
                   "minecraftOwned":true,"authFlow":"msa"})
        );
        // What went over the wire.
        let dc = form_of(&mock.seen("/consumers/oauth2/v2.0/devicecode")[0].body);
        assert_eq!((dc["client_id"].as_str(), dc["scope"].as_str()), ("my-client", DEFAULT_SCOPES));
        let polls = mock.seen("/consumers/oauth2/v2.0/token");
        assert_eq!(polls.len(), 3);
        assert_eq!(form_of(&polls[0].body)["grant_type"], "urn:ietf:params:oauth:grant-type:device_code");
        let xbl = &mock.seen("/xbl")[0];
        assert_eq!(xbl.headers["x-xbl-contract-version"], "1");
        let xbl: Value = serde_json::from_str(&xbl.body).unwrap();
        assert_eq!(xbl["Properties"]["RpsTicket"], "d=MSTOK");
        let xsts: Value = serde_json::from_str(&mock.seen("/xsts")[0].body).unwrap();
        assert_eq!((xsts["Properties"]["UserTokens"][0].as_str(), xsts["RelyingParty"].as_str()), (Some("USERTOK"), Some("rp://api.minecraftservices.com/")));
        let login: Value = serde_json::from_str(&mock.seen("/mclogin")[0].body).unwrap();
        assert_eq!(login, json!({"identityToken":"XBL3.0 x=UHS2;XSTSTOK","ensureLegacyEnabled":true}));
        assert_eq!(mock.seen("/profile")[0].headers["authorization"], "Bearer MCTOK");
        assert_eq!(
            *steps.lock().unwrap(),
            vec!["XBL user auth 200 true", "XSTS authorize 200 true", "Minecraft login_with_xbox 200 true", "Minecraft entitlements 200 true", "Minecraft profile 200 true", "Minecraft ownership 200 true"]
        );
    }

    #[test]
    fn the_legacy_flow_sends_t_and_keeps_an_unrotated_refresh_token() {
        let mut script = happy_chain();
        script.push(("/live/token", vec![(200, r#"{"access_token":"LIVETOK","expires_in":"7200"}"#.into())]));
        let mock = Mock::start(script);
        let ends = mock.ends();
        let client = Client::new().unwrap();
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let tokens = chain.refresh_legacy("OLDREFRESH").unwrap();
        assert_eq!(tokens, TokenPair { access_token: "LIVETOK".into(), refresh_token: "OLDREFRESH".into(), expires_in_seconds: 7200 });
        let sent = form_of(&mock.seen("/live/token")[0].body);
        assert_eq!((sent["client_id"].as_str(), sent["scope"].as_str(), sent["grant_type"].as_str()), (LEGACY_CLIENT_ID, LEGACY_SCOPE, "refresh_token"));
        let account = chain.build_account(LEGACY_CLIENT_ID, &tokens, true, "x", 0).unwrap();
        assert_eq!(account["authFlow"], "legacy");
        let xbl: Value = serde_json::from_str(&mock.seen("/xbl")[0].body).unwrap();
        assert_eq!(xbl["Properties"]["RpsTicket"], "t=LIVETOK");
        assert_eq!(chain.refresh_legacy("  ").unwrap_err(), AuthError::Other("This account has no refresh token. Sign in again.".into()));
    }

    #[test]
    fn only_a_reasonless_403_is_the_allow_list() {
        let run = |login: (u32, &str)| {
            let mut script = happy_chain();
            script[2] = ("/mclogin", vec![(login.0, login.1.to_string())]);
            let mock = Mock::start(script);
            let ends = mock.ends();
            let client = Client::new().unwrap();
            let chain = Chain { client: &client, ends: &ends, steps: None };
            chain.build_account("cid", &TokenPair { access_token: "a".into(), refresh_token: "r".into(), expires_in_seconds: 1 }, false, "x", 0).unwrap_err()
        };
        let allow = run((403, r#"{"path":"/authentication/login_with_xbox","errorMessage":"Invalid app registration"}"#));
        assert!(matches!(allow, AuthError::Allowlist(_)));
        assert!(allow.message().contains("client_id in use: cid"));
        let suspended = run((403, r#"{"details" : { "reason" : "ACCOUNT_SUSPENDED" },"errorMessage":"suspended"}"#));
        assert!(matches!(suspended, AuthError::Other(ref m) if m.starts_with("This Minecraft account is SUSPENDED.")));
        let other = run((403, r#"{"details":{"reason":"UNDER_AGE"}}"#));
        assert!(matches!(other, AuthError::Other(ref m) if m.starts_with("Minecraft refused the final sign-in step (HTTP 403), reason: UNDER_AGE.")));
        let bad = run((401, r#"{}"#));
        assert!(bad.message().starts_with("Minecraft login_with_xbox returned HTTP 401"));
    }

    #[test]
    fn xsts_and_profile_refusals_read_as_java_words_them() {
        let mut script = happy_chain();
        script[1] = ("/xsts", vec![(401, r#"{"Identity":"0","XErr":2148916233,"Message":""}"#.into())]);
        let mock = Mock::start(script);
        let ends = mock.ends();
        let client = Client::new().unwrap();
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let t = TokenPair { access_token: "a".into(), refresh_token: "r".into(), expires_in_seconds: 1 };
        let e = chain.build_account("c", &t, false, "x", 0).unwrap_err();
        assert!(e.message().starts_with("XSTS authorize failed with HTTP 401 (XErr=2148916233) \u{2014} the Microsoft account has no Xbox account"), "{}", e.message());

        let mut script = happy_chain();
        script[4] = ("/profile", vec![(404, "{}".into())]);
        let mock = Mock::start(script);
        let ends = mock.ends();
        let chain = Chain { client: &client, ends: &ends, steps: None };
        assert_eq!(chain.build_account("c", &t, false, "x", 0).unwrap_err().message(), "This Microsoft account doesn't own Minecraft: Java Edition. Sign in with the account that bought it.");
    }

    #[test]
    fn transient_faults_are_asked_again_and_deterministic_ones_are_not() {
        let mut script = happy_chain();
        script[0] = ("/xbl", vec![(503, "{}".into()), (429, "{}".into()), (200, r#"{"Token":"U","DisplayClaims":{"xui":[{"uhs":"h","xid":"1"}]}}"#.into())]);
        script[4] = ("/profile", vec![(400, r#"{"access_token":"LEAK"}"#.into())]);
        let mock = Mock::start(script);
        let ends = mock.ends();
        let client = Client::new().unwrap();
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let t = TokenPair { access_token: "a".into(), refresh_token: "r".into(), expires_in_seconds: 1 };
        let e = chain.build_account("c", &t, false, "x", 0).unwrap_err();
        assert_eq!(mock.seen("/xbl").len(), 3);
        assert_eq!(mock.seen("/profile").len(), 1, "a 400 is final");
        assert_eq!(e.message(), "Minecraft profile failed with HTTP 400\n{\"access_token\":\"***\"}");
    }

    #[test]
    fn the_device_poll_words_each_refusal() {
        for (error, want) in [
            ("authorization_declined", "Microsoft sign-in was declined."),
            ("bad_verification_code", "Microsoft sign-in returned an invalid device code."),
            ("expired_token", "Microsoft sign-in expired before completion."),
            ("weird", "Microsoft sign-in failed: weird"),
        ] {
            let mock = Mock::start(vec![("/c/oauth2/v2.0/token", vec![(400, format!(r#"{{"error":"{error}"}}"#))])]);
            let ends = mock.ends();
            let client = Client::new().unwrap();
            let chain = Chain { client: &client, ends: &ends, steps: None };
            let cfg = MsaConfig { client_id: "c".into(), authority: format!("{}/c/", mock.base), ..Default::default() };
            let start = DeviceCode { device_code: "d".into(), user_code: "u".into(), verification_uri: String::new(), message: String::new(), interval_seconds: 0, expires_in_seconds: 30 };
            assert_eq!(chain.poll_device(&cfg, &start, &|| false).unwrap_err().message(), want);
        }
        let mock = Mock::start(vec![("/live/token", vec![(400, r#"{"no":"error"}"#.into())])]);
        let ends = mock.ends();
        let client = Client::new().unwrap();
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let start = DeviceCode { device_code: "d".into(), user_code: "u".into(), verification_uri: String::new(), message: String::new(), interval_seconds: 0, expires_in_seconds: 30 };
        assert_eq!(chain.poll_fallback(&start, &|| false).unwrap_err().message(), "Fallback sign-in failed: {\"no\":\"error\"}");
        assert_eq!(chain.poll_fallback(&start, &|| true).unwrap_err().message(), "Sign-in cancelled.");
    }

    /// Plays the browser: reads the authorize URL it was handed, then hits the loopback with `query`.
    pub fn browse_back(url: &str, query: &str) -> (String, String) {
        let q: HashMap<String, String> = parse_query(url.split_once('?').unwrap().1).into_iter().collect();
        let redirect = q["redirect_uri"].clone();
        let parts = crate::http::split_url(&redirect).unwrap();
        if parts.path != "/" {
            // Outside the context path: answered 404 and not taken as the callback. (Under "/" it WOULD be,
            // as a "/" prefix matches it - a real browser asks for it after.)
            let mut favicon = std::net::TcpStream::connect((parts.host.as_str(), parts.port)).unwrap();
            write!(favicon, "GET /favicon.ico HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut answer = String::new();
            let _ = favicon.read_to_string(&mut answer);
            assert!(answer.starts_with("HTTP/1.1 404"));
        }
        let mut s = std::net::TcpStream::connect((parts.host.as_str(), parts.port)).unwrap();
        write!(s, "GET {}?{query} HTTP/1.1\r\nHost: x\r\n\r\n", parts.path).unwrap();
        let mut page = String::new();
        let _ = s.read_to_string(&mut page);
        (q["code_challenge"].clone(), page)
    }

    #[test]
    fn the_browser_sign_in_exchanges_the_callback_code_with_its_own_verifier() {
        let mock = Mock::start(vec![("/t/oauth2/v2.0/token", vec![(200, r#"{"access_token":"A","refresh_token":"R","expires_in":10}"#.into())])]);
        let ends = mock.ends();
        let client = Client::new().unwrap();
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let cfg = MsaConfig { client_id: "cid".into(), authority: format!("{}/t", mock.base), scopes: String::new(), redirect_uri: format!("http://127.0.0.1:{port}/cb") };
        let browser = Mutex::new(None);
        let open = |url: &str| {
            assert!(url.starts_with(&format!("{}/t/oauth2/v2.0/authorize?client_id=cid&response_type=code&redirect_uri=http%3A%2F%2F127.0.0.1%3A{port}%2Fcb&response_mode=query&scope=xboxlive.signin+xboxlive.offline_access&prompt=select_account&code_challenge=", mock.base)));
            let url = url.to_string();
            // The listener is already bound, so this connects before accept() starts.
            *browser.lock().unwrap() = Some(std::thread::spawn(move || browse_back(&url, "code=M.C%2B1&state=x")));
            Ok(())
        };
        let tokens = chain.interactive_authorize(&cfg, &open, &|| false).unwrap();
        assert_eq!(tokens.access_token, "A");
        let (challenge, page) = browser.lock().unwrap().take().unwrap().join().unwrap();
        assert!(page.contains("You're signed in") && page.contains("Cache-Control: no-store"));
        let sent: HashMap<String, String> = parse_query(&mock.seen("/t/oauth2/v2.0/token")[0].body).into_iter().collect();
        assert_eq!((sent["code"].as_str(), sent["grant_type"].as_str(), sent["redirect_uri"].as_str()), ("M.C+1", "authorization_code", format!("http://127.0.0.1:{port}/cb").as_str()));
        use base64::Engine;
        use sha2::Digest;
        assert_eq!(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(sent["code_verifier"].as_bytes())), challenge);
    }

    #[test]
    fn a_refused_browser_sign_in_says_why_and_shows_the_failure_page() {
        let mock = Mock::start(vec![]);
        let ends = mock.ends();
        let client = Client::new().unwrap();
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let cfg = MsaConfig { client_id: "cid".into(), authority: format!("{}/t", mock.base), redirect_uri: format!("http://127.0.0.1:{port}"), ..Default::default() };
        let browser = Mutex::new(None);
        let open = |url: &str| {
            let url = url.to_string();
            *browser.lock().unwrap() = Some(std::thread::spawn(move || browse_back(&url, "error=access_denied&error_description=The+user+said+%3Cno%3E").1));
            Ok(())
        };
        let e = chain.interactive_authorize(&cfg, &open, &|| false).unwrap_err();
        assert_eq!(e.message(), "Microsoft sign-in failed: The user said <no>");
        let page = browser.lock().unwrap().take().unwrap().join().unwrap();
        assert!(page.contains("Sign-in didn't finish") && page.contains("The user said &lt;no&gt;"));
        assert!(mock.seen.lock().unwrap().is_empty(), "no token exchange after a refusal");
    }

    #[test]
    fn small_helpers_match_java() {
        assert_eq!(enc("a b+c/é*~"), "a+b%2Bc%2F%C3%A9*%7E");
        assert_eq!(url_decode("a+b%2Bc%2F%C3%A9"), "a b+c/é");
        assert_eq!(parse_query("code=M.C1&state=&x"), vec![("code".into(), "M.C1".into()), ("state".into(), String::new()), ("x".into(), String::new())]);
        assert_eq!(account_picker_uri("https://www.microsoft.com/link", "AB CD"), "https://login.live.com/oauth20_remoteconnect.srf?otc=AB+CD&prompt=select_account");
        assert_eq!(account_picker_uri("https://x.test/a?b=1", "Q"), "https://x.test/a?b=1&otc=Q&prompt=select_account");
        assert_eq!(create_redirect("").uri(), "http://localhost:53682/callback");
        assert_eq!(create_redirect("http://localhost:4000").uri(), "http://localhost:4000");
        assert_eq!(create_redirect(" http://127.0.0.1:4000/cb ").uri(), "http://127.0.0.1:4000/cb");
        assert_eq!(create_redirect("http://localhost/").uri(), "http://localhost:53682/callback");
        assert_eq!(create_redirect("nonsense").uri(), "http://localhost:53682/callback");
        assert_eq!(normalized_scopes(" a,b   c "), "a b c");
        assert_eq!(normalized_scopes(" , "), DEFAULT_SCOPES);
        assert_eq!(normalize_authority("https://x/t"), "https://x/t/");
        assert_eq!(json_reason(r#"{"details" : { "reason" :  " X " }}"#).as_deref(), Some("X"));
        assert_eq!(json_reason(r#"{"reason":""}"#), None);
        assert_eq!(redact_secrets(r#"{"access_token" : "abc","Refresh_Token":"d","x":"code"} code=QQ&a=1 id_token=zz"#), r#"{"access_token" : "***","Refresh_Token":"***","x":"code"} code=***&a=1 id_token=***"#);
        let (v, c) = pkce().unwrap();
        assert_eq!((v.len(), c.len()), (64, 43));
        let chain_url = Chain { client: &Client::new().unwrap(), ends: &Endpoints::live(), steps: None }.legacy_authorize_url(true);
        assert_eq!(chain_url, "https://login.live.com/oauth20_authorize.srf?client_id=00000000402b5328&response_type=code&scope=service%3A%3Auser.auth.xboxlive.com%3A%3AMBI_SSL&redirect_uri=https%3A%2F%2Flogin.live.com%2Foauth20_desktop.srf&prompt=select_account");
    }
}
