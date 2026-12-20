use serde::{Deserialize, Serialize};

use crate::models::Kdf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct EncryptedBackupHeader {
    pub(crate) app: String,
    pub(crate) created_at: String,
    pub(crate) kdf: Kdf,
    pub(crate) recipient: String,
    pub(crate) ephemeral: String,
    pub(crate) nonce: String,
}
