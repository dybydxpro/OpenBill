//! Full backup and restore.
//!
//! A backup is a zip archive containing `manifest.json` and a consistent copy
//! of the SQLite database made with `VACUUM INTO`, minus this device's own
//! settings (see [`db::is_device_setting`]). Restoring replaces the whole
//! database, including the PIN and recovery key that were active when the
//! backup was taken.
//!
//! Once a backup password is set ([`backup_crypto`]), every backup is
//! encrypted: the archive is sealed and the file no longer reads as a zip.
//! [`decrypt_backup`] turns it back into a plain archive for restoring.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;

use crate::backup_crypto::{self, BackupKey};
use crate::db::{self, DEVICE_SETTINGS_SQL, SCHEMA_VERSION, now_string};
use crate::error::{CoreError, Result, invalid};

pub const FILE_EXTENSION: &str = "obbackup";
const MANIFEST: &str = "manifest.json";
const DB_ENTRY: &str = "OpenBill.db";
const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackupManifest {
    pub app: String,
    pub format: u32,
    pub schema_version: i64,
    pub created_at: String,
    pub customers: i64,
    pub orders: i64,
    pub invoices: i64,
    pub templates: i64,
    /// Catalogue items and stock batches (0 in backups made before them).
    #[serde(default)]
    pub items: i64,
    #[serde(default)]
    pub item_batches: i64,
}

/// What a backup file holds, as far as can be told without a password.
#[derive(Debug, Clone, PartialEq)]
pub enum BackupKind {
    Plain(BackupManifest),
    /// Needs its password ([`decrypt_backup`]) before it can be restored.
    Encrypted { created_at: String },
}

fn count(conn: &Connection, table: &str) -> Result<i64> {
    Ok(conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?)
}

fn manifest_for(conn: &Connection) -> Result<BackupManifest> {
    Ok(BackupManifest {
        app: "OpenBill".into(),
        format: FORMAT,
        schema_version: db::schema_version(conn)?,
        created_at: now_string(),
        customers: count(conn, "customers")?,
        orders: count(conn, "orders")?,
        invoices: count(conn, "invoices")?,
        templates: count(conn, "templates")?,
        items: count(conn, "items")?,
        item_batches: count(conn, "item_batches")?,
    })
}

/// Unique scratch file in `dir`.
fn scratch_in(dir: &Path, tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    dir.join(format!(".OpenBill-{tag}-{}-{nanos}.tmp", std::process::id()))
}

/// Unique scratch file next to `near` (same volume, so renames are cheap).
fn scratch_path(near: &Path, tag: &str) -> PathBuf {
    let dir = near
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    scratch_in(&dir, tag)
}

/// Removes this device's own settings (sign-ins, folders) from a database
/// copy, then rebuilds it so no trace of them is left in free pages.
fn scrub_device_settings(copy: &Path) -> Result<()> {
    let conn = Connection::open(copy)?;
    conn.execute_batch(&format!(
        "PRAGMA journal_mode = DELETE;
         DELETE FROM settings WHERE {DEVICE_SETTINGS_SQL};
         VACUUM;"
    ))?;
    conn.close().map_err(|(_, e)| e)?;
    Ok(())
}

/// A consistent copy of the data, ready to be written as a backup. Taking it
/// needs the connection (UI thread); sealing and writing it don't, so that can
/// happen on a worker thread. The copy is deleted when this is dropped.
pub struct Snapshot {
    db_copy: PathBuf,
    pub manifest: BackupManifest,
    /// SHA-256 of the data: equal for two snapshots when nothing changed.
    pub content_hash: String,
}

impl Snapshot {
    /// Copies the database into `scratch_dir`.
    pub fn take(conn: &Connection, scratch_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(scratch_dir)?;
        let manifest = manifest_for(conn)?;
        let db_copy = scratch_in(scratch_dir, "snapshot");
        let made = (|| -> Result<String> {
            conn.execute("VACUUM INTO ?1", [db_copy.to_string_lossy().as_ref()])?;
            scrub_device_settings(&db_copy)?;
            content_hash(&Connection::open(&db_copy)?)
        })();
        match made {
            Ok(content_hash) => Ok(Self {
                db_copy,
                manifest,
                content_hash,
            }),
            Err(e) => {
                let _ = std::fs::remove_file(&db_copy);
                Err(e)
            }
        }
    }

    /// The backup file's bytes: the archive, sealed to `key` when given.
    pub fn seal(&self, key: Option<&BackupKey>) -> Result<Vec<u8>> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(MANIFEST, opts)?;
        zip.write_all(serde_json::to_string_pretty(&self.manifest)?.as_bytes())?;
        zip.start_file(DB_ENTRY, opts)?;
        std::io::copy(&mut File::open(&self.db_copy)?, &mut zip)?;
        let archive = zip.finish()?.into_inner();
        match key {
            Some(key) => backup_crypto::encrypt(&archive, key, &self.manifest.created_at),
            None => Ok(archive),
        }
    }

    /// Seals and writes the backup to `dest`, replacing it only once complete.
    pub fn write(&self, dest: &Path, key: Option<&BackupKey>) -> Result<()> {
        write_atomic(dest, &self.seal(key)?)
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.db_copy);
    }
}

