//! Shared HTTPS client for Google's APIs.

use std::sync::Arc;
use std::time::Duration;
use ureq::http::Response;
use ureq::tls::TlsConfig;
use ureq::{Agent, Body};

use crate::error::{CoreError, Result};

/// Largest response body read into memory (a downloaded backup).
const MAX_BODY: u64 = 1 << 30;

pub(crate) fn agent() -> Agent {
    // `ring` is deprecated in rustls only for lacking post-quantum key
    // exchange; classic TLS 1.3 is fine. The alternative (aws-lc-rs) needs
    // CMake and an assembler, which complicates Android cross-builds.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let tls = TlsConfig::builder()
        .unversioned_rustls_crypto_provider(Arc::new(provider))
        .build();
    Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .user_agent("OpenBill")
        .build()
        .new_agent()
}

pub(crate) const RECONNECT: &str =
    "Google Drive access has expired or was removed. Connect Google Drive again.";

/// Turns transport failures and error statuses into user-facing errors.
pub(crate) fn check(result: std::result::Result<Response<Body>, ureq::Error>) -> Result<Response<Body>> {
    let mut resp = result.map_err(|e| {
        CoreError::Network(format!("Couldn't reach Google. Check the internet connection. ({e})"))
    })?;
    let status = resp.status().as_u16();
    if status < 400 {
        return Ok(resp);
    }
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    let detail = google_message(&text);
    if status == 401 || detail.contains("invalid_grant") {
        return Err(CoreError::Auth(RECONNECT.into()));
    }
    Err(CoreError::Network(match status {
        403 if detail.to_lowercase().contains("quota") || detail.contains("storage") => {
            format!("Google Drive refused the upload: {detail}")
        }
        _ => format!("Google returned an error ({status}): {detail}"),
    }))
}

/// The message out of Google's error JSON (API or OAuth style).
fn google_message(text: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let api = v["error"]["message"].as_str();
    let oauth = v["error"].as_str().map(|code| {
        match v["error_description"].as_str() {
            Some(d) => format!("{code}: {d}"),
            None => code.to_string(),
        }
    });
    api.map(str::to_string)
        .or(oauth)
        .unwrap_or_else(|| text.chars().take(200).collect())
}

pub(crate) fn read_text(mut resp: Response<Body>) -> Result<String> {
    resp.body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_string()
        .map_err(|e| CoreError::Network(format!("The download from Google stopped: {e}")))
}

pub(crate) fn read_bytes(mut resp: Response<Body>) -> Result<Vec<u8>> {
    resp.body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_vec()
        .map_err(|e| CoreError::Network(format!("The download from Google stopped: {e}")))
}

pub(crate) fn read_json<T: serde::de::DeserializeOwned>(resp: Response<Body>) -> Result<T> {
    Ok(serde_json::from_str(&read_text(resp)?)?)
}

/// `application/x-www-form-urlencoded` body.
pub(crate) fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Encodes everything except RFC 3986 unreserved characters.
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Decodes `%XX` escapes and `+` (space) in a query value.
pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}
