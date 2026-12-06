//! Item catalogue and batch stock.
//!
//! An item is something you sell, with an optional picture (stored like a
//! template logo: a shrunk base64 PNG, see [`crate::logo_service`]). Its stock
//! comes in batches: each delivery you receive, with its own batch number,
//! dates, cost and selling price.
//!
//! Stock is never decremented in place. A batch's available quantity is what
//! was received minus what confirmed or paid orders take from it, so editing,
//! cancelling or deleting an order gives the stock back by itself. Drafts and
//! cancelled orders don't use stock.

use rusqlite::{Connection, OptionalExtension, params};

use crate::db::now_string;
use crate::error::{CoreError, FieldErrors, Result, invalid};
use crate::order_service::{OrderItem, next_number, parse_date};

/// Order statuses whose lines take stock out of batches.
pub(crate) const STOCK_STATUSES: &str = "('confirmed','paid')";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemInput {
    pub name: String,
    /// Optional code (SKU / barcode); unique when given.
    pub sku: String,
    /// Unit of sale shown next to quantities, e.g. `kg` or `box`.
    pub unit: String,
    /// Default selling price, used when the item has no batches.
    pub price_cents: i64,
    /// Picture as stored by [`crate::logo_service::from_file_bytes`]; empty for none.
    pub image: String,
    pub notes: String,
}

