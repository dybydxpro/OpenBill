#[derive(Debug, Clone, PartialEq)]
pub struct CustomerTotal {
    pub customer_name: String,
    pub order_count: i64,
    pub sales_cents: i64,
}
