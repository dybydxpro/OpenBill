use rusqlite::Connection;

use crate::dto::BatchInput;
use crate::libraries::{Clock, CoreError, FieldErrors, Money, Result};
use crate::models::{Batch, OrderItem};
use crate::repositories::{BatchRepository, ItemRepository, SettingRepository};

pub struct BatchService<'a> {
    conn: &'a Connection,
}

impl<'a> BatchService<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn batches(&self, item_id: i64, exclude_order: Option<i64>) -> Result<Vec<Batch>> {
        BatchRepository::new(self.conn).for_item(item_id, exclude_order)
    }

    pub fn get(&self, id: i64, exclude_order: Option<i64>) -> Result<Batch> {
        BatchRepository::new(self.conn)
            .find(id, exclude_order)?
            .ok_or(CoreError::NotFound("Batch"))
    }

    pub fn default_batch<'b>(list: &'b [Batch], today: &str) -> Option<&'b Batch> {
        list.iter()
            .find(|b| b.available() > 0.0 && !b.is_expired(today))
            .or_else(|| list.iter().find(|b| b.available() > 0.0))
            .or_else(|| list.first())
    }

    pub fn add(&self, item_id: i64, input: &BatchInput) -> Result<i64> {
        input.validate()?;
        if !ItemRepository::new(self.conn).exists(item_id)? {
            return Err(CoreError::NotFound("Item"));
        }
        let tx = self.conn.unchecked_transaction()?;
        let batch_no = match input.batch_no.trim() {
            "" => SettingRepository::new(&tx).next_number("seq.batch", "B-")?,
            no => no.to_string(),
        };
        let id =
            BatchRepository::new(&tx).insert(item_id, &batch_no, input, &Clock::now_string())?;
        tx.commit()?;
        Ok(id)
    }

    pub fn update(&self, id: i64, input: &BatchInput) -> Result<()> {
        input.validate()?;
        let current = self.get(id, None)?;
        if input.quantity + 1e-9 < current.used {
            let mut errors = FieldErrors::default();
            errors.add(
                "quantity",
                format!(
                    "Orders already use {} from this batch.",
                    Money::format_quantity(current.used)
                ),
            );
            errors.finish()?;
        }
        let batch_no = match input.batch_no.trim() {
            "" => current.batch_no,
            no => no.to_string(),
        };
        BatchRepository::new(self.conn).update(id, &batch_no, input)
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let batches = BatchRepository::new(self.conn);
        let orders = batches.order_count(id)?;
        if orders > 0 {
            return CoreError::invalid(format!(
                "This batch is on {orders} order{} and can't be deleted.",
                if orders == 1 { "" } else { "s" }
            ));
        }
        batches.delete(id)
    }

    pub(crate) fn check_order_lines(
        &self,
        order_id: Option<i64>,
        items: &[OrderItem],
        takes_stock: bool,
    ) -> Result<()> {
        let item_repo = ItemRepository::new(self.conn);
        let batch_repo = BatchRepository::new(self.conn);
        let mut errors = FieldErrors::default();
        let mut asked: Vec<(Batch, f64, usize)> = Vec::new();
        for (i, line) in items.iter().enumerate() {
            if let Some(item_id) = line.item_id {
                match item_repo.batch_count(item_id)? {
                    None => errors.add(format!("item-{i}-item"), "That item no longer exists."),
                    Some(n) if n > 0 && line.batch_id.is_none() && takes_stock => errors.add(
                        format!("item-{i}-batch"),
                        "Choose the batch this comes from.",
                    ),
                    _ => {}
                }
            }
            let Some(batch_id) = line.batch_id else {
                continue;
            };
            let Some(batch) = batch_repo.find(batch_id, order_id)? else {
                errors.add(format!("item-{i}-batch"), "That batch no longer exists.");
                continue;
            };
            if line.item_id != Some(batch.item_id) {
                errors.add(
                    format!("item-{i}-batch"),
                    "That batch belongs to another item.",
                );
                continue;
            }
            match asked.iter_mut().find(|(b, ..)| b.id == batch_id) {
                Some(entry) => entry.1 += line.quantity,
                None => asked.push((batch, line.quantity, i)),
            }
        }
        if takes_stock {
            for (batch, total, line) in &asked {
                let left = batch.available();
                if *total > left + 1e-9 {
                    let left = Money::format_quantity(left.max(0.0));
                    errors.add(
                        format!("item-{line}-quantity"),
                        format!("Only {left} left in batch {}.", batch.batch_no),
                    );
                }
            }
        }
        errors.finish()
    }
}
