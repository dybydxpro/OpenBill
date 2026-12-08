#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    pub id: i64,
    pub item_id: i64,
    pub batch_no: String,
    pub received_date: String,
    pub expiry_date: String,
    pub cost_cents: i64,
    pub price_cents: i64,
    pub quantity: f64,
    pub used: f64,
}

impl Batch {
    pub fn available(&self) -> f64 {
        self.quantity - self.used
    }

    pub fn is_expired(&self, today: &str) -> bool {
        !self.expiry_date.is_empty() && self.expiry_date.as_str() < today
    }
}
