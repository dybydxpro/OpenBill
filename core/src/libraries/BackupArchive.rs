use rusqlite::Connection;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;

use crate::data::Migrations;
use crate::libraries::{BackupCipher, CoreError, Result};
use crate::models::{BackupKey, BackupKind, BackupManifest};

pub struct BackupArchive;

impl BackupArchive {
    pub const FILE_EXTENSION: &'static str = "obbackup";
    pub(crate) const FORMAT: u32 = 1;
    const MANIFEST: &'static str = "manifest.json";
    const DB_ENTRY: &'static str = "OpenBill.db";

    pub(crate) fn scratch_in(dir: &Path, tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        dir.join(format!(
            ".OpenBill-{tag}-{}-{nanos}.tmp",
            std::process::id()
        ))
    }

    pub(crate) fn scratch_path(near: &Path, tag: &str) -> PathBuf {
        Self::scratch_in(&Self::folder_of(near), tag)
    }

    pub(crate) fn folder_of(path: &Path) -> PathBuf {
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir)
    }

    pub(crate) fn seal(
        manifest: &BackupManifest,
        db_copy: &Path,
        key: Option<&BackupKey>,
    ) -> Result<Vec<u8>> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(Self::MANIFEST, opts)?;
        zip.write_all(serde_json::to_string_pretty(manifest)?.as_bytes())?;
        zip.start_file(Self::DB_ENTRY, opts)?;
        std::io::copy(&mut File::open(db_copy)?, &mut zip)?;
        let archive = zip.finish()?.into_inner();
        match key {
            Some(key) => BackupCipher::encrypt(&archive, key, &manifest.created_at),
            None => Ok(archive),
        }
    }

    pub fn write_atomic(dest: &Path, bytes: &[u8]) -> Result<()> {
        let partial = Self::scratch_path(dest, "partial");
        let result = (|| -> Result<()> {
            let mut file = File::create(&partial)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&partial, dest)
                .or_else(|_| std::fs::copy(&partial, dest).map(|_| ()))?;
            Ok(())
        })();
        let _ = std::fs::remove_file(&partial);
        result
    }

    pub fn read_kind(path: &Path) -> Result<BackupKind> {
        let mut start = [0u8; 8];
        let n = File::open(path)?.read(&mut start)?;
        if BackupCipher::is_encrypted(&start[..n]) {
            let bytes = std::fs::read(path)?;
            return Ok(BackupKind::Encrypted {
                created_at: BackupCipher::created_at(&bytes)?,
            });
        }
        Self::inspect(path).map(BackupKind::Plain)
    }

    pub fn decrypt(path: &Path, password: &str, out: &Path) -> Result<BackupManifest> {
        let plain = BackupCipher::decrypt(&std::fs::read(path)?, password)?;
        Self::write_atomic(out, &plain)?;
        Self::inspect(out).inspect_err(|_| {
            let _ = std::fs::remove_file(out);
        })
    }

    pub fn inspect(path: &Path) -> Result<BackupManifest> {
        let mut start = [0u8; 8];
        let n = File::open(path)?.read(&mut start)?;
        if BackupCipher::is_encrypted(&start[..n]) {
            return CoreError::invalid(
                "This backup is encrypted. Enter its backup password to open it.",
            );
        }
        let mut zip = zip::ZipArchive::new(File::open(path)?)
            .map_err(|_| CoreError::Validation("That file is not an OpenBill backup.".into()))?;
        let mut text = String::new();
        zip.by_name(Self::MANIFEST)
            .map_err(|_| CoreError::Validation("That file is not an OpenBill backup.".into()))?
            .read_to_string(&mut text)?;
        let manifest: BackupManifest = serde_json::from_str(&text)?;
        if manifest.app != "OpenBill" || manifest.format > Self::FORMAT {
            return CoreError::invalid("This backup was made by a newer or different app.");
        }
        if manifest.schema_version > Migrations::SCHEMA_VERSION {
            return CoreError::invalid(
                "This backup was made by a newer version of OpenBill. Update the app first.",
            );
        }
        Ok(manifest)
    }

    pub(crate) fn extract_verified_db(backup: &Path, out: &Path) -> Result<BackupManifest> {
        let manifest = Self::inspect(backup)?;
        let mut zip = zip::ZipArchive::new(File::open(backup)?)?;
        {
            let mut entry = zip
                .by_name(Self::DB_ENTRY)
                .map_err(|_| CoreError::Validation("The backup is missing its database.".into()))?;
            let mut file = File::create(out)?;
            std::io::copy(&mut entry, &mut file)?;
            file.sync_all()?;
        }
        let check = (|| -> Result<()> {
            let conn = Connection::open(out)?;
            let ok: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
            if ok != "ok" {
                return CoreError::invalid(
                    "The backup's database is damaged and can't be restored.",
                );
            }
            let has_settings: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='settings')",
                [],
                |r| r.get(0),
            )?;
            if !has_settings {
                return CoreError::invalid("The backup's database is not an OpenBill database.");
            }
            Ok(())
        })();
        if let Err(e) = check {
            let _ = std::fs::remove_file(out);
            return Err(match e {
                CoreError::Db(_) => CoreError::Validation(
                    "The backup's database is damaged and can't be restored.".into(),
                ),
                other => other,
            });
        }
        Ok(manifest)
    }
}
