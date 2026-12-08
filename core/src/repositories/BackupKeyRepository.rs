use rusqlite::Connection;

use crate::libraries::Result;
use crate::models::BackupKey;
use crate::repositories::SettingRepository;

pub(crate) struct BackupKeyRepository<'a> {
    settings: SettingRepository<'a>,
}

impl<'a> BackupKeyRepository<'a> {
    pub(crate) const KEY: &'static str = "backup.key";

    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self {
            settings: SettingRepository::new(conn),
        }
    }

    pub(crate) fn get(&self) -> Result<Option<BackupKey>> {
        match self.settings.get(Self::KEY)? {
            Some(json) => Ok(Some(serde_json::from_str(&json)?)),
            None => Ok(None),
        }
    }

    pub(crate) fn save(&self, key: &BackupKey) -> Result<()> {
        self.settings.set(Self::KEY, &serde_json::to_string(key)?)
    }
}
