#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BiometricResult {
    Success,
    Cancelled,
    Interrupted,
    Error(String),
}
