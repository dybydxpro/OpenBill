use crate::models::BackupManifest;

#[derive(Debug, Clone, PartialEq)]
pub enum BackupKind {
    Plain(BackupManifest),
    Encrypted { created_at: String },
}
