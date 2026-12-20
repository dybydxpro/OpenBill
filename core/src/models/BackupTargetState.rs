#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BackupTargetState {
    pub last_run: Option<String>,
    pub last_hash: Option<String>,
    pub last_error: Option<String>,
}
