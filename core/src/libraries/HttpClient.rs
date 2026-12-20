use std::sync::Arc;
use std::time::Duration;
use ureq::http::Response;
use ureq::tls::TlsConfig;
use ureq::{Agent, Body};

use crate::libraries::{CoreError, Result, UrlEncoding};

pub(crate) struct HttpClient;

impl HttpClient {
    pub(crate) const RECONNECT: &'static str =
        "Google Drive access has expired or was removed. Connect Google Drive again.";
    const MAX_BODY: u64 = 1 << 30;

    pub(crate) fn agent() -> Agent {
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

    pub(crate) fn check(
        result: std::result::Result<Response<Body>, ureq::Error>,
    ) -> Result<Response<Body>> {
        let mut resp = result.map_err(|e| {
            CoreError::Network(format!(
                "Couldn't reach Google. Check the internet connection. ({e})"
            ))
        })?;
        let status = resp.status().as_u16();
        if status < 400 {
            return Ok(resp);
        }
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        let detail = Self::google_message(&text);
        if status == 401 || detail.contains("invalid_grant") {
            return Err(CoreError::Auth(Self::RECONNECT.into()));
        }
        Err(CoreError::Network(match status {
            403 if detail.to_lowercase().contains("quota") || detail.contains("storage") => {
                format!("Google Drive refused the upload: {detail}")
            }
            _ => format!("Google returned an error ({status}): {detail}"),
        }))
    }

    pub(crate) fn read_text(mut resp: Response<Body>) -> Result<String> {
        resp.body_mut()
            .with_config()
            .limit(Self::MAX_BODY)
            .read_to_string()
            .map_err(|e| CoreError::Network(format!("The download from Google stopped: {e}")))
    }

    pub(crate) fn read_bytes(mut resp: Response<Body>) -> Result<Vec<u8>> {
        resp.body_mut()
            .with_config()
            .limit(Self::MAX_BODY)
            .read_to_vec()
            .map_err(|e| CoreError::Network(format!("The download from Google stopped: {e}")))
    }

    pub(crate) fn read_json<T: serde::de::DeserializeOwned>(resp: Response<Body>) -> Result<T> {
        Ok(serde_json::from_str(&Self::read_text(resp)?)?)
    }

    pub(crate) fn form(pairs: &[(&str, &str)]) -> String {
        pairs
            .iter()
            .map(|(k, v)| format!("{}={}", UrlEncoding::encode(k), UrlEncoding::encode(v)))
            .collect::<Vec<_>>()
            .join("&")
    }

    fn google_message(text: &str) -> String {
        let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
        let api = v["error"]["message"].as_str();
        let oauth = v["error"]
            .as_str()
            .map(|code| match v["error_description"].as_str() {
                Some(d) => format!("{code}: {d}"),
                None => code.to_string(),
            });
        api.map(str::to_string)
            .or(oauth)
            .unwrap_or_else(|| text.chars().take(200).collect())
    }
}
