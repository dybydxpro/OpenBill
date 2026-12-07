use serde_json::json;
use ureq::Agent;

use crate::dto::{DriveFileListResponse, DriveFileResponse};
use crate::libraries::{BackupRotation, CoreError, HttpClient, Result};
use crate::models::DriveFile;

pub struct DriveClient {
    token: String,
    api: String,
    upload_base: String,
    revoke_base: String,
    agent: Agent,
}

impl DriveClient {
    pub const SCOPE: &'static str = "https://www.googleapis.com/auth/drive.file";
    pub const FOLDER_NAME: &'static str = "OpenBill Backups";
    const FOLDER_MIME: &'static str = "application/vnd.google-apps.folder";
    const FILE_FIELDS: &'static str = "id,name,size,createdTime";

    pub fn new(access_token: &str) -> Self {
        let base = "https://www.googleapis.com";
        let mut drive = Self::with_base(access_token, base, base);
        drive.revoke_base = "https://oauth2.googleapis.com".into();
        drive
    }

    pub fn with_base(access_token: &str, api: &str, upload_base: &str) -> Self {
        Self {
            token: access_token.into(),
            api: api.trim_end_matches('/').into(),
            upload_base: upload_base.trim_end_matches('/').into(),
            revoke_base: api.trim_end_matches('/').into(),
            agent: HttpClient::agent(),
        }
    }

    pub fn revoke(&self) -> Result<()> {
        HttpClient::check(
            self.agent
                .post(format!("{}/revoke", self.revoke_base))
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(HttpClient::form(&[("token", self.token.as_str())])),
        )?;
        Ok(())
    }

    pub fn account_email(&self) -> Result<String> {
        let v: serde_json::Value = HttpClient::read_json(HttpClient::check(
            self.agent
                .get(format!("{}/drive/v3/about", self.api))
                .query("fields", "user(emailAddress)")
                .header("Authorization", self.bearer())
                .call(),
        )?)?;
        Ok(v["user"]["emailAddress"]
            .as_str()
            .unwrap_or_default()
            .to_string())
    }

    pub fn backup_folder(&self) -> Result<String> {
        let q = format!(
            "name = {} and mimeType = {} and trashed = false",
            Self::quoted(Self::FOLDER_NAME),
            Self::quoted(Self::FOLDER_MIME)
        );
        if let Some(folder) = self.search(&q, "id,name")?.into_iter().next() {
            return Ok(folder.id);
        }
        let created: DriveFileResponse = HttpClient::read_json(HttpClient::check(
            self.agent
                .post(format!("{}/drive/v3/files", self.api))
                .query("fields", "id,name")
                .header("Authorization", self.bearer())
                .header("Content-Type", "application/json")
                .send(
                    json!({ "name": Self::FOLDER_NAME, "mimeType": Self::FOLDER_MIME }).to_string(),
                ),
        )?)?;
        Ok(created.id)
    }

    pub fn list_backups(&self, folder: &str) -> Result<Vec<DriveFile>> {
        let q = format!("{} in parents and trashed = false", Self::quoted(folder));
        let mut files: Vec<DriveFile> = self
            .search(&q, Self::FILE_FIELDS)?
            .into_iter()
            .filter(|f| f.name.ends_with(".obbackup"))
            .collect();
        files.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(files)
    }

    pub fn upload(&self, folder: &str, name: &str, bytes: &[u8]) -> Result<DriveFile> {
        let start = HttpClient::check(
            self.agent
                .post(format!("{}/upload/drive/v3/files", self.upload_base))
                .query("uploadType", "resumable")
                .query("fields", Self::FILE_FIELDS)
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
        let file: DriveFileResponse = HttpClient::read_json(HttpClient::check(
            self.agent
                .put(&session)
                .header("Content-Type", "application/octet-stream")
                .send(bytes),
        )?)?;
        Ok(DriveFile::from_response(file))
    }

    pub fn download(&self, file_id: &str) -> Result<Vec<u8>> {
        HttpClient::read_bytes(HttpClient::check(
            self.agent
                .get(format!("{}/drive/v3/files/{file_id}?alt=media", self.api))
                .header("Authorization", self.bearer())
                .call(),
        )?)
    }

    pub fn delete(&self, file_id: &str) -> Result<()> {
        HttpClient::check(
            self.agent
                .delete(format!("{}/drive/v3/files/{file_id}", self.api))
                .header("Authorization", self.bearer())
                .call(),
        )?;
        Ok(())
    }

    pub fn prune(&self, folder: &str, keep: u32) -> Result<usize> {
        let files = self.list_backups(folder)?;
        let names: Vec<String> = files.iter().map(|f| f.name.clone()).collect();
        let gone = BackupRotation::to_prune(&names, keep);
        for name in &gone {
            if let Some(f) = files.iter().find(|f| &f.name == name) {
                self.delete(&f.id)?;
            }
        }
        Ok(gone.len())
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.token)
    }

    fn search(&self, q: &str, fields: &str) -> Result<Vec<DriveFile>> {
        let list: DriveFileListResponse = HttpClient::read_json(HttpClient::check(
            self.agent
                .get(format!("{}/drive/v3/files", self.api))
                .query("q", q)
                .query("fields", format!("files({fields})"))
                .query("pageSize", "1000")
                .query("spaces", "drive")
                .header("Authorization", self.bearer())
                .call(),
        )?)?;
        Ok(list
            .files
            .into_iter()
            .map(DriveFile::from_response)
            .collect())
    }

    fn quoted(s: &str) -> String {
        format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}
