use rusqlite::Connection;
use rusqlite::types::ValueRef;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

use crate::data::DeviceSettings;
use crate::libraries::{BackupArchive, Result};
use crate::models::{BackupKey, BackupManifest};

pub struct BackupSnapshot {
    db_copy: PathBuf,
    pub manifest: BackupManifest,
    pub content_hash: String,
}

impl BackupSnapshot {
    pub(crate) fn from_copy(db_copy: PathBuf, manifest: BackupManifest) -> Result<Self> {
        let made = (|| -> Result<String> {
            Self::scrub_device_settings(&db_copy)?;
            Self::content_hash(&Connection::open(&db_copy)?)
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

    pub fn seal(&self, key: Option<&BackupKey>) -> Result<Vec<u8>> {
        BackupArchive::seal(&self.manifest, &self.db_copy, key)
    }

    pub fn write(&self, dest: &Path, key: Option<&BackupKey>) -> Result<()> {
        BackupArchive::write_atomic(dest, &self.seal(key)?)
    }

    fn scrub_device_settings(copy: &Path) -> Result<()> {
        let conn = Connection::open(copy)?;
        conn.execute_batch(&format!(
            "PRAGMA journal_mode = DELETE;
             DELETE FROM settings WHERE {};
             VACUUM;",
            DeviceSettings::SQL
        ))?;
        conn.close().map_err(|(_, e)| e)?;
        Ok(())
    }

    fn content_hash(conn: &Connection) -> Result<String> {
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
        Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
}

impl Drop for BackupSnapshot {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.db_copy);
    }
}
