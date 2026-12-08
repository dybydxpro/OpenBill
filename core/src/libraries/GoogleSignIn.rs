use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::dto::OAuthTokens;
use crate::libraries::{CoreError, DriveClient, HttpClient, OAuthClient, Result, UrlEncoding};

pub struct GoogleSignIn {
    client: OAuthClient,
    listener: TcpListener,
    redirect_uri: String,
    verifier: String,
    state: String,
    url: String,
}

impl GoogleSignIn {
    const CANCELLED: &'static str = "Google sign-in was cancelled.";

    pub fn start(client: &OAuthClient) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let redirect_uri = format!("http://127.0.0.1:{}/", listener.local_addr()?.port());
        let verifier = Self::random_token(32)?;
        let state = Self::random_token(16)?;
        let challenge = OAuthClient::pkce_challenge(&verifier);
        let params = [
            ("client_id", client.client_id.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("response_type", "code"),
            ("scope", DriveClient::SCOPE),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("state", state.as_str()),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ];
        let url = format!("{}?{}", client.auth_url, HttpClient::form(&params));
        Ok(Self {
            client: client.clone(),
            listener,
            redirect_uri,
            verifier,
            state,
            url,
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn finish(self, timeout: Duration, cancelled: &AtomicBool) -> Result<OAuthTokens> {
        let deadline = Instant::now() + timeout;
        let code = loop {
            if cancelled.load(Ordering::Relaxed) {
                return Err(CoreError::Validation(Self::CANCELLED.into()));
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
        let tokens: OAuthTokens = HttpClient::read_json(HttpClient::check(
            HttpClient::agent()
                .post(&self.client.token_url)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(HttpClient::form(&[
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

    fn answer(&self, stream: TcpStream) -> Option<Result<String>> {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).ok()?;
        let target = line.split_whitespace().nth(1).unwrap_or("");
        let Some(query) = target.strip_prefix("/?") else {
            Self::respond(stream, 404, "Not found.");
            return None;
        };
        let param = |name: &str| {
            query
                .split('&')
                .filter_map(|p| p.split_once('='))
                .find(|(k, _)| *k == name)
                .map(|(_, v)| UrlEncoding::decode(v))
        };
        let result = if param("state").as_deref() != Some(self.state.as_str()) {
            Err(CoreError::Validation(
                "The Google sign-in reply didn't match this request. Try connecting again.".into(),
            ))
        } else if let Some(error) = param("error") {
            Err(CoreError::Validation(if error == "access_denied" {
                Self::CANCELLED.into()
            } else {
                format!("Google sign-in failed: {error}")
            }))
        } else {
            param("code").ok_or_else(|| {
                CoreError::Validation("Google didn't send a sign-in code. Try again.".into())
            })
        };
        match &result {
            Ok(_) => Self::respond(
                stream,
                200,
                "Google Drive is connected. You can close this tab and go back to OpenBill.",
            ),
            Err(e) => Self::respond(stream, 400, &format!("{e} You can close this tab.")),
        }
        Some(result)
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

    fn random_token(bytes: usize) -> Result<String> {
        let mut buf = vec![0u8; bytes];
        getrandom::fill(&mut buf).map_err(|e| CoreError::Crypto(e.to_string()))?;
        Ok(URL_SAFE_NO_PAD.encode(buf))
    }
}
