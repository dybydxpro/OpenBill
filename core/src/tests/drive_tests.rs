use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::libraries::{DriveClient, GoogleSignIn, OAuthClient, UrlEncoding};

#[derive(Debug, Clone)]
struct Seen {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
    fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }
}

struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

fn reply(status: u16, body: &str) -> Reply {
    Reply {
        status,
        headers: vec![("Content-Type".into(), "application/json".into())],
        body: body.into(),
    }
}

struct Fake {
    base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Fake {
    fn start(replies: impl FnOnce(&str) -> Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let replies = replies(&base);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let thread = std::thread::spawn(move || {
            for r in replies {
                let (stream, _) = listener.accept().unwrap();
                let request = read_request(&stream);
                log.lock().unwrap().push(request);
                write_reply(stream, &r);
            }
        });
        Self {
            base,
            seen,
            thread: Some(thread),
        }
    }

    fn seen(mut self) -> Vec<Seen> {
        self.thread.take().unwrap().join().unwrap();
        self.seen.lock().unwrap().clone()
    }
}

fn read_request(stream: &TcpStream) -> Seen {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let target = parts.next().unwrap_or_default().to_string();
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        reader.read_line(&mut h).unwrap();
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let len = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0usize);
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).unwrap();
    Seen {
        method,
        target,
        headers,
        body,
    }
}

fn write_reply(mut stream: TcpStream, r: &Reply) {
    let mut out = format!("HTTP/1.1 {} X\r\n", r.status);
    for (k, v) in &r.headers {
        out.push_str(&format!("{k}: {v}\r\n"));
    }
    out.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n{}",
        r.body.len(),
        r.body
    ));
    stream.write_all(out.as_bytes()).unwrap();
}

fn client(base: &str) -> OAuthClient {
    OAuthClient {
        client_id: "cid.apps.googleusercontent.com".into(),
        client_secret: "csecret".into(),
        auth_url: format!("{base}/auth"),
        token_url: format!("{base}/token"),
        revoke_url: format!("{base}/revoke"),
    }
}

fn query_param(url: &str, name: &str) -> String {
    let query = url.split_once('?').map(|(_, q)| q).unwrap_or(url);
    query
        .split('&')
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| UrlEncoding::decode(v))
        .unwrap_or_default()
}

