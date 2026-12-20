use crate::dto::OrderSummary;
use crate::models::OrderStatus;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dashboard {
    pub sales_this_month_cents: i64,
    pub sales_last_month_cents: i64,
    pub collected_this_month_cents: i64,
    pub outstanding_cents: i64,
    pub outstanding_count: i64,
    pub overdue_cents: i64,
    pub overdue_count: i64,
    pub orders_this_month: i64,
    pub customer_count: i64,
    pub monthly_sales: Vec<(String, i64)>,
    pub status_counts: Vec<(OrderStatus, i64)>,
    pub recent_orders: Vec<OrderSummary>,
}
