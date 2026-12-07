use rusqlite::{Connection, OptionalExtension, params};

use crate::dto::InvoiceSummary;
use crate::libraries::Result;
use crate::models::{InvoiceVersion, OrderStatus};

pub(crate) struct InvoiceRepository<'a> {
    conn: &'a Connection,
}

impl<'a> InvoiceRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub(crate) fn find_for_order(&self, order_id: i64) -> Result<Option<(i64, String)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, invoice_no FROM invoices WHERE order_id = ?1",
                [order_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    pub(crate) fn id_for_order(&self, order_id: i64) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM invoices WHERE order_id = ?1",
                [order_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub(crate) fn insert(&self, order_id: i64, invoice_no: &str, now: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO invoices (order_id, invoice_no, created_at) VALUES (?1, ?2, ?3)",
            params![order_id, invoice_no, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub(crate) fn latest_version(&self, invoice_id: i64) -> Result<Option<(i64, String)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT version, snapshot_json FROM invoice_versions WHERE invoice_id = ?1
                 ORDER BY version DESC LIMIT 1",
                [invoice_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    pub(crate) fn insert_version(
        &self,
        invoice_id: i64,
        version: i64,
        snapshot_json: &str,
        total_cents: i64,
        note: &str,
        now: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO invoice_versions (invoice_id, version, snapshot_json, total_cents, note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![invoice_id, version, snapshot_json, total_cents, note, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub(crate) fn search(&self, text: &str) -> Result<Vec<InvoiceSummary>> {
        let pattern = format!("%{}%", text.trim());
        let mut stmt = self.conn.prepare(
            "SELECT i.id, i.invoice_no, o.id, o.order_no, c.name, o.status,
                    v.version, v.total_cents, v.created_at
             FROM invoices i
             JOIN orders o ON o.id = i.order_id
             JOIN customers c ON c.id = o.customer_id
             JOIN invoice_versions v ON v.invoice_id = i.id
                  AND v.version = (SELECT MAX(version) FROM invoice_versions WHERE invoice_id = i.id)
             WHERE i.invoice_no LIKE ?1 OR o.order_no LIKE ?1 OR c.name LIKE ?1
             ORDER BY v.created_at DESC, i.id DESC",
        )?;
        let rows = stmt.query_map([pattern], |r| {
            let status: String = r.get(5)?;
            Ok(InvoiceSummary {
                id: r.get(0)?,
                invoice_no: r.get(1)?,
                order_id: r.get(2)?,
                order_no: r.get(3)?,
                customer_name: r.get(4)?,
                status: OrderStatus::parse(&status).unwrap_or(OrderStatus::Confirmed),
                latest_version: r.get(6)?,
                latest_total_cents: r.get(7)?,
                updated_at: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn versions(&self, invoice_id: i64) -> Result<Vec<InvoiceVersion>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, version, total_cents, note, created_at FROM invoice_versions
             WHERE invoice_id = ?1 ORDER BY version DESC",
        )?;
        let rows = stmt.query_map([invoice_id], |r| {
            Ok(InvoiceVersion {
                id: r.get(0)?,
                version: r.get(1)?,
                total_cents: r.get(2)?,
                note: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn snapshot_json(&self, version_id: i64) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT snapshot_json FROM invoice_versions WHERE id = ?1",
                [version_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub(crate) fn latest_version_id(&self, invoice_id: i64) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM invoice_versions WHERE invoice_id = ?1 ORDER BY version DESC LIMIT 1",
                [invoice_id],
                |r| r.get(0),
            )
            .optional()?)
    }
}
