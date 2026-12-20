use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackupManifest {
    pub app: String,
    pub format: u32,
    pub schema_version: i64,
    pub created_at: String,
    pub customers: i64,
    pub orders: i64,
    pub invoices: i64,
    pub templates: i64,
    #[serde(default)]
    pub items: i64,
    #[serde(default)]
    pub item_batches: i64,
}
