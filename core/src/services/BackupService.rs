use rusqlite::Connection;
use std::path::Path;

use crate::data::{DbContext, Migrations};
use crate::libraries::{BackupArchive, BackupSnapshot, Clock, CoreError, Result};
use crate::models::{BackupKind, BackupManifest};
use crate::repositories::{BackupKeyRepository, BackupRepository, SettingRepository};

pub struct BackupService<'a> {
    conn: &'a Connection,
}

impl<'a> BackupService<'a> {
    pub const FILE_EXTENSION: &'static str = BackupArchive::FILE_EXTENSION;

    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn snapshot(&self, scratch_dir: &Path) -> Result<BackupSnapshot> {
        std::fs::create_dir_all(scratch_dir)?;
        let manifest = self.manifest()?;
        let db_copy = BackupArchive::scratch_in(scratch_dir, "snapshot");
        if let Err(e) = BackupRepository::new(self.conn).vacuum_into(&db_copy) {
            let _ = std::fs::remove_file(&db_copy);
            return Err(e);
        }
        BackupSnapshot::from_copy(db_copy, manifest)
    }

    pub fn create_backup(&self, dest: &Path) -> Result<BackupManifest> {
        let snapshot = self.snapshot(&BackupArchive::folder_of(dest))?;
        let key = BackupKeyRepository::new(self.conn).get()?;
        snapshot.write(dest, key.as_ref())?;
        Ok(snapshot.manifest.clone())
    }

    pub fn restore(db: &mut DbContext, backup_file: &Path) -> Result<BackupManifest> {
        let db_path = db
            .db_path()
            .map(Path::to_path_buf)
            .ok_or_else(|| CoreError::Validation("Restore needs an on-disk database.".into()))?;
        let staged = db_path.with_extension("db.restore-staging");
        let manifest = BackupArchive::extract_verified_db(backup_file, &staged)?;
        let device_settings = SettingRepository::new(db.conn()).device_settings()?;
        let swapped = db.replace_file(&staged)?;
        SettingRepository::new(db.conn()).replace_device_settings(&device_settings)?;
        swapped.map(|_| manifest)
    }

    pub fn read_kind(path: &Path) -> Result<BackupKind> {
        BackupArchive::read_kind(path)
    }

    pub fn decrypt_backup(path: &Path, password: &str, out: &Path) -> Result<BackupManifest> {
        BackupArchive::decrypt(path, password, out)
    }

    pub fn inspect_backup(path: &Path) -> Result<BackupManifest> {
        BackupArchive::inspect(path)
    }

    pub fn write_atomic(dest: &Path, bytes: &[u8]) -> Result<()> {
        BackupArchive::write_atomic(dest, bytes)
    }

    fn manifest(&self) -> Result<BackupManifest> {
        let backups = BackupRepository::new(self.conn);
        Ok(BackupManifest {
            app: "OpenBill".into(),
            format: BackupArchive::FORMAT,
            schema_version: Migrations::schema_version(self.conn)?,
            created_at: Clock::now_string(),
            customers: backups.count("customers")?,
            orders: backups.count("orders")?,
            invoices: backups.count("invoices")?,
            templates: backups.count("templates")?,
            items: backups.count("items")?,
            item_batches: backups.count("item_batches")?,
        })
    }
}
