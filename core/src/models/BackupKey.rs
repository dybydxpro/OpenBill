use serde::{Deserialize, Serialize};

use crate::models::Kdf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupKey {
    pub kdf: Kdf,
    pub public: String,
    pub created_at: String,
}
