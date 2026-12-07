use rusqlite::{Connection, params};

use crate::libraries::{Clock, Result};
use crate::models::InvoiceTemplate;

pub(crate) struct Seeder;

impl Seeder {
    pub(crate) fn run(conn: &Connection) -> Result<()> {
        let has_any: bool =
            conn.query_row("SELECT EXISTS(SELECT 1 FROM templates)", [], |r| r.get(0))?;
        if !has_any {
            let template = InvoiceTemplate::default();
            conn.execute(
                "INSERT INTO templates (name, xml, is_default, created_at, updated_at)
                 VALUES (?1, ?2, 1, ?3, ?3)",
                params![
                    template.name.trim(),
                    template.to_xml()?,
                    Clock::now_string()
                ],
            )?;
        }
        Ok(())
    }
}
