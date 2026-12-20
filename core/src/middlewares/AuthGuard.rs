use rusqlite::Connection;

use crate::libraries::{CoreError, Result};
use crate::repositories::AuthRepository;

pub(crate) struct AuthGuard<'a> {
    auth: AuthRepository<'a>,
}

impl<'a> AuthGuard<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self {
            auth: AuthRepository::new(conn),
        }
    }

    pub(crate) fn has_pin(&self) -> Result<bool> {
        Ok(self.auth.pin_hash()?.is_some())
    }

    pub(crate) fn require_no_pin(&self) -> Result<()> {
        if self.has_pin()? {
            return Err(CoreError::Auth("A PIN has already been set up.".into()));
        }
        Ok(())
    }

    pub(crate) fn require_pin(&self, message: &str) -> Result<()> {
        if !self.has_pin()? {
            return Err(CoreError::Auth(message.into()));
        }
        Ok(())
    }

    pub(crate) fn biometric_enabled(&self) -> Result<bool> {
        Ok(self.has_pin()? && !self.auth.biometric_turned_off()?)
    }

    pub(crate) fn require_biometric(&self) -> Result<()> {
        if !self.biometric_enabled()? {
            return Err(CoreError::Auth("Biometric unlock is turned off.".into()));
        }
        Ok(())
    }
}
