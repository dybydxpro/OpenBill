use rusqlite::Connection;
use std::path::{Path, PathBuf};

use crate::data::{Migrations, Seeder};
use crate::libraries::{CoreError, Result};

pub struct DbContext {
    conn: Connection,
    db_path: Option<PathBuf>,
}

impl DbContext {
    pub const APP_NAME: &'static str = "OpenBill";
    pub const DB_FILE: &'static str = "OpenBill.db";

    pub fn open(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        let db_path = data_dir.join(Self::DB_FILE);
        let conn = Self::connect(&db_path)?;
        Ok(Self {
            conn,
            db_path: Some(db_path),
        })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::prepare(&conn)?;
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

    pub(crate) fn replace_file(&mut self, staged: &Path) -> Result<Result<()>> {
        let db_path = self
            .db_path
            .clone()
            .ok_or_else(|| CoreError::Validation("Restore needs an on-disk database.".into()))?;
        let old = std::mem::replace(&mut self.conn, Connection::open_in_memory()?);
        if let Err((conn, e)) = old.close() {
            self.conn = conn;
            let _ = std::fs::remove_file(staged);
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
            std::fs::copy(staged, &db_path)?;
            Ok(())
        })();
        let _ = std::fs::remove_file(staged);

        self.conn = Self::connect(&db_path)?;
        Ok(swap)
    }

    fn connect(path: &Path) -> Result<Connection> {
        let conn = Connection::open(path)?;
        Self::prepare(&conn)?;
        Ok(conn)
    }

    fn prepare(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )?;
        Migrations::run(conn)?;
        Seeder::run(conn)
    }
}
