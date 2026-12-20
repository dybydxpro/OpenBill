use rusqlite::{Connection, OptionalExtension, params, params_from_iter, types::Value};

use crate::dto::{OrderFilter, OrderInput, OrderSummary};
use crate::libraries::Result;
use crate::models::{Order, OrderItem, OrderStatus, Totals};

pub(crate) struct OrderRepository<'a> {
    conn: &'a Connection,
}

impl<'a> OrderRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub(crate) fn search(&self, filter: &OrderFilter) -> Result<Vec<OrderSummary>> {
        let mut sql = String::from(
            "SELECT o.id, o.order_no, o.customer_id, c.name, o.status, o.order_date, o.due_date,
                    o.subtotal_cents, o.tax_cents, o.total_cents, i.invoice_no,
                    (SELECT COUNT(*) FROM invoice_versions v WHERE v.invoice_id = i.id)
             FROM orders o
             JOIN customers c ON c.id = o.customer_id
             LEFT JOIN invoices i ON i.order_id = o.id
             WHERE 1 = 1",
        );
        let mut args: Vec<Value> = Vec::new();
        let search = filter.search.trim();
        if !search.is_empty() {
            args.push(Value::Text(format!("%{search}%")));
            let n = args.len();
            sql.push_str(&format!(
                " AND (o.order_no LIKE ?{n} OR c.name LIKE ?{n} OR i.invoice_no LIKE ?{n})"
            ));
        }
        if let Some(status) = filter.status {
            args.push(Value::Text(status.as_str().into()));
            sql.push_str(&format!(" AND o.status = ?{}", args.len()));
        }
        if let Some(cid) = filter.customer_id {
            args.push(Value::Integer(cid));
            sql.push_str(&format!(" AND o.customer_id = ?{}", args.len()));
        }
        if let Some(from) = filter.from.as_deref().filter(|s| !s.trim().is_empty()) {
            args.push(Value::Text(from.trim().into()));
            sql.push_str(&format!(" AND o.order_date >= ?{}", args.len()));
        }
        if let Some(to) = filter.to.as_deref().filter(|s| !s.trim().is_empty()) {
            args.push(Value::Text(to.trim().into()));
            sql.push_str(&format!(" AND o.order_date <= ?{}", args.len()));
        }
        sql.push_str(" ORDER BY o.order_date DESC, o.id DESC");
        if let Some(limit) = filter.limit {
            sql.push_str(&format!(" LIMIT {limit}"));
        }

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(args), |r| {
            let status: String = r.get(4)?;
            Ok(OrderSummary {
                id: r.get(0)?,
                order_no: r.get(1)?,
                customer_id: r.get(2)?,
                customer_name: r.get(3)?,
                status: OrderStatus::parse(&status).unwrap_or(OrderStatus::Draft),
                order_date: r.get(5)?,
                due_date: r.get(6)?,
                subtotal_cents: r.get(7)?,
                tax_cents: r.get(8)?,
                total_cents: r.get(9)?,
                invoice_no: r.get(10)?,
                invoice_versions: r.get(11)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn find(&self, id: i64) -> Result<Option<Order>> {
        let order = self
            .conn
            .query_row(
                "SELECT o.order_no, o.customer_id, c.name, o.template_id, o.status, o.order_date,
                        o.due_date, o.notes, o.discount_cents, o.tax_rate, o.created_at, o.updated_at,
                        i.id, i.invoice_no
                 FROM orders o
                 JOIN customers c ON c.id = o.customer_id
                 LEFT JOIN invoices i ON i.order_id = o.id
                 WHERE o.id = ?1",
                [id],
                |r| {
                    let status: String = r.get(4)?;
                    let discount: i64 = r.get(8)?;
                    Ok(Order {
                        id,
                        order_no: r.get(0)?,
                        customer_id: r.get(1)?,
                        customer_name: r.get(2)?,
                        template_id: r.get(3)?,
                        status: OrderStatus::parse(&status).unwrap_or(OrderStatus::Draft),
                        order_date: r.get(5)?,
                        due_date: r.get(6)?,
                        notes: r.get(7)?,
                        tax_rate: r.get(9)?,
                        items: Vec::new(),
                        totals: Totals {
                            discount_cents: discount,
                            ..Default::default()
                        },
                        created_at: r.get(10)?,
                        updated_at: r.get(11)?,
                        invoice_id: r.get(12)?,
                        invoice_no: r.get(13)?,
                    })
                },
            )
            .optional()?;
        let Some(mut order) = order else {
            return Ok(None);
        };
        order.items = self.items(id)?;
        order.totals = Totals::compute(&order.items, order.totals.discount_cents, order.tax_rate);
        Ok(Some(order))
    }

    pub(crate) fn insert(
        &self,
        order_no: &str,
        input: &OrderInput,
        totals: &Totals,
        now: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO orders (order_no, customer_id, template_id, status, order_date, due_date, notes,
                                 discount_cents, tax_rate, subtotal_cents, tax_cents, total_cents,
                                 created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
            params![
                order_no,
                input.customer_id,
                input.template_id,
                input.status.as_str(),
                input.order_date.trim(),
                input.due_date.trim(),
                input.notes.trim(),
                totals.discount_cents,
                input.tax_rate,
                totals.subtotal_cents,
                totals.tax_cents,
                totals.total_cents,
                now
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub(crate) fn update(
        &self,
        id: i64,
        input: &OrderInput,
        totals: &Totals,
        now: &str,
    ) -> Result<usize> {
        Ok(self.conn.execute(
            "UPDATE orders SET customer_id = ?1, template_id = ?2, status = ?3, order_date = ?4,
                    due_date = ?5, notes = ?6, discount_cents = ?7, tax_rate = ?8,
                    subtotal_cents = ?9, tax_cents = ?10, total_cents = ?11, updated_at = ?12
             WHERE id = ?13",
            params![
                input.customer_id,
                input.template_id,
                input.status.as_str(),
                input.order_date.trim(),
                input.due_date.trim(),
                input.notes.trim(),
                totals.discount_cents,
                input.tax_rate,
                totals.subtotal_cents,
                totals.tax_cents,
                totals.total_cents,
                now,
                id
            ],
        )?)
    }

    pub(crate) fn insert_items(&self, order_id: i64, items: &[OrderItem]) -> Result<()> {
        let mut stmt = self.conn.prepare(
            "INSERT INTO order_items (order_id, position, description, quantity, unit_price_cents,
                                      item_id, batch_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for (pos, item) in items.iter().enumerate() {
            stmt.execute(params![
                order_id,
                pos as i64,
                item.description.trim(),
                item.quantity,
                item.unit_price_cents,
                item.item_id,
                item.batch_id
            ])?;
        }
        Ok(())
    }

    pub(crate) fn delete_items(&self, order_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM order_items WHERE order_id = ?1", [order_id])?;
        Ok(())
    }

    pub(crate) fn set_status(&self, id: i64, status: OrderStatus, now: &str) -> Result<usize> {
        Ok(self.conn.execute(
            "UPDATE orders SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![status.as_str(), now, id],
        )?)
    }

    pub(crate) fn has_invoice(&self, id: i64) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM invoices WHERE order_id = ?1)",
            [id],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn delete(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM orders WHERE id = ?1", [id])?;
        Ok(())
    }

    fn items(&self, order_id: i64) -> Result<Vec<OrderItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT description, quantity, unit_price_cents, item_id, batch_id FROM order_items WHERE order_id = ?1 ORDER BY position",
        )?;
        let rows = stmt.query_map([order_id], |r| {
            Ok(OrderItem {
                description: r.get(0)?,
                quantity: r.get(1)?,
                unit_price_cents: r.get(2)?,
                item_id: r.get(3)?,
                batch_id: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
