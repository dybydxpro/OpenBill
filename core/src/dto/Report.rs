use crate::dto::{CustomerTotal, OrderSummary, ReportSummary};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub summary: ReportSummary,
    pub by_customer: Vec<CustomerTotal>,
    pub by_month: Vec<(String, i64)>,
    pub orders: Vec<OrderSummary>,
}

impl Report {
    pub fn to_csv(&self) -> String {
        let amount = |c: i64| format!("{}.{:02}", c / 100, (c % 100).abs());
        let mut out = String::from(
            "Order No,Invoice No,Order Date,Due Date,Customer,Status,Subtotal,Tax,Total\n",
        );
        for o in &self.orders {
            let row = [
                Self::csv_field(&o.order_no),
                Self::csv_field(o.invoice_no.as_deref().unwrap_or("")),
                o.order_date.clone(),
                o.due_date.clone(),
                Self::csv_field(&o.customer_name),
                o.status.label().to_string(),
                amount(o.subtotal_cents),
                amount(o.tax_cents),
                amount(o.total_cents),
            ];
            out.push_str(&row.join(","));
            out.push('\n');
        }
        out
    }

    pub(crate) fn csv_field(s: &str) -> String {
        if s.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    }
}
