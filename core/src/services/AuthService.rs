use rusqlite::Connection;

use crate::libraries::{CoreError, RecoveryKey, Result, SecretHasher};
use crate::middlewares::{AuthGuard, LockoutGuard};
use crate::repositories::AuthRepository;

pub struct AuthService<'a> {
    conn: &'a Connection,
}

impl<'a> AuthService<'a> {
    pub const PIN_LENGTH: usize = 6;

    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn is_initialized(&self) -> Result<bool> {
        AuthGuard::new(self.conn).has_pin()
    }

    pub fn setup(&self, pin: &str, confirm: &str) -> Result<String> {
        AuthGuard::new(self.conn).require_no_pin()?;
        Self::validate_new_pin(pin, confirm)?;
        let key = RecoveryKey::generate()?;
        let tx = self.conn.unchecked_transaction()?;
        Self::store_credentials(&tx, pin, &key)?;
        tx.commit()?;
        Ok(key)
    }

    pub fn verify_pin(&self, pin: &str) -> Result<()> {
        let lockout = LockoutGuard::new(self.conn);
        lockout.check()?;
        let stored = AuthRepository::new(self.conn)
            .pin_hash()?
            .ok_or_else(|| CoreError::Auth("No PIN has been set up yet.".into()))?;
        if SecretHasher::verify(pin, &stored)? {
            lockout.reset()?;
            Ok(())
        } else {
            Err(lockout.register_failure("Incorrect PIN.")?)
        }
    }

    pub fn verify_recovery_key(&self, recovery_key: &str) -> Result<()> {
        let lockout = LockoutGuard::new(self.conn);
        lockout.check()?;
        if self.recovery_key_matches(recovery_key)? {
            Ok(())
        } else {
            Err(lockout.register_failure("That recovery key is not valid.")?)
        }
    }

    pub fn reset_with_recovery_key(
        &self,
        recovery_key: &str,
        new_pin: &str,
        confirm: &str,
    ) -> Result<String> {
        let lockout = LockoutGuard::new(self.conn);
        lockout.check()?;
        Self::validate_new_pin(new_pin, confirm)?;
        if !self.recovery_key_matches(recovery_key)? {
            return Err(lockout.register_failure("That recovery key is not valid.")?);
        }
        let new_key = RecoveryKey::generate()?;
        let tx = self.conn.unchecked_transaction()?;
        Self::store_credentials(&tx, new_pin, &new_key)?;
        tx.commit()?;
        Ok(new_key)
    }

    pub fn change_pin(&self, current: &str, new_pin: &str, confirm: &str) -> Result<()> {
        Self::validate_new_pin(new_pin, confirm)?;
        self.verify_pin(current)?;
        AuthRepository::new(self.conn).set_pin_hash(&SecretHasher::hash(new_pin)?)
    }

    pub fn regenerate_recovery_key(&self, pin: &str) -> Result<String> {
        self.verify_pin(pin)?;
        let key = RecoveryKey::generate()?;
        AuthRepository::new(self.conn)
            .set_recovery_hash(&SecretHasher::hash(&RecoveryKey::normalize(&key))?)?;
        Ok(key)
    }

    pub fn biometric_enabled(&self) -> Result<bool> {
        AuthGuard::new(self.conn).biometric_enabled()
    }

    pub fn set_biometric_enabled(&self, enabled: bool) -> Result<()> {
        if enabled {
            AuthGuard::new(self.conn)
                .require_pin("Set up a PIN before turning on biometric unlock.")?;
        }
        AuthRepository::new(self.conn).set_biometric(enabled)
    }

    pub fn biometric_signed_in(&self) -> Result<()> {
        AuthGuard::new(self.conn).require_biometric()?;
        LockoutGuard::new(self.conn).reset()
    }

    pub fn lockout_remaining(&self) -> Result<i64> {
        LockoutGuard::new(self.conn).remaining()
    }

    pub fn validate_new_pin(pin: &str, confirm: &str) -> Result<()> {
        if pin.len() != Self::PIN_LENGTH || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return CoreError::invalid(format!("PIN must be exactly {} digits.", Self::PIN_LENGTH));
        }
        let d: Vec<i16> = pin.bytes().map(|b| (b - b'0') as i16).collect();
        if d.iter().all(|&x| x == d[0]) {
            return CoreError::invalid("PIN can't be a single repeated digit.");
        }
        let step = d[1] - d[0];
        if step.abs() == 1 && d.windows(2).all(|w| w[1] - w[0] == step) {
            return CoreError::invalid("PIN can't be a simple sequence like 123456.");
        }
        if pin != confirm {
            return CoreError::invalid("The two PINs don't match.");
        }
        Ok(())
    }

    fn recovery_key_matches(&self, recovery_key: &str) -> Result<bool> {
        let stored = AuthRepository::new(self.conn)
            .recovery_hash()?
            .ok_or_else(|| CoreError::Auth("No recovery key has been set up.".into()))?;
        let normalized = RecoveryKey::normalize(recovery_key);
        Ok(RecoveryKey::is_well_formed(&normalized) && SecretHasher::verify(&normalized, &stored)?)
    }

    fn store_credentials(conn: &Connection, pin: &str, recovery_key: &str) -> Result<()> {
        let auth = AuthRepository::new(conn);
        auth.set_pin_hash(&SecretHasher::hash(pin)?)?;
        auth.set_recovery_hash(&SecretHasher::hash(&RecoveryKey::normalize(recovery_key))?)?;
        LockoutGuard::new(conn).reset()
    }
}
