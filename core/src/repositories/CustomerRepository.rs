use rusqlite::{Connection, OptionalExtension, params};

use crate::dto::CustomerInput;
use crate::libraries::Result;
use crate::models::Customer;

const SELECT: &str = "
    SELECT c.id, c.name, c.email, c.phone, c.address, c.created_at,
           COUNT(o.id) FILTER (WHERE o.status <> 'cancelled'),
           COALESCE(SUM(o.total_cents) FILTER (WHERE o.status IN ('confirmed','paid')), 0)
    FROM customers c
    LEFT JOIN orders o ON o.customer_id = c.id";

const PHONE_DIGITS: &str = "REPLACE(REPLACE(REPLACE(REPLACE(REPLACE(REPLACE(c.phone,
    ' ', ''), '-', ''), '(', ''), ')', ''), '.', ''), '+', '')";

pub(crate) struct CustomerRepository<'a> {
    conn: &'a Connection,
}

impl<'a> CustomerRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub(crate) fn search(&self, text: &str, phone_digits: &str) -> Result<Vec<Customer>> {
        let pattern = format!("%{}%", text.trim());
        let mut stmt = self.conn.prepare(&format!(
            "{SELECT}
             WHERE c.name LIKE ?1 OR c.email LIKE ?1 OR c.phone LIKE ?1
                OR (?2 <> '' AND {PHONE_DIGITS} LIKE '%' || ?2 || '%')
             GROUP BY c.id
             ORDER BY c.name COLLATE NOCASE"
        ))?;
        let rows = stmt.query_map(params![pattern, phone_digits], Self::map_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn find(&self, id: i64) -> Result<Option<Customer>> {
        Ok(self
            .conn
            .query_row(
                &format!("{SELECT} WHERE c.id = ?1 GROUP BY c.id"),
                [id],
                Self::map_row,
            )
            .optional()?)
    }

    pub(crate) fn exists(&self, id: i64) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM customers WHERE id = ?1)",
            [id],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM customers", [], |r| r.get(0))?)
    }

    pub(crate) fn insert(&self, input: &CustomerInput, created_at: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO customers (name, email, phone, address, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                input.name.trim(),
                input.email.trim(),
                input.phone.trim(),
                input.address.trim(),
                created_at
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub(crate) fn update(&self, id: i64, input: &CustomerInput) -> Result<usize> {
        Ok(self.conn.execute(
            "UPDATE customers SET name = ?1, email = ?2, phone = ?3, address = ?4 WHERE id = ?5",
            params![
                input.name.trim(),
                input.email.trim(),
                input.phone.trim(),
                input.address.trim(),
                id
            ],
        )?)
    }

    pub(crate) fn order_count(&self, id: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM orders WHERE customer_id = ?1",
            [id],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn delete(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM customers WHERE id = ?1", [id])?;
        Ok(())
    }

    fn map_row(r: &rusqlite::Row) -> rusqlite::Result<Customer> {
        Ok(Customer {
            id: r.get(0)?,
            name: r.get(1)?,
            email: r.get(2)?,
            phone: r.get(3)?,
            address: r.get(4)?,
            created_at: r.get(5)?,
            order_count: r.get(6)?,
            billed_cents: r.get(7)?,
        })
    }
}