#[test]
fn pkce_challenge_matches_rfc_7636() {
    assert_eq!(
        OAuthClient::pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

fn browser_redirect(url: &str, query: &str) -> String {
    let redirect = query_param(url, "redirect_uri");
    let addr = redirect.trim_start_matches("http://").trim_end_matches('/');
    let mut s = TcpStream::connect(addr).unwrap();
    write!(s, "GET /?{query} HTTP/1.1\r\nHost: {addr}\r\n\r\n").unwrap();
    let mut page = String::new();
    s.read_to_string(&mut page).unwrap();
    page
}

#[test]
fn sign_in_exchanges_the_code_from_the_browser() {
    let fake = Fake::start(|_| {
        vec![reply(
            200,
            r#"{"access_token":"at-1","expires_in":3599,"refresh_token":"rt-1","token_type":"Bearer"}"#,
        )]
    });
    let c = client(&fake.base);
    let sign_in = GoogleSignIn::start(&c).unwrap();
    let url = sign_in.url().to_string();
    assert!(url.starts_with(&c.auth_url));
    assert_eq!(query_param(&url, "scope"), DriveClient::SCOPE);
    assert_eq!(query_param(&url, "code_challenge_method"), "S256");
    assert_eq!(query_param(&url, "access_type"), "offline");
    assert!(query_param(&url, "redirect_uri").starts_with("http://127.0.0.1:"));

    let state = query_param(&url, "state");
    let browser = std::thread::spawn(move || {
        browser_redirect(&url, &format!("state={state}&code=4%2Fabc&scope=x"))
    });
    let tokens = sign_in
        .finish(Duration::from_secs(10), &AtomicBool::new(false))
        .unwrap();
    assert!(
        browser.join().unwrap().contains("OpenBill"),
        "browser gets a page"
    );
    assert_eq!(tokens.access_token, "at-1");
    assert_eq!(tokens.refresh_token.as_deref(), Some("rt-1"));

    let seen = fake.seen();
    let form = seen[0].body_text();
    assert_eq!(seen[0].method, "POST");
    assert!(form.contains("grant_type=authorization_code"), "{form}");
    assert!(form.contains("code=4%2Fabc"), "{form}");
    assert!(form.contains("code_verifier="), "{form}");
}

#[test]
fn sign_in_refuses_a_redirect_with_the_wrong_state() {
    let c = client("http://127.0.0.1:9");
    let sign_in = GoogleSignIn::start(&c).unwrap();
    let url = sign_in.url().to_string();
    let browser = std::thread::spawn(move || browser_redirect(&url, "state=forged&code=x"));
    let err = sign_in
        .finish(Duration::from_secs(10), &AtomicBool::new(false))
        .unwrap_err();
    browser.join().unwrap();
    assert!(err.to_string().contains("sign-in"), "{err}");
}

#[test]
fn sign_in_reports_when_access_is_denied() {
    let c = client("http://127.0.0.1:9");
    let sign_in = GoogleSignIn::start(&c).unwrap();
    let url = sign_in.url().to_string();
    let state = query_param(&url, "state");
    let browser = std::thread::spawn(move || {
        browser_redirect(&url, &format!("state={state}&error=access_denied"))
    });
    let err = sign_in
        .finish(Duration::from_secs(10), &AtomicBool::new(false))
        .unwrap_err();
    browser.join().unwrap();
    assert!(err.to_string().contains("cancelled"), "{err}");
}

#[test]
fn sign_in_stops_when_cancelled() {
    let sign_in = GoogleSignIn::start(&client("http://127.0.0.1:9")).unwrap();
    let started = std::time::Instant::now();
    let err = sign_in
        .finish(Duration::from_secs(30), &AtomicBool::new(true))
        .unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(err.to_string().contains("cancelled"), "{err}");
}

#[test]
fn refresh_gets_a_new_access_token() {
    let fake = Fake::start(|_| vec![reply(200, r#"{"access_token":"at-2","expires_in":3599}"#)]);
    let tokens = client(&fake.base).refresh("rt-1").unwrap();
    assert_eq!(tokens.access_token, "at-2");
    assert_eq!(tokens.refresh_token, None);
    let form = fake.seen()[0].body_text();
    assert!(
        form.contains("grant_type=refresh_token") && form.contains("refresh_token=rt-1"),
        "{form}"
    );
}

#[test]
fn drive_creates_the_backup_folder_once() {
    let fake = Fake::start(|_| {
        vec![
            reply(200, r#"{"files":[]}"#),
            reply(200, r#"{"id":"F1","name":"OpenBill Backups"}"#),
        ]
    });
    let drive = DriveClient::with_base("tok", &fake.base, &fake.base);
    assert_eq!(drive.backup_folder().unwrap(), "F1");
    let seen = fake.seen();
    assert_eq!(seen[0].method, "GET");
    let q = query_param(&seen[0].target, "q");
    assert!(
        q.contains("name = 'OpenBill Backups'") && q.contains("trashed = false"),
        "{q}"
    );
    assert_eq!(seen[0].header("authorization"), Some("Bearer tok"));
    assert_eq!(seen[1].method, "POST");
    assert!(
        seen[1]
            .body_text()
            .contains("application/vnd.google-apps.folder")
    );
}

#[test]
fn drive_uploads_through_a_resumable_session() {
    let fake = Fake::start(|base| {
        vec![
            Reply {
                status: 200,
                headers: vec![("Location".into(), format!("{base}/session/1"))],
                body: String::new(),
            },
            reply(
                200,
                r#"{"id":"B1","name":"OpenBill-auto-x.obbackup","size":"5","createdTime":"2026-12-07T10:00:00.000Z"}"#,
            ),
        ]
    });
    let drive = DriveClient::with_base("tok", &fake.base, &fake.base);
    let file = drive
        .upload("F1", "OpenBill-auto-x.obbackup", b"hello")
        .unwrap();
    assert_eq!((file.id.as_str(), file.size), ("B1", 5));
    let seen = fake.seen();
    assert_eq!(seen[0].method, "POST");
    assert!(seen[0].target.contains("uploadType=resumable"));
    assert!(
        seen[0].body_text().contains(r#""parents":["F1"]"#),
        "{}",
        seen[0].body_text()
    );
    assert_eq!(seen[1].method, "PUT");
    assert_eq!(seen[1].target, "/session/1");
    assert_eq!(seen[1].body, b"hello");
}

#[test]
fn drive_prunes_old_automatic_backups() {
    let fake = Fake::start(|_| {
        vec![
            reply(
                200,
                r#"{"files":[
                {"id":"a","name":"OpenBill-auto-2026-03-01_100000.obbackup","size":"1","createdTime":"t"},
                {"id":"c","name":"OpenBill-auto-2026-03-03_100000.obbackup","size":"1","createdTime":"t"},
                {"id":"m","name":"OpenBill-backup-2026-01-01.obbackup","size":"1","createdTime":"t"},
                {"id":"b","name":"OpenBill-auto-2026-03-02_100000.obbackup","size":"1","createdTime":"t"}
            ]}"#,
            ),
            reply(204, ""),
            reply(204, ""),
        ]
    });
    let drive = DriveClient::with_base("tok", &fake.base, &fake.base);
    assert_eq!(drive.prune("F1", 1).unwrap(), 2);
    let seen = fake.seen();
    let deleted: Vec<&str> = seen[1..].iter().map(|s| s.target.as_str()).collect();
    assert_eq!(deleted, ["/drive/v3/files/b", "/drive/v3/files/a"]);
    assert!(seen[1..].iter().all(|s| s.method == "DELETE"));
}

#[test]
fn drive_asks_to_reconnect_when_access_was_revoked() {
    let fake = Fake::start(|_| {
        vec![reply(
            401,
            r#"{"error":{"code":401,"message":"Invalid Credentials"}}"#,
        )]
    });
    let drive = DriveClient::with_base("tok", &fake.base, &fake.base);
    let err = drive.list_backups("F1").unwrap_err();
    assert!(
        err.to_string().contains("Connect Google Drive again"),
        "{err}"
    );
    fake.seen();
}

#[test]
fn drive_downloads_a_backup() {
    let fake = Fake::start(|_| vec![reply(200, "sealed-bytes")]);
    let drive = DriveClient::with_base("tok", &fake.base, &fake.base);
    assert_eq!(drive.download("B1").unwrap(), b"sealed-bytes");
    let seen = fake.seen();
    assert_eq!(seen[0].target, "/drive/v3/files/B1?alt=media");
}

#[test]
fn drive_revokes_its_own_access() {
    let fake = Fake::start(|_| vec![reply(200, "{}")]);
    let drive = DriveClient::with_base("tok", &fake.base, &fake.base);
    drive.revoke().unwrap();
    let seen = fake.seen();
    assert_eq!(
        (seen[0].method.as_str(), seen[0].target.as_str()),
        ("POST", "/revoke")
    );
    assert_eq!(seen[0].body_text(), "token=tok");
}
