use serde::{Deserialize, Serialize};

use crate::models::OrderItem;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
}

impl Totals {
    pub fn compute(items: &[OrderItem], discount_cents: i64, tax_rate: f64) -> Self {
        let subtotal: i64 = items.iter().map(OrderItem::line_total_cents).sum();
        let discount = discount_cents.clamp(0, subtotal.max(0));
        let taxable = subtotal - discount;
        let tax = (taxable as f64 * tax_rate / 100.0).round() as i64;
        Self {
            subtotal_cents: subtotal,
            discount_cents: discount,
            tax_cents: tax,
            total_cents: taxable + tax,
        }
    }
}
