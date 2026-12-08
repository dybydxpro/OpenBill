use rusqlite::Connection;

use crate::dto::ItemInput;
use crate::libraries::{Clock, CoreError, FieldErrors, Result};
use crate::models::Item;
use crate::repositories::ItemRepository;

pub struct ItemService<'a> {
    items: ItemRepository<'a>,
}

impl<'a> ItemService<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self {
            items: ItemRepository::new(conn),
        }
    }

    pub fn list(&self, search: &str) -> Result<Vec<Item>> {
        self.items.search(search)
    }

    pub fn get(&self, id: i64) -> Result<Item> {
        self.items.find(id)?.ok_or(CoreError::NotFound("Item"))
    }

    pub fn create(&self, input: &ItemInput) -> Result<i64> {
        input.validate()?;
        self.check_sku(&input.sku, None)?;
        self.items.insert(input, &Clock::now_string())
    }

    pub fn update(&self, id: i64, input: &ItemInput) -> Result<()> {
        input.validate()?;
        self.check_sku(&input.sku, Some(id))?;
        if self.items.update(id, input, &Clock::now_string())? == 0 {
            return Err(CoreError::NotFound("Item"));
        }
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let orders = self.items.order_count(id)?;
        if orders > 0 {
            return CoreError::invalid(format!(
                "This item is on {orders} order{} and can't be deleted.",
                if orders == 1 { "" } else { "s" }
            ));
        }
        self.items.delete(id)
    }

    fn check_sku(&self, sku: &str, id: Option<i64>) -> Result<()> {
        let sku = sku.trim();
        if sku.is_empty() {
            return Ok(());
        }
        let mut errors = FieldErrors::default();
        if let Some(name) = self.items.sku_owner(sku, id)? {
            errors.add("sku", format!("{name} already uses this code."));
        }
        errors.finish()
    }
}