impl ItemInput {
    /// Field keys: `name`, `price`.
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

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: i64,
    pub name: String,
    pub sku: String,
    pub unit: String,
    pub price_cents: i64,
    pub image: String,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
    pub batch_count: i64,
    /// Available quantity across all batches.
    pub stock: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BatchInput {
    /// Left blank, a number like `B-0001` is assigned.
    pub batch_no: String,
    /// `YYYY-MM-DD`
    pub received_date: String,
    /// `YYYY-MM-DD`, or empty when it doesn't expire.
    pub expiry_date: String,
    pub cost_cents: i64,
    pub price_cents: i64,
    pub quantity: f64,
}

impl BatchInput {
    /// Field keys: `received-date`, `expiry-date`, `quantity`, `cost`, `price`.
    pub fn validate(&self) -> Result<()> {
        let mut errors = FieldErrors::default();
        let received = errors.check(
            "received-date",
            parse_date(&self.received_date, "Received date"),
        );
        if !self.expiry_date.trim().is_empty() {
            let expiry = errors.check("expiry-date", parse_date(&self.expiry_date, "Expiry date"));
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

#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    pub id: i64,
    pub item_id: i64,
    pub batch_no: String,
    pub received_date: String,
    pub expiry_date: String,
    pub cost_cents: i64,
    pub price_cents: i64,
    /// Quantity received.
    pub quantity: f64,
    /// Taken by confirmed and paid orders.
    pub used: f64,
}

impl Batch {
    pub fn available(&self) -> f64 {
        self.quantity - self.used
    }

    pub fn is_expired(&self, today: &str) -> bool {
        !self.expiry_date.is_empty() && self.expiry_date.as_str() < today
    }
}

// ---------------------------------------------------------------------------
// Items
// ---------------------------------------------------------------------------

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

fn map_item(r: &rusqlite::Row) -> rusqlite::Result<Item> {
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

/// Items whose name or code contains `search`, by name.
pub fn list(conn: &Connection, search: &str) -> Result<Vec<Item>> {
    let pattern = format!("%{}%", search.trim());
    let mut stmt = conn.prepare(&format!(
        "{SELECT_ITEM}
         WHERE i.name LIKE ?1 OR i.sku LIKE ?1
         ORDER BY i.name COLLATE NOCASE"
    ))?;
    let rows = stmt.query_map([pattern], map_item)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get(conn: &Connection, id: i64) -> Result<Item> {
    conn.query_row(&format!("{SELECT_ITEM} WHERE i.id = ?1"), [id], map_item)
        .optional()?
        .ok_or(CoreError::NotFound("Item"))
}

fn check_sku(conn: &Connection, sku: &str, id: Option<i64>) -> Result<()> {
    let sku = sku.trim();
    if sku.is_empty() {
        return Ok(());
    }
    let taken: Option<String> = conn
        .query_row(
            "SELECT name FROM items WHERE sku = ?1 COLLATE NOCASE AND id <> ?2",
            params![sku, id.unwrap_or(-1)],
            |r| r.get(0),
        )
        .optional()?;
    let mut errors = FieldErrors::default();
    if let Some(name) = taken {
        errors.add("sku", format!("{name} already uses this code."));
    }
    errors.finish()
}

pub fn create(conn: &Connection, input: &ItemInput) -> Result<i64> {
    input.validate()?;
    check_sku(conn, &input.sku, None)?;
    let now = now_string();
    conn.execute(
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
    Ok(conn.last_insert_rowid())
}

pub fn update(conn: &Connection, id: i64, input: &ItemInput) -> Result<()> {
    input.validate()?;
    check_sku(conn, &input.sku, Some(id))?;
    let n = conn.execute(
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
            now_string(),
            id
        ],
    )?;
    if n == 0 {
        return Err(CoreError::NotFound("Item"));
    }
    Ok(())
}

/// Items that appear on orders stay, so those orders keep their link.
pub fn delete(conn: &Connection, id: i64) -> Result<()> {
    let orders: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT order_id) FROM order_items WHERE item_id = ?1",
        [id],
        |r| r.get(0),
    )?;
    if orders > 0 {
        return invalid(format!(
            "This item is on {orders} order{} and can't be deleted.",
            if orders == 1 { "" } else { "s" }
        ));
    }
    conn.execute("DELETE FROM items WHERE id = ?1", [id])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Batches
// ---------------------------------------------------------------------------

/// `exclude_order` leaves one order out of `used`: the order being edited,
/// whose own lines shouldn't count against it.
fn select_batch(filter: &str) -> String {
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

fn map_batch(r: &rusqlite::Row) -> rusqlite::Result<Batch> {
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

/// An item's batches, the one to sell first first: earliest expiry, then
/// oldest delivery; batches without an expiry date come last.
pub fn batches(conn: &Connection, item_id: i64, exclude_order: Option<i64>) -> Result<Vec<Batch>> {
    let mut stmt = conn.prepare(&select_batch("b.item_id = ?1"))?;
    let rows = stmt.query_map(params![item_id, exclude_order.unwrap_or(-1)], map_batch)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get_batch(conn: &Connection, id: i64, exclude_order: Option<i64>) -> Result<Batch> {
    conn.query_row(
        &select_batch("b.id = ?1"),
        params![id, exclude_order.unwrap_or(-1)],
        map_batch,
    )
    .optional()?
    .ok_or(CoreError::NotFound("Batch"))
}

/// The batch to sell from by default: the first in [`batches`] order that
/// has stock left and hasn't expired, else the first with stock, else the
/// first.
pub fn default_batch<'a>(list: &'a [Batch], today: &str) -> Option<&'a Batch> {
    list.iter()
        .find(|b| b.available() > 0.0 && !b.is_expired(today))
        .or_else(|| list.iter().find(|b| b.available() > 0.0))
        .or_else(|| list.first())
}

fn ensure_item(conn: &Connection, id: i64) -> Result<()> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM items WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if exists {
        Ok(())
    } else {
        Err(CoreError::NotFound("Item"))
    }
}

pub fn add_batch(conn: &Connection, item_id: i64, input: &BatchInput) -> Result<i64> {
    input.validate()?;
    ensure_item(conn, item_id)?;
    let tx = conn.unchecked_transaction()?;
    let batch_no = match input.batch_no.trim() {
        "" => next_number(&tx, "seq.batch", "B-")?,
        no => no.to_string(),
    };
    tx.execute(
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
            now_string()
        ],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(id)
}

/// The quantity can't go below what orders already took from the batch.
pub fn update_batch(conn: &Connection, id: i64, input: &BatchInput) -> Result<()> {
    input.validate()?;
    let current = get_batch(conn, id, None)?;
    if input.quantity + 1e-9 < current.used {
        let mut errors = FieldErrors::default();
        errors.add(
            "quantity",
            format!(
                "Orders already use {} from this batch.",
                crate::money::format_quantity(current.used)
            ),
        );
        errors.finish()?;
    }
    let batch_no = match input.batch_no.trim() {
        "" => current.batch_no,
        no => no.to_string(),
    };
    conn.execute(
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

/// Batches that appear on orders stay, so stock stays traceable.
pub fn delete_batch(conn: &Connection, id: i64) -> Result<()> {
    let orders: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT order_id) FROM order_items WHERE batch_id = ?1",
        [id],
        |r| r.get(0),
    )?;
    if orders > 0 {
        return invalid(format!(
            "This batch is on {orders} order{} and can't be deleted.",
            if orders == 1 { "" } else { "s" }
        ));
    }
    conn.execute("DELETE FROM item_batches WHERE id = ?1", [id])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Orders
// ---------------------------------------------------------------------------

/// Checks the catalogue links of an order's lines. Always: linked items and
/// batches exist and belong together. When the lines take stock
/// (`takes_stock`, a confirmed or paid order): every item with batches names
/// one, and no batch is asked for more than it has left. `order_id` is the
/// order being saved, whose current lines don't count as used.
///
/// Field keys: `item-{i}-item`, `item-{i}-batch`, `item-{i}-quantity`.
pub fn check_order_lines(
    conn: &Connection,
    order_id: Option<i64>,
    items: &[OrderItem],
    takes_stock: bool,
) -> Result<()> {
    let mut errors = FieldErrors::default();
    // batch id -> (batch, total asked, first line asking)
    let mut asked: Vec<(Batch, f64, usize)> = Vec::new();
    for (i, line) in items.iter().enumerate() {
        if let Some(item_id) = line.item_id {
            let count: Option<i64> = conn
                .query_row(
                    "SELECT (SELECT COUNT(*) FROM item_batches b WHERE b.item_id = i.id)
                     FROM items i WHERE i.id = ?1",
                    [item_id],
                    |r| r.get(0),
                )
                .optional()?;
            match count {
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
        let batch = match get_batch(conn, batch_id, order_id) {
            Ok(b) => b,
            Err(CoreError::NotFound(_)) => {
                errors.add(format!("item-{i}-batch"), "That batch no longer exists.");
                continue;
            }
            Err(e) => return Err(e),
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
                let left = crate::money::format_quantity(left.max(0.0));
                errors.add(
                    format!("item-{line}-quantity"),
                    format!("Only {left} left in batch {}.", batch.batch_no),
                );
            }
        }
    }
    errors.finish()
}
