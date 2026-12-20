use rusqlite::Connection;

use crate::libraries::Result;
use crate::repositories::SettingRepository;

pub(crate) struct AuthRepository<'a> {
    settings: SettingRepository<'a>,
}

impl<'a> AuthRepository<'a> {
    const PIN_HASH: &'static str = "auth.pin_hash";
    const RECOVERY_HASH: &'static str = "auth.recovery_hash";
    const FAILED: &'static str = "auth.failed_attempts";
    const LOCKED_UNTIL: &'static str = "auth.locked_until";
    const BIOMETRIC: &'static str = "auth.biometric";

    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self {
            settings: SettingRepository::new(conn),
        }
    }

    pub(crate) fn pin_hash(&self) -> Result<Option<String>> {
        self.settings.get(Self::PIN_HASH)
    }

    pub(crate) fn set_pin_hash(&self, hash: &str) -> Result<()> {
        self.settings.set(Self::PIN_HASH, hash)
    }

    pub(crate) fn recovery_hash(&self) -> Result<Option<String>> {
        self.settings.get(Self::RECOVERY_HASH)
    }

    pub(crate) fn set_recovery_hash(&self, hash: &str) -> Result<()> {
        self.settings.set(Self::RECOVERY_HASH, hash)
    }

    pub(crate) fn failed_attempts(&self) -> Result<i64> {
        Ok(self
            .settings
            .get(Self::FAILED)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0))
    }

    pub(crate) fn set_failed_attempts(&self, count: i64) -> Result<()> {
        self.settings.set(Self::FAILED, &count.to_string())
    }

    pub(crate) fn locked_until(&self) -> Result<i64> {
        Ok(self
            .settings
            .get(Self::LOCKED_UNTIL)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0))
    }

    pub(crate) fn set_locked_until(&self, unix_time: i64) -> Result<()> {
        self.settings
            .set(Self::LOCKED_UNTIL, &unix_time.to_string())
    }

    pub(crate) fn biometric_turned_off(&self) -> Result<bool> {
        Ok(self.settings.get(Self::BIOMETRIC)?.as_deref() == Some("0"))
    }

    pub(crate) fn set_biometric(&self, enabled: bool) -> Result<()> {
        self.settings
            .set(Self::BIOMETRIC, if enabled { "1" } else { "0" })
    }
}
