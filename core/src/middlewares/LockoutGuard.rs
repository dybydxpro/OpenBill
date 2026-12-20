use rusqlite::Connection;

use crate::libraries::{Clock, CoreError, Result};
use crate::repositories::AuthRepository;

pub(crate) struct LockoutGuard<'a> {
    auth: AuthRepository<'a>,
}

impl<'a> LockoutGuard<'a> {
    const FREE_ATTEMPTS: i64 = 5;
    const BASE_LOCK_SECS: i64 = 30;
    const MAX_LOCK_SECS: i64 = 15 * 60;

    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self {
            auth: AuthRepository::new(conn),
        }
    }

    pub(crate) fn remaining(&self) -> Result<i64> {
        Ok((self.auth.locked_until()? - Clock::unix_now()).max(0))
    }

    pub(crate) fn check(&self) -> Result<()> {
        match self.remaining()? {
            0 => Ok(()),
            secs => Err(CoreError::LockedOut(secs)),
        }
    }

    pub(crate) fn register_failure(&self, msg: &str) -> Result<CoreError> {
        let failed = self.auth.failed_attempts()? + 1;
        self.auth.set_failed_attempts(failed)?;
        if failed >= Self::FREE_ATTEMPTS {
            let exp = (failed - Self::FREE_ATTEMPTS).min(10) as u32;
            let secs = (Self::BASE_LOCK_SECS * 2i64.pow(exp)).min(Self::MAX_LOCK_SECS);
            self.auth.set_locked_until(Clock::unix_now() + secs)?;
            return Ok(CoreError::LockedOut(secs));
        }
        let left = Self::FREE_ATTEMPTS - failed;
        Ok(CoreError::Auth(format!(
            "{msg} {left} attempt{} left before a temporary lock.",
            if left == 1 { "" } else { "s" }
        )))
    }

    pub(crate) fn reset(&self) -> Result<()> {
        self.auth.set_failed_attempts(0)?;
        self.auth.set_locked_until(0)
    }
}
