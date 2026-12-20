use crate::libraries::{Clock, FieldErrors, Result};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BatchInput {
    pub batch_no: String,
    pub received_date: String,
    pub expiry_date: String,
    pub cost_cents: i64,
    pub price_cents: i64,
    pub quantity: f64,
}

impl BatchInput {
    pub fn validate(&self) -> Result<()> {
        let mut errors = FieldErrors::default();
        let received = errors.check(
            "received-date",
            Clock::parse_date(&self.received_date, "Received date"),
        );
        if !self.expiry_date.trim().is_empty() {
            let expiry = errors.check(
                "expiry-date",
                Clock::parse_date(&self.expiry_date, "Expiry date"),
            );
            if let (Some(r), Some(e)) = (received, expiry)
                && e < r
            {
                errors.add(
                    "expiry-date",
                    "The expiry date can't be before the received date.",
                );
            }
        }
        if !(self.quantity.is_finite() && self.quantity > 0.0) {
            errors.add("quantity", "Enter a quantity above zero.");
        }
        if self.cost_cents < 0 {
            errors.add("cost", "The cost can't be negative.");
        }
        if self.price_cents < 0 {
            errors.add("price", "The price can't be negative.");
        }
        errors.finish()
    }
}