/// Hash of the schema and every row, in a fixed order. The file's own bytes
/// won't do: SQLite's header counters change even when the data doesn't.
fn content_hash(conn: &Connection) -> Result<String> {
    use rusqlite::types::ValueRef;
    let mut h = Sha256::new();
    let mut tables = conn.prepare(
        "SELECT name, sql FROM sqlite_master
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )?;
    let tables: Vec<(String, String)> = tables
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    for (name, sql) in tables {
        h.update(sql.as_bytes());
        let mut rows = conn.prepare(&format!("SELECT * FROM \"{name}\" ORDER BY rowid"))?;
        let cols = rows.column_count();
        let mut rows = rows.query([])?;
        while let Some(row) = rows.next()? {
            for i in 0..cols {
                // A type tag and length before each value keep rows unambiguous.
                match row.get_ref(i)? {
                    ValueRef::Null => h.update([0u8]),
                    ValueRef::Integer(n) => {
                        h.update([1u8]);
                        h.update(n.to_le_bytes());
                    }
                    ValueRef::Real(f) => {
                        h.update([2u8]);
                        h.update(f.to_le_bytes());
                    }
                    ValueRef::Text(b) | ValueRef::Blob(b) => {
                        h.update([3u8]);
                        h.update((b.len() as u64).to_le_bytes());
                        h.update(b);
                    }
                }
            }
        }
    }
    Ok(hex(&h.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Writes `bytes` to `dest` through a scratch file, so a failure never leaves
/// a half-written file under the real name.
pub fn write_atomic(dest: &Path, bytes: &[u8]) -> Result<()> {
    let partial = scratch_path(dest, "partial");
    let result = (|| -> Result<()> {
        let mut file = File::create(&partial)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&partial, dest).or_else(|_| std::fs::copy(&partial, dest).map(|_| ()))?;
        Ok(())
    })();
    let _ = std::fs::remove_file(&partial);
    result
}

/// Writes a backup to `dest`, encrypted when a backup password is set.
pub fn create_backup(conn: &Connection, dest: &Path) -> Result<BackupManifest> {
    let scratch = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    let snapshot = Snapshot::take(conn, &scratch)?;
    let key = backup_crypto::get_key(conn)?;
    snapshot.write(dest, key.as_ref())?;
    Ok(snapshot.manifest.clone())
}

/// Tells a plain backup (with its manifest) from an encrypted one.
pub fn read_kind(path: &Path) -> Result<BackupKind> {
    let mut start = [0u8; 8];
    let n = File::open(path)?.read(&mut start)?;
    if backup_crypto::is_encrypted(&start[..n]) {
        let bytes = std::fs::read(path)?;
        return Ok(BackupKind::Encrypted {
            created_at: backup_crypto::created_at(&bytes)?,
        });
    }
    inspect_backup(path).map(BackupKind::Plain)
}

/// Decrypts an encrypted backup into a plain one at `out`, ready for
/// [`crate::App::restore_backup`]. Nothing is written if the password is
/// wrong or the file is damaged.
pub fn decrypt_backup(path: &Path, password: &str, out: &Path) -> Result<BackupManifest> {
    let plain = backup_crypto::decrypt(&std::fs::read(path)?, password)?;
    write_atomic(out, &plain)?;
    inspect_backup(out).inspect_err(|_| {
        let _ = std::fs::remove_file(out);
    })
}

/// Reads and checks a backup's manifest without changing anything.
pub fn inspect_backup(path: &Path) -> Result<BackupManifest> {
    let mut start = [0u8; 8];
    let n = File::open(path)?.read(&mut start)?;
    if backup_crypto::is_encrypted(&start[..n]) {
        return invalid("This backup is encrypted. Enter its backup password to open it.");
    }
    let mut zip = zip::ZipArchive::new(File::open(path)?)
        .map_err(|_| CoreError::Validation("That file is not an OpenBill backup.".into()))?;
    let mut text = String::new();
    zip.by_name(MANIFEST)
        .map_err(|_| CoreError::Validation("That file is not an OpenBill backup.".into()))?
        .read_to_string(&mut text)?;
    let manifest: BackupManifest = serde_json::from_str(&text)?;
    if manifest.app != "OpenBill" || manifest.format > FORMAT {
        return invalid("This backup was made by a newer or different app.");
    }
    if manifest.schema_version > SCHEMA_VERSION {
        return invalid(
            "This backup was made by a newer version of OpenBill. Update the app first.",
        );
    }
    Ok(manifest)
}

/// Extracts the database from a backup into `out` and verifies it.
pub(crate) fn extract_verified_db(backup: &Path, out: &Path) -> Result<BackupManifest> {
    let manifest = inspect_backup(backup)?;
    let mut zip = zip::ZipArchive::new(File::open(backup)?)?;
    {
        let mut entry = zip
            .by_name(DB_ENTRY)
            .map_err(|_| CoreError::Validation("The backup is missing its database.".into()))?;
        let mut file = File::create(out)?;
        std::io::copy(&mut entry, &mut file)?;
        file.sync_all()?;
    }
    let check = (|| -> Result<()> {
        let conn = Connection::open(out)?;
        let ok: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if ok != "ok" {
            return invalid("The backup's database is damaged and can't be restored.");
        }
        let has_auth: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='settings')",
            [],
            |r| r.get(0),
        )?;
        if !has_auth {
            return invalid("The backup's database is not an OpenBill database.");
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
