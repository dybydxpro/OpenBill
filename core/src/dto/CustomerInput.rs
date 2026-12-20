use crate::libraries::{FieldErrors, Result};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CustomerInput {
    pub name: String,
    pub email: String,
    pub phone: String,
    pub address: String,
}

impl CustomerInput {
    pub fn validate(&self) -> Result<()> {
        let mut errors = FieldErrors::default();
        if self.name.trim().is_empty() {
            errors.add("name", "Enter the customer's name.");
        }
        let email = self.email.trim();
        if !email.is_empty() && (!email.contains('@') || email.contains(' ')) {
            errors.add("email", "Enter an email address like name@example.com.");
        }
        errors.finish()
    }
}
