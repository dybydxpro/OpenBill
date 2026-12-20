use rusqlite::Connection;

use crate::data::DeviceSettings;
use crate::libraries::Result;
use crate::repositories::SettingRepository;

pub struct SettingService<'a> {
    settings: SettingRepository<'a>,
}

impl<'a> SettingService<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self {
            settings: SettingRepository::new(conn),
        }
    }

    pub fn get(&self, key: &str) -> Result<Option<String>> {
        self.settings.get(key)
    }

    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        self.settings.set(key, value)
    }

    pub fn remove(&self, key: &str) -> Result<()> {
        self.settings.delete(key)
    }

    pub fn is_device_setting(key: &str) -> bool {
        DeviceSettings::contains(key)
    }
}
