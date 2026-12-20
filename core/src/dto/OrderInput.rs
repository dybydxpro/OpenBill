use crate::libraries::{Clock, FieldErrors, Result};
use crate::models::{OrderItem, OrderStatus, Totals};

#[derive(Debug, Clone, PartialEq)]
pub struct OrderInput {
    pub customer_id: i64,
    pub template_id: Option<i64>,
    pub status: OrderStatus,
    pub order_date: String,
    pub due_date: String,
    pub notes: String,
    pub discount_cents: i64,
    pub tax_rate: f64,
    pub items: Vec<OrderItem>,
}

impl OrderInput {
    pub fn validate(&self) -> Result<()> {
        let mut errors = FieldErrors::default();
        let order_date = errors.check(
            "order-date",
            Clock::parse_date(&self.order_date, "Order date"),
        );
        let due_date = errors.check("due-date", Clock::parse_date(&self.due_date, "Due date"));
        if let (Some(order_date), Some(due_date)) = (order_date, due_date)
            && due_date < order_date
        {
            errors.add("due-date", "The due date can't be before the order date.");
        }
        if self.items.is_empty() {
            errors.add("items", "Add at least one item.");
        }
        for (i, item) in self.items.iter().enumerate() {
            if item.description.trim().is_empty() {
                errors.add(
                    format!("item-{i}-description"),
                    "Describe the item or service.",
                );
            }
            if !(item.quantity.is_finite() && item.quantity > 0.0) {
                errors.add(format!("item-{i}-quantity"), "Enter a quantity above zero.");
            }
            if item.unit_price_cents < 0 {
                errors.add(format!("item-{i}-price"), "The price can't be negative.");
            }
        }
        if !(0.0..=100.0).contains(&self.tax_rate) {
            errors.add("tax-rate", "Enter a tax rate from 0 to 100.");
        }
        let subtotal: i64 = self.items.iter().map(OrderItem::line_total_cents).sum();
        if self.discount_cents < 0 || self.discount_cents > subtotal {
            errors.add("discount", "The discount can't be more than the subtotal.");
        }
        errors.finish()
    }

    pub fn totals(&self) -> Totals {
        Totals::compute(&self.items, self.discount_cents, self.tax_rate)
    }
}
