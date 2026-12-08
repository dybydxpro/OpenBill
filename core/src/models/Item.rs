#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: i64,
    pub name: String,
    pub sku: String,
    pub unit: String,
    pub price_cents: i64,
    pub image: String,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
    pub batch_count: i64,
    pub stock: f64,
}
