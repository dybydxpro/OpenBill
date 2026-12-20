use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Footer {
    pub notes: String,
    pub terms: String,
    pub payment_instructions: String,
}
