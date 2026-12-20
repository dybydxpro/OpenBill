#[derive(Debug, Clone, PartialEq)]
pub struct InvoiceVersion {
    pub id: i64,
    pub version: i64,
    pub total_cents: i64,
    pub note: String,
    pub created_at: String,
}
