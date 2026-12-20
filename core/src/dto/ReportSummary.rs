#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReportSummary {
    pub order_count: i64,
    pub sales_cents: i64,
    pub paid_cents: i64,
    pub outstanding_cents: i64,
    pub tax_cents: i64,
    pub average_order_cents: i64,
    pub draft_count: i64,
    pub cancelled_count: i64,
}
