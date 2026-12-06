//! Backups on the user's own Google Drive.
//!
//! The app asks only for the `drive.file` permission: it can see the files
//! and folder it created, nothing else in the user's Drive. Backups go into a
//! visible "OpenBill Backups" folder, so the user can also find, download or
//! delete them on the Drive website. They are uploaded already encrypted.
//!
//! Every call needs an access token: from [`crate::google_auth`] on desktop,
//! from the system on Android.

use serde::Deserialize;
use serde_json::json;
use ureq::Agent;

use crate::backup_schedule;
use crate::error::{CoreError, Result};
use crate::http;

/// Only files this app created.
pub const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
pub const FOLDER_NAME: &str = "OpenBill Backups";
const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
const FILE_FIELDS: &str = "id,name,size,createdTime";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveFile {
    pub id: String,
    pub name: String,
    pub size: u64,
    /// RFC 3339, as Drive reports it.
    pub created_time: String,
}

#[derive(Deserialize)]
struct RawFile {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: Option<String>,
    #[serde(default, rename = "createdTime")]
    created_time: String,
}

impl From<RawFile> for DriveFile {
    fn from(f: RawFile) -> Self {
        Self {
            id: f.id,
            name: f.name,
            size: f.size.and_then(|s| s.parse().ok()).unwrap_or(0),
            created_time: f.created_time,
        }
    }
}

#[derive(Deserialize)]
struct FileList {
    #[serde(default)]
    files: Vec<RawFile>,
}

pub struct Drive {
    token: String,
    api: String,
    upload_base: String,
    revoke_base: String,
    agent: Agent,
}

/// Quotes a value for a Drive search query.
fn quoted(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

impl Drive {
    pub fn new(access_token: &str) -> Self {
        let base = "https://www.googleapis.com";
        let mut drive = Self::with_base(access_token, base, base);
        drive.revoke_base = "https://oauth2.googleapis.com".into();
        drive
    }

    /// Talks to other servers (tests).
    pub fn with_base(access_token: &str, api: &str, upload_base: &str) -> Self {
        Self {
            token: access_token.into(),
            api: api.trim_end_matches('/').into(),
            upload_base: upload_base.trim_end_matches('/').into(),
            revoke_base: api.trim_end_matches('/').into(),
            agent: http::agent(),
        }
    }

    /// Withdraws this app's access to the account (disconnecting).
    pub fn revoke(&self) -> Result<()> {
        http::check(
            self.agent
                .post(format!("{}/revoke", self.revoke_base))
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(http::form(&[("token", self.token.as_str())])),
        )?;
        Ok(())
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.token)
    }

    /// The signed-in account's email address, to show who is connected.
    pub fn account_email(&self) -> Result<String> {
        let v: serde_json::Value = http::read_json(http::check(
            self.agent
                .get(format!("{}/drive/v3/about", self.api))
                .query("fields", "user(emailAddress)")
                .header("Authorization", self.bearer())
                .call(),
        )?)?;
        Ok(v["user"]["emailAddress"].as_str().unwrap_or_default().to_string())
    }

    fn search(&self, q: &str, fields: &str) -> Result<Vec<DriveFile>> {
        let list: FileList = http::read_json(http::check(
            self.agent
                .get(format!("{}/drive/v3/files", self.api))
                .query("q", q)
                .query("fields", format!("files({fields})"))
                .query("pageSize", "1000")
                .query("spaces", "drive")
                .header("Authorization", self.bearer())
                .call(),
        )?)?;
        Ok(list.files.into_iter().map(DriveFile::from).collect())
    }

    /// The id of the "OpenBill Backups" folder, created the first time.
    pub fn backup_folder(&self) -> Result<String> {
        let q = format!(
            "name = {} and mimeType = {} and trashed = false",
            quoted(FOLDER_NAME),
            quoted(FOLDER_MIME)
        );
        if let Some(folder) = self.search(&q, "id,name")?.into_iter().next() {
            return Ok(folder.id);
        }
        let created: RawFile = http::read_json(http::check(
            self.agent
                .post(format!("{}/drive/v3/files", self.api))
                .query("fields", "id,name")
                .header("Authorization", self.bearer())
                .header("Content-Type", "application/json")
                .send(json!({ "name": FOLDER_NAME, "mimeType": FOLDER_MIME }).to_string()),
        )?)?;
        Ok(created.id)
    }

    /// Backups in `folder`, newest name first.
    pub fn list_backups(&self, folder: &str) -> Result<Vec<DriveFile>> {
        let q = format!("{} in parents and trashed = false", quoted(folder));
        let mut files: Vec<DriveFile> = self
            .search(&q, FILE_FIELDS)?
            .into_iter()
            .filter(|f| f.name.ends_with(".obbackup"))
            .collect();
        files.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(files)
    }

    /// Uploads `bytes` as `name` into `folder`. Uses a resumable session,
    /// which has no size limit (simple uploads stop at 5 MB).
    pub fn upload(&self, folder: &str, name: &str, bytes: &[u8]) -> Result<DriveFile> {
        let start = http::check(
            self.agent
                .post(format!("{}/upload/drive/v3/files", self.upload_base))
                .query("uploadType", "resumable")
                .query("fields", FILE_FIELDS)
                .header("Authorization", self.bearer())
                .header("Content-Type", "application/json; charset=UTF-8")
                .header("X-Upload-Content-Type", "application/octet-stream")
                .header("X-Upload-Content-Length", bytes.len().to_string())
                .send(json!({ "name": name, "parents": [folder] }).to_string()),
        )?;
        let session = start
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| CoreError::Network("Google Drive didn't start the upload.".into()))?
            .to_string();
        let file: RawFile = http::read_json(http::check(
            self.agent
                .put(&session)
                .header("Content-Type", "application/octet-stream")
                .send(bytes),
        )?)?;
        Ok(file.into())
    }

    pub fn download(&self, file_id: &str) -> Result<Vec<u8>> {
        http::read_bytes(http::check(
            self.agent
                .get(format!("{}/drive/v3/files/{file_id}?alt=media", self.api))
                .header("Authorization", self.bearer())
                .call(),
        )?)
    }

    pub fn delete(&self, file_id: &str) -> Result<()> {
        http::check(
            self.agent
                .delete(format!("{}/drive/v3/files/{file_id}", self.api))
                .header("Authorization", self.bearer())
                .call(),
        )?;
        Ok(())
    }

    /// Deletes automatic backups in `folder` beyond the newest `keep`.
    /// Backups saved by hand are never touched.
    pub fn prune(&self, folder: &str, keep: u32) -> Result<usize> {
        let files = self.list_backups(folder)?;
        let names: Vec<String> = files.iter().map(|f| f.name.clone()).collect();
        let gone = backup_schedule::to_prune(&names, keep);
        for name in &gone {
            if let Some(f) = files.iter().find(|f| &f.name == name) {
                self.delete(&f.id)?;
            }
        }
        Ok(gone.len())
    }
}
