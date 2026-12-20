use crate::models::OrderStatus;

#[derive(Debug, Clone, PartialEq)]
pub struct InvoiceSummary {
    pub id: i64,
    pub invoice_no: String,
    pub order_id: i64,
    pub order_no: String,
    pub customer_name: String,
    pub status: OrderStatus,
    pub latest_version: i64,
    pub latest_total_cents: i64,
    pub updated_at: String,
}
