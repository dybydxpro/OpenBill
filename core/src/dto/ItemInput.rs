use crate::libraries::{FieldErrors, Result};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemInput {
    pub name: String,
    pub sku: String,
    pub unit: String,
    pub price_cents: i64,
    pub image: String,
    pub notes: String,
}

impl ItemInput {
    pub fn validate(&self) -> Result<()> {
        let mut errors = FieldErrors::default();
        if self.name.trim().is_empty() {
            errors.add("name", "Enter the item's name.");
        }
        if self.price_cents < 0 {
            errors.add("price", "The price can't be negative.");
        }
        errors.finish()
    }
}
