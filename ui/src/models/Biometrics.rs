use crate::models::BiometricResult;

pub type BiometricDone = Box<dyn FnOnce(BiometricResult) + Send>;

pub struct Biometrics {
    pub available: fn() -> bool,
    pub authenticate: fn(title: &str, subtitle: &str, cancel: &str, done: BiometricDone),
}
