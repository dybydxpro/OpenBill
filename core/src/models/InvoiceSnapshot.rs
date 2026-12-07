use serde::{Deserialize, Serialize};

use crate::models::{CustomerSnapshot, InvoiceTemplate, OrderItem, OrderStatus, Totals};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvoiceSnapshot {
    pub invoice_no: String,
    pub version: i64,
    pub issue_date: String,
    pub due_date: String,
    pub order_no: String,
    pub order_date: String,
    pub status: OrderStatus,
    pub customer: CustomerSnapshot,
    pub items: Vec<OrderItem>,
    pub tax_rate: f64,
    pub totals: Totals,
    pub notes: String,
    pub template: InvoiceTemplate,
}

impl InvoiceSnapshot {
    pub(crate) fn same_content(&self, other: &Self) -> bool {
        let strip = |s: &Self| Self {
            version: 0,
            issue_date: String::new(),
            ..s.clone()
        };
        strip(self) == strip(other)
    }

    pub fn file_name(&self) -> String {
        let safe: String = self
            .invoice_no
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        format!("{safe}-v{}.pdf", self.version)
    }
}
