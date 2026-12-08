use rusqlite::Connection;

use crate::dto::CustomerInput;
use crate::libraries::{Clock, CoreError, Result};
use crate::models::Customer;
use crate::repositories::CustomerRepository;

pub struct CustomerService<'a> {
    customers: CustomerRepository<'a>,
}

impl<'a> CustomerService<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self {
            customers: CustomerRepository::new(conn),
        }
    }

    pub fn list(&self, search: &str) -> Result<Vec<Customer>> {
        self.customers.search(search, &Self::phone_digits(search))
    }

    pub fn get(&self, id: i64) -> Result<Customer> {
        self.customers
            .find(id)?
            .ok_or(CoreError::NotFound("Customer"))
    }

    pub fn create(&self, input: &CustomerInput) -> Result<i64> {
        input.validate()?;
        self.customers.insert(input, &Clock::now_string())
    }

    pub fn update(&self, id: i64, input: &CustomerInput) -> Result<()> {
        input.validate()?;
        if self.customers.update(id, input)? == 0 {
            return Err(CoreError::NotFound("Customer"));
        }
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let orders = self.customers.order_count(id)?;
        if orders > 0 {
            return CoreError::invalid(format!(
                "This customer has {orders} order{} and can't be deleted.",
                if orders == 1 { "" } else { "s" }
            ));
        }
        self.customers.delete(id)
    }

    fn phone_digits(search: &str) -> String {
        let looks_like_phone = search
            .trim()
            .chars()
            .all(|ch| ch.is_ascii_digit() || " -().+".contains(ch));
        if !looks_like_phone {
            return String::new();
        }
        let digits: String = search.chars().filter(char::is_ascii_digit).collect();
        digits.trim_start_matches('0').to_string()
    }
}
