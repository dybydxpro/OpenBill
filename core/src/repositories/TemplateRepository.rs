use rusqlite::{Connection, OptionalExtension, params};

use crate::libraries::Result;
use crate::models::{InvoiceTemplate, TemplateRecord};

pub(crate) struct TemplateRepository<'a> {
    conn: &'a Connection,
}

impl<'a> TemplateRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub(crate) fn all(&self) -> Result<Vec<TemplateRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, is_default, updated_at, xml FROM templates ORDER BY is_default DESC, name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, bool>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, is_default, updated_at, xml) = row?;
            let template = InvoiceTemplate::from_xml(&xml).unwrap_or_default();
            out.push(TemplateRecord {
                id,
                is_default,
                updated_at,
                xml,
                template,
            });
        }
        Ok(out)
    }

    pub(crate) fn find(&self, id: i64) -> Result<Option<TemplateRecord>> {
        let row: Option<(bool, String, String)> = self
            .conn
            .query_row(
                "SELECT is_default, updated_at, xml FROM templates WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((is_default, updated_at, xml)) = row else {
            return Ok(None);
        };
        let template = InvoiceTemplate::from_xml(&xml)?;
        Ok(Some(TemplateRecord {
            id,
            is_default,
            updated_at,
            xml,
            template,
        }))
    }

    pub(crate) fn default_id(&self) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM templates ORDER BY is_default DESC, id LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub(crate) fn any(&self) -> Result<bool> {
        Ok(self
            .conn
            .query_row("SELECT EXISTS(SELECT 1 FROM templates)", [], |r| r.get(0))?)
    }

    pub(crate) fn count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM templates", [], |r| r.get(0))?)
    }

    pub(crate) fn is_default(&self, id: i64) -> Result<Option<bool>> {
        Ok(self
            .conn
            .query_row(
                "SELECT is_default FROM templates WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub(crate) fn insert(&self, name: &str, xml: &str, is_default: bool, now: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO templates (name, xml, is_default, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![name, xml, is_default, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub(crate) fn update(&self, id: i64, name: &str, xml: &str, now: &str) -> Result<usize> {
        Ok(self.conn.execute(
            "UPDATE templates SET name = ?1, xml = ?2, updated_at = ?3 WHERE id = ?4",
            params![name, xml, now, id],
        )?)
    }

    pub(crate) fn clear_default(&self) -> Result<()> {
        self.conn
            .execute("UPDATE templates SET is_default = 0", [])?;
        Ok(())
    }

    pub(crate) fn mark_default(&self, id: i64) -> Result<usize> {
        Ok(self
            .conn
            .execute("UPDATE templates SET is_default = 1 WHERE id = ?1", [id])?)
    }

    pub(crate) fn mark_oldest_default(&self) -> Result<()> {
        self.conn.execute(
            "UPDATE templates SET is_default = 1 WHERE id = (SELECT MIN(id) FROM templates)",
            [],
        )?;
        Ok(())
    }

    pub(crate) fn delete(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM templates WHERE id = ?1", [id])?;
        Ok(())
    }
}
