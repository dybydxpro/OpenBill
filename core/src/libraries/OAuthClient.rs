use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

use crate::dto::OAuthTokens;
use crate::libraries::{HttpClient, Result};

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

    pub fn pkce_challenge(verifier: &str) -> String {
        URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
    }

    pub fn refresh(&self, refresh_token: &str) -> Result<OAuthTokens> {
        HttpClient::read_json(HttpClient::check(
            HttpClient::agent()
                .post(&self.token_url)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(HttpClient::form(&[
                    ("client_id", self.client_id.as_str()),
                    ("client_secret", self.client_secret.as_str()),
                    ("refresh_token", refresh_token),
                    ("grant_type", "refresh_token"),
                ])),
        )?)
    }

    pub fn revoke(&self, token: &str) -> Result<()> {
        HttpClient::check(
            HttpClient::agent()
                .post(&self.revoke_url)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(HttpClient::form(&[("token", token)])),
        )?;
        Ok(())
    }
}
