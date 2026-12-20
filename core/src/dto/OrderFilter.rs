use crate::models::OrderStatus;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OrderFilter {
    pub search: String,
    pub status: Option<OrderStatus>,
    pub customer_id: Option<i64>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub limit: Option<u32>,
}
