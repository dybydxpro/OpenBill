use rusqlite::{Connection, OptionalExtension, params};

use crate::dto::BatchInput;
use crate::libraries::Result;
use crate::models::Batch;

const STOCK_STATUSES: &str = "('confirmed','paid')";

pub(crate) struct BatchRepository<'a> {
    conn: &'a Connection,
}

impl<'a> BatchRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub(crate) fn for_item(&self, item_id: i64, exclude_order: Option<i64>) -> Result<Vec<Batch>> {
        let mut stmt = self.conn.prepare(&Self::select("b.item_id = ?1"))?;
        let rows = stmt.query_map(params![item_id, exclude_order.unwrap_or(-1)], Self::map_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn find(&self, id: i64, exclude_order: Option<i64>) -> Result<Option<Batch>> {
        Ok(self
            .conn
            .query_row(
                &Self::select("b.id = ?1"),
                params![id, exclude_order.unwrap_or(-1)],
                Self::map_row,
            )
            .optional()?)
    }

    pub(crate) fn insert(
        &self,
        item_id: i64,
        batch_no: &str,
        input: &BatchInput,
        now: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO item_batches (item_id, batch_no, received_date, expiry_date, cost_cents,
                                       price_cents, quantity, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                item_id,
                batch_no,
                input.received_date.trim(),
                input.expiry_date.trim(),
                input.cost_cents,
                input.price_cents,
                input.quantity,
                now
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub(crate) fn update(&self, id: i64, batch_no: &str, input: &BatchInput) -> Result<()> {
        self.conn.execute(
            "UPDATE item_batches SET batch_no = ?1, received_date = ?2, expiry_date = ?3,
                    cost_cents = ?4, price_cents = ?5, quantity = ?6
             WHERE id = ?7",
            params![
                batch_no,
                input.received_date.trim(),
                input.expiry_date.trim(),
                input.cost_cents,
                input.price_cents,
                input.quantity,
                id
            ],
        )?;
        Ok(())
    }

    pub(crate) fn order_count(&self, id: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(DISTINCT order_id) FROM order_items WHERE batch_id = ?1",
            [id],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn delete(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM item_batches WHERE id = ?1", [id])?;
        Ok(())
    }

    fn select(filter: &str) -> String {
        format!(
            "SELECT b.id, b.item_id, b.batch_no, b.received_date, b.expiry_date, b.cost_cents,
                    b.price_cents, b.quantity,
                    (SELECT COALESCE(SUM(oi.quantity), 0)
                       FROM order_items oi JOIN orders o ON o.id = oi.order_id
                      WHERE oi.batch_id = b.id AND o.status IN {STOCK_STATUSES} AND o.id <> ?2)
             FROM item_batches b
             WHERE {filter}
             ORDER BY b.expiry_date = '', b.expiry_date, b.received_date, b.id"
        )
    }

    fn map_row(r: &rusqlite::Row) -> rusqlite::Result<Batch> {
        Ok(Batch {
            id: r.get(0)?,
            item_id: r.get(1)?,
            batch_no: r.get(2)?,
            received_date: r.get(3)?,
            expiry_date: r.get(4)?,
            cost_cents: r.get(5)?,
            price_cents: r.get(6)?,
            quantity: r.get(7)?,
            used: r.get(8)?,
        })
    }
}
