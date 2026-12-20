use rusqlite::Connection;

use crate::dto::{OrderFilter, OrderInput, OrderSummary};
use crate::libraries::{Clock, CoreError, FieldErrors, Result};
use crate::models::{Order, OrderStatus};
use crate::repositories::{CustomerRepository, OrderRepository, SettingRepository};
use crate::services::BatchService;

pub struct OrderService<'a> {
    conn: &'a Connection,
}

impl<'a> OrderService<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn list(&self, filter: &OrderFilter) -> Result<Vec<OrderSummary>> {
        if let Some(from) = filter.from.as_deref().filter(|s| !s.trim().is_empty()) {
            Clock::parse_date(from, "From date")?;
        }
        if let Some(to) = filter.to.as_deref().filter(|s| !s.trim().is_empty()) {
            Clock::parse_date(to, "To date")?;
        }
        OrderRepository::new(self.conn).search(filter)
    }

    pub fn get(&self, id: i64) -> Result<Order> {
        OrderRepository::new(self.conn)
            .find(id)?
            .ok_or(CoreError::NotFound("Order"))
    }

    pub fn create(&self, input: &OrderInput) -> Result<i64> {
        input.validate()?;
        self.ensure_customer(input.customer_id)?;
        BatchService::new(self.conn).check_order_lines(
            None,
            &input.items,
            input.status.takes_stock(),
        )?;
        let tx = self.conn.unchecked_transaction()?;
        let order_no = SettingRepository::new(&tx).next_number("seq.order", "ORD-")?;
        let totals = input.totals();
        let orders = OrderRepository::new(&tx);
        let id = orders.insert(&order_no, input, &totals, &Clock::now_string())?;
        orders.insert_items(id, &input.items)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn update(&self, id: i64, input: &OrderInput) -> Result<()> {
        input.validate()?;
        self.ensure_customer(input.customer_id)?;
        BatchService::new(self.conn).check_order_lines(
            Some(id),
            &input.items,
            input.status.takes_stock(),
        )?;
        let totals = input.totals();
        let tx = self.conn.unchecked_transaction()?;
        let orders = OrderRepository::new(&tx);
        if orders.update(id, input, &totals, &Clock::now_string())? == 0 {
            return Err(CoreError::NotFound("Order"));
        }
        orders.delete_items(id)?;
        orders.insert_items(id, &input.items)?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_status(&self, id: i64, status: OrderStatus) -> Result<()> {
        if status.takes_stock() {
            let order = self.get(id)?;
            if !order.status.takes_stock() {
                BatchService::new(self.conn)
                    .check_order_lines(Some(id), &order.items, true)
                    .map_err(|e| match e {
                        CoreError::Fields(list) => CoreError::Validation(
                            list.into_iter()
                                .map(|f| Self::line_message(&f.field, &f.message))
                                .collect::<Vec<_>>()
                                .join(" "),
                        ),
                        other => other,
                    })?;
            }
        }
        if OrderRepository::new(self.conn).set_status(id, status, &Clock::now_string())? == 0 {
            return Err(CoreError::NotFound("Order"));
        }
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let orders = OrderRepository::new(self.conn);
        if orders.has_invoice(id)? {
            return CoreError::invalid(
                "This order has an invoice. Mark it as cancelled instead of deleting it.",
            );
        }
        orders.delete(id)
    }

    fn ensure_customer(&self, id: i64) -> Result<()> {
        let mut errors = FieldErrors::default();
        if !CustomerRepository::new(self.conn).exists(id)? {
            errors.add("customer", "Choose a customer for this order.");
        }
        errors.finish()
    }

    fn line_message(field: &str, message: &str) -> String {
        field
            .strip_prefix("item-")
            .and_then(|rest| rest.split_once('-'))
            .and_then(|(n, _)| n.parse::<usize>().ok())
            .map_or_else(
                || message.to_string(),
                |n| format!("Line {}: {message}", n + 1),
            )
    }
}
