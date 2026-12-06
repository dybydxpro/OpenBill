//! Google sign-in for the desktop app (OAuth 2.0 for installed apps).
//!
//! The browser opens Google's consent page; Google sends the user back to a
//! one-off listener on `127.0.0.1`, and the code it brings is exchanged for
//! tokens. PKCE ties that code to this app instance, so the client secret
//! (which Google doesn't treat as secret for desktop apps) is not what
//! protects the account. There is no OpenBill server: tokens go straight
//! from Google to this device.
//!
//! The client ID comes from `OPENBILL_GOOGLE_CLIENT_ID` (and
//! `OPENBILL_GOOGLE_CLIENT_SECRET`), at build time or at run time, so each
//! build or fork can use its own Google Cloud project. On Android the app
//! asks the system (Google Play services) for tokens instead.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub use crate::http::{percent_decode, percent_encode};
use crate::error::{CoreError, Result};
use crate::google_drive::SCOPE;
use crate::http;

/// A Google Cloud OAuth client ("Desktop app" type).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OAuthClient {
    pub client_id: String,
    pub client_secret: String,
    pub auth_url: String,
    pub token_url: String,
    pub revoke_url: String,
}

impl OAuthClient {
    pub fn google(client_id: &str, client_secret: &str) -> Self {
        Self {
            client_id: client_id.trim().into(),
            client_secret: client_secret.trim().into(),
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            revoke_url: "https://oauth2.googleapis.com/revoke".into(),
        }
    }

    /// The client this build uses: the run-time environment wins over the
    /// values baked in at build time. `None` when neither is set.
    pub fn desktop() -> Option<Self> {
        let pick = |runtime: Option<String>, built: Option<&str>| {
            runtime
                .or(built.map(str::to_string))
                .filter(|v| !v.trim().is_empty())
        };
        let id = pick(
            std::env::var("OPENBILL_GOOGLE_CLIENT_ID").ok(),
            option_env!("OPENBILL_GOOGLE_CLIENT_ID"),
        )?;
        let secret = pick(
            std::env::var("OPENBILL_GOOGLE_CLIENT_SECRET").ok(),
            option_env!("OPENBILL_GOOGLE_CLIENT_SECRET"),
        )
        .unwrap_or_default();
        Some(Self::google(&id, &secret))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    /// Seconds the access token stays valid.
    #[serde(default)]
    pub expires_in: u64,
    /// Only sent on the first sign-in; keep it to get new access tokens.
    #[serde(default)]
    pub refresh_token: Option<String>,
}

/// `BASE64URL(SHA256(verifier))`, the PKCE S256 challenge.
pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn random_token(bytes: usize) -> Result<String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).map_err(|e| CoreError::Crypto(e.to_string()))?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

/// A sign-in in progress: the consent page URL to open, and the listener
/// waiting for Google to send the browser back.
pub struct SignIn {
    client: OAuthClient,
    listener: TcpListener,
    redirect_uri: String,
    verifier: String,
    state: String,
    url: String,
}

const CANCELLED: &str = "Google sign-in was cancelled.";

impl SignIn {
    pub fn start(client: &OAuthClient) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let redirect_uri = format!("http://127.0.0.1:{}/", listener.local_addr()?.port());
        let verifier = random_token(32)?;
        let state = random_token(16)?;
        let challenge = pkce_challenge(&verifier);
        let params = [
            ("client_id", client.client_id.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("state", state.as_str()),
            ("access_type", "offline"),
            // Always ask, so Google always sends a refresh token.
            ("prompt", "consent"),
        ];
        let url = format!("{}?{}", client.auth_url, http::form(&params));
        Ok(Self {
            client: client.clone(),
            listener,
            redirect_uri,
            verifier,
            state,
            url,
        })
    }

    /// The consent page to open in the browser.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Waits for the browser to come back (until `timeout`, or until
    /// `cancelled` is set), then exchanges the code for tokens.
    pub fn finish(self, timeout: Duration, cancelled: &AtomicBool) -> Result<Tokens> {
        let deadline = Instant::now() + timeout;
        let code = loop {
            if cancelled.load(Ordering::Relaxed) {
                return Err(CoreError::Validation(CANCELLED.into()));
            }
            if Instant::now() >= deadline {
                return Err(CoreError::Validation(
                    "Google sign-in timed out. Try connecting again.".into(),
                ));
            }
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(answer) = self.answer(stream) {
                        break answer?;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => return Err(e.into()),
            }
        };
        let tokens: Tokens = http::read_json(http::check(
            http::agent()
                .post(&self.client.token_url)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(http::form(&[
                    ("code", code.as_str()),
                    ("client_id", self.client.client_id.as_str()),
                    ("client_secret", self.client.client_secret.as_str()),
                    ("redirect_uri", self.redirect_uri.as_str()),
                    ("grant_type", "authorization_code"),
                    ("code_verifier", self.verifier.as_str()),
                ])),
        )?)?;
        Ok(tokens)
    }

    /// Reads one browser request. `None` for requests that aren't the
    /// redirect (e.g. a favicon), else the code or why there is none.
    fn answer(&self, stream: TcpStream) -> Option<Result<String>> {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).ok()?;
        let target = line.split_whitespace().nth(1).unwrap_or("");
        let Some(query) = target.strip_prefix("/?") else {
            respond(stream, 404, "Not found.");
            return None;
        };
        let param = |name: &str| {
            query
                .split('&')
                .filter_map(|p| p.split_once('='))
                .find(|(k, _)| *k == name)
                .map(|(_, v)| percent_decode(v))
        };
        let result = if param("state").as_deref() != Some(self.state.as_str()) {
            Err(CoreError::Validation(
                "The Google sign-in reply didn't match this request. Try connecting again.".into(),
            ))
        } else if let Some(error) = param("error") {
            Err(CoreError::Validation(if error == "access_denied" {
                CANCELLED.into()
            } else {
                format!("Google sign-in failed: {error}")
            }))
        } else {
            param("code").ok_or_else(|| {
                CoreError::Validation("Google didn't send a sign-in code. Try again.".into())
            })
        };
        match &result {
            Ok(_) => respond(
                stream,
                200,
                "Google Drive is connected. You can close this tab and go back to OpenBill.",
            ),
            Err(e) => respond(stream, 400, &format!("{e} You can close this tab.")),
        }
        Some(result)
    }
}

fn respond(mut stream: TcpStream, status: u16, message: &str) {
    let body = format!(
        "<!doctype html><meta charset=utf-8><title>OpenBill</title>\
         <body style=\"font-family:sans-serif;padding:3em;text-align:center\">\
         <h2>OpenBill</h2><p>{message}</p></body>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status} OK\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.flush();
}

/// A fresh access token from a stored refresh token.
pub fn refresh(client: &OAuthClient, refresh_token: &str) -> Result<Tokens> {
    http::read_json(http::check(
        http::agent()
            .post(&client.token_url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send(http::form(&[
                ("client_id", client.client_id.as_str()),
                ("client_secret", client.client_secret.as_str()),
                ("refresh_token", refresh_token),
                ("grant_type", "refresh_token"),
            ])),
    )?)
}

/// Withdraws the app's access (used when disconnecting). Best effort.
pub fn revoke(client: &OAuthClient, token: &str) -> Result<()> {
    http::check(
        http::agent()
            .post(&client.revoke_url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send(http::form(&[("token", token)])),
    )?;
    Ok(())
}
