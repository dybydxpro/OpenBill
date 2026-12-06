//! OpenBill core: all business logic, independent of any UI toolkit or
//! platform. Front-ends (desktop, mobile) hold an [`App`] and call the module
//! functions with [`App::conn`].

pub mod auth_service;
pub mod backup_crypto;
pub mod backup_schedule;
pub mod backup_service;
pub mod customer_service;
pub mod db;
pub mod error;
pub mod google_auth;
pub mod google_drive;
mod http;
pub mod invoice_service;
pub mod item_service;
pub mod logo_service;
pub mod money;
pub mod order_service;
pub mod pdf_service;
pub mod report_service;
pub mod template_service;

pub use error::{CoreError, FieldError, FieldErrors, Result};
pub use rusqlite;

use rusqlite::Connection;
use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "OpenBill";
pub const DB_FILE: &str = "OpenBill.db";

pub fn app_name() -> &'static str {
    APP_NAME
}

pub struct App {
    conn: Connection,
    db_path: Option<PathBuf>,
}

impl App {
    /// Opens (creating if needed) the database in `data_dir`.
    pub fn open(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        let db_path = data_dir.join(DB_FILE);
        let conn = db::open(&db_path)?;
        template_service::default_id(&conn)?;
        Ok(Self {
            conn,
            db_path: Some(db_path),
        })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = db::open_in_memory()?;
        template_service::default_id(&conn)?;
        Ok(Self {
            conn,
            db_path: None,
        })
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn db_path(&self) -> Option<&Path> {
        self.db_path.as_deref()
    }

    /// Replaces all data with the contents of a backup archive.
    ///
    /// The current database is kept next to the live one as
    /// `OpenBill.db.before-restore` until the next restore. Afterwards the
    /// user must sign in with the PIN that belongs to the backup.
    pub fn restore_backup(&mut self, backup_file: &Path) -> Result<backup_service::BackupManifest> {
        let db_path = self
            .db_path
            .clone()
            .ok_or_else(|| CoreError::Validation("Restore needs an on-disk database.".into()))?;
        let staged = db_path.with_extension("db.restore-staging");
        let manifest = backup_service::extract_verified_db(backup_file, &staged)?;
        let device_settings = device_settings(&self.conn)?;

        // Close the live connection so SQLite checkpoints and releases the WAL.
        let old = std::mem::replace(&mut self.conn, db::open_in_memory()?);
        if let Err((conn, e)) = old.close() {
            self.conn = conn;
            let _ = std::fs::remove_file(&staged);
            return Err(e.into());
        }

        let swap = (|| -> Result<()> {
            let safety = db_path.with_extension("db.before-restore");
            if db_path.exists() {
                std::fs::copy(&db_path, &safety)?;
            }
            for suffix in ["-wal", "-shm"] {
                let side = PathBuf::from(format!("{}{suffix}", db_path.display()));
                if side.exists() {
                    std::fs::remove_file(side)?;
                }
            }
            std::fs::copy(&staged, &db_path)?;
            Ok(())
        })();
        let _ = std::fs::remove_file(&staged);

        // Reopen whatever is now on disk (restored, or the original on failure)
        // and bring its schema up to date.
        self.conn = db::open(&db_path)?;
        template_service::default_id(&self.conn)?;
        // This device's sign-ins, folders and schedule stay as they were.
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(&format!("DELETE FROM settings WHERE {}", db::DEVICE_SETTINGS_SQL), [])?;
        for (key, value) in &device_settings {
            db::set_setting(&tx, key, value)?;
        }
        tx.commit()?;
        swap.map(|_| manifest)
    }
}

fn device_settings(conn: &Connection) -> Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT key, value FROM settings WHERE {}",
        db::DEVICE_SETTINGS_SQL
    ))?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod backup_tests;
#[cfg(test)]
mod drive_tests;
