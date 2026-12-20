use rusqlite::Connection;

use crate::libraries::{BackupCipher, Result};
use crate::models::BackupKey;
use crate::repositories::BackupKeyRepository;

pub struct BackupKeyService<'a> {
    keys: BackupKeyRepository<'a>,
}

impl<'a> BackupKeyService<'a> {
    pub const KEY_SETTING: &'static str = BackupKeyRepository::KEY;
    pub const MIN_PASSWORD_CHARS: usize = BackupCipher::MIN_PASSWORD_CHARS;

    pub fn new(conn: &'a Connection) -> Self {
        Self {
            keys: BackupKeyRepository::new(conn),
        }
    }

    pub fn get_key(&self) -> Result<Option<BackupKey>> {
        self.keys.get()
    }

    pub fn set_password(&self, password: &str, confirm: &str) -> Result<BackupKey> {
        let key = Self::new_key(password, confirm)?;
        self.store_key(&key)?;
        Ok(key)
    }

    pub fn new_key(password: &str, confirm: &str) -> Result<BackupKey> {
        BackupCipher::new_key(password, confirm)
    }

    pub fn store_key(&self, key: &BackupKey) -> Result<()> {
        self.keys.save(key)
    }
}
