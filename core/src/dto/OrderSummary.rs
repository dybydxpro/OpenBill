use crate::models::OrderStatus;

#[derive(Debug, Clone, PartialEq)]
pub struct OrderSummary {
    pub id: i64,
    pub order_no: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub status: OrderStatus,
    pub order_date: String,
    pub due_date: String,
    pub subtotal_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub invoice_no: Option<String>,
    pub invoice_versions: i64,
}

impl OrderSummary {
    pub fn is_overdue(&self, today: &str) -> bool {
        self.status == OrderStatus::Confirmed && self.due_date.as_str() < today
    }
}
