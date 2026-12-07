use rusqlite::{Connection, OptionalExtension, params};

use crate::data::DeviceSettings;
use crate::libraries::Result;

pub(crate) struct SettingRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SettingRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub(crate) fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub(crate) fn set(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub(crate) fn delete(&self, key: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM settings WHERE key = ?1", [key])?;
        Ok(())
    }

    pub(crate) fn device_settings(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT key, value FROM settings WHERE {}",
            DeviceSettings::SQL
        ))?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub(crate) fn replace_device_settings(&self, settings: &[(String, String)]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            &format!("DELETE FROM settings WHERE {}", DeviceSettings::SQL),
            [],
        )?;
        let repo = SettingRepository::new(&tx);
        for (key, value) in settings {
            repo.set(key, value)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn next_number(&self, key: &str, prefix: &str) -> Result<String> {
        let next = self
            .get(key)?
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0)
            + 1;
        self.set(key, &next.to_string())?;
        Ok(format!("{prefix}{next:04}"))
    }
}
