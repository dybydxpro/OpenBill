use rusqlite::Connection;

use crate::libraries::{Clock, CoreError, Result};
use crate::models::{InvoiceTemplate, TemplateRecord};
use crate::repositories::TemplateRepository;

pub struct TemplateService<'a> {
    conn: &'a Connection,
}

impl<'a> TemplateService<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn list(&self) -> Result<Vec<TemplateRecord>> {
        TemplateRepository::new(self.conn).all()
    }

    pub fn get(&self, id: i64) -> Result<TemplateRecord> {
        TemplateRepository::new(self.conn)
            .find(id)?
            .ok_or(CoreError::NotFound("Template"))
    }

    pub fn default_id(&self) -> Result<i64> {
        if let Some(id) = TemplateRepository::new(self.conn).default_id()? {
            return Ok(id);
        }
        let id = self.create(&InvoiceTemplate::default().to_xml()?)?;
        self.set_default(id)?;
        Ok(id)
    }

    pub fn get_default(&self) -> Result<TemplateRecord> {
        self.get(self.default_id()?)
    }

    pub fn create(&self, xml: &str) -> Result<i64> {
        let t = InvoiceTemplate::from_xml(xml)?;
        let templates = TemplateRepository::new(self.conn);
        let has_any = templates.any()?;
        templates.insert(t.name.trim(), xml, !has_any, &Clock::now_string())
    }

    pub fn update(&self, id: i64, xml: &str) -> Result<()> {
        let t = InvoiceTemplate::from_xml(xml)?;
        if TemplateRepository::new(self.conn).update(
            id,
            t.name.trim(),
            xml,
            &Clock::now_string(),
        )? == 0
        {
            return Err(CoreError::NotFound("Template"));
        }
        Ok(())
    }

    pub fn set_default(&self, id: i64) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let templates = TemplateRepository::new(&tx);
        templates.clear_default()?;
        if templates.mark_default(id)? == 0 {
            return Err(CoreError::NotFound("Template"));
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let templates = TemplateRepository::new(self.conn);
        if templates.count()? <= 1 {
            return CoreError::invalid("You need at least one template.");
        }
        let was_default = templates
            .is_default(id)?
            .ok_or(CoreError::NotFound("Template"))?;
        let tx = self.conn.unchecked_transaction()?;
        let in_tx = TemplateRepository::new(&tx);
        in_tx.delete(id)?;
        if was_default {
            in_tx.mark_oldest_default()?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn duplicate(&self, id: i64) -> Result<i64> {
        let mut t = self.get(id)?.template;
        t.name = format!("{} (copy)", t.name);
        self.create(&t.to_xml()?)
    }
}
