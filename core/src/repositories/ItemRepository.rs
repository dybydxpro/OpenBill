use rusqlite::{Connection, OptionalExtension, params};

use crate::dto::ItemInput;
use crate::libraries::Result;
use crate::models::Item;

const SELECT_ITEM: &str = "
    SELECT i.id, i.name, i.sku, i.unit, i.price_cents, i.image, i.notes, i.created_at, i.updated_at,
           (SELECT COUNT(*) FROM item_batches b WHERE b.item_id = i.id),
           (SELECT COALESCE(SUM(b.quantity), 0) FROM item_batches b WHERE b.item_id = i.id)
         - (SELECT COALESCE(SUM(oi.quantity), 0)
              FROM order_items oi
              JOIN orders o ON o.id = oi.order_id
              JOIN item_batches b ON b.id = oi.batch_id
             WHERE b.item_id = i.id AND o.status IN ('confirmed','paid'))
    FROM items i";

pub(crate) struct ItemRepository<'a> {
    conn: &'a Connection,
}

impl<'a> ItemRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub(crate) fn search(&self, text: &str) -> Result<Vec<Item>> {
        let pattern = format!("%{}%", text.trim());
        let mut stmt = self.conn.prepare(&format!(
            "{SELECT_ITEM}
             WHERE i.name LIKE ?1 OR i.sku LIKE ?1
             ORDER BY i.name COLLATE NOCASE"
        ))?;
        let rows = stmt.query_map([pattern], Self::map_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn find(&self, id: i64) -> Result<Option<Item>> {
        Ok(self
            .conn
            .query_row(
                &format!("{SELECT_ITEM} WHERE i.id = ?1"),
                [id],
                Self::map_row,
            )
            .optional()?)
    }

    pub(crate) fn exists(&self, id: i64) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM items WHERE id = ?1)",
            [id],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn batch_count(&self, id: i64) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM item_batches b WHERE b.item_id = i.id)
                 FROM items i WHERE i.id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub(crate) fn sku_owner(&self, sku: &str, except_id: Option<i64>) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT name FROM items WHERE sku = ?1 COLLATE NOCASE AND id <> ?2",
                params![sku, except_id.unwrap_or(-1)],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub(crate) fn insert(&self, input: &ItemInput, now: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO items (name, sku, unit, price_cents, image, notes, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                input.name.trim(),
                input.sku.trim(),
                input.unit.trim(),
                input.price_cents,
                input.image.trim(),
                input.notes.trim(),
                now
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub(crate) fn update(&self, id: i64, input: &ItemInput, now: &str) -> Result<usize> {
        Ok(self.conn.execute(
            "UPDATE items SET name = ?1, sku = ?2, unit = ?3, price_cents = ?4, image = ?5,
                    notes = ?6, updated_at = ?7
             WHERE id = ?8",
            params![
                input.name.trim(),
                input.sku.trim(),
                input.unit.trim(),
                input.price_cents,
                input.image.trim(),
                input.notes.trim(),
                now,
                id
            ],
        )?)
    }

    pub(crate) fn order_count(&self, id: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(DISTINCT order_id) FROM order_items WHERE item_id = ?1",
            [id],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn delete(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM items WHERE id = ?1", [id])?;
        Ok(())
    }

    fn map_row(r: &rusqlite::Row) -> rusqlite::Result<Item> {
        Ok(Item {
            id: r.get(0)?,
            name: r.get(1)?,
            sku: r.get(2)?,
            unit: r.get(3)?,
            price_cents: r.get(4)?,
            image: r.get(5)?,
            notes: r.get(6)?,
            created_at: r.get(7)?,
            updated_at: r.get(8)?,
            batch_count: r.get(9)?,
            stock: r.get(10)?,
        })
    }
}
