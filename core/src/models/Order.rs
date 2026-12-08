use crate::dto::OrderInput;
use crate::models::{OrderItem, OrderStatus, Totals};

#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    pub id: i64,
    pub order_no: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub template_id: Option<i64>,
    pub status: OrderStatus,
    pub order_date: String,
    pub due_date: String,
    pub notes: String,
    pub tax_rate: f64,
    pub items: Vec<OrderItem>,
    pub totals: Totals,
    pub created_at: String,
    pub updated_at: String,
    pub invoice_id: Option<i64>,
    pub invoice_no: Option<String>,
}

impl Order {
    pub fn to_input(&self) -> OrderInput {
        OrderInput {
            customer_id: self.customer_id,
            template_id: self.template_id,
            status: self.status,
            order_date: self.order_date.clone(),
            due_date: self.due_date.clone(),
            notes: self.notes.clone(),
            discount_cents: self.totals.discount_cents,
            tax_rate: self.tax_rate,
            items: self.items.clone(),
        }
    }
}
