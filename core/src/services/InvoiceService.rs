use rusqlite::Connection;

use crate::dto::{GeneratedInvoice, InvoiceSummary};
use crate::libraries::{Clock, CoreError, PdfRenderer, Result};
use crate::models::{CustomerSnapshot, InvoiceSnapshot, InvoiceVersion, OrderStatus};
use crate::repositories::{InvoiceRepository, SettingRepository};
use crate::services::{CustomerService, OrderService, TemplateService};

pub struct InvoiceService<'a> {
    conn: &'a Connection,
}

impl<'a> InvoiceService<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn generate(&self, order_id: i64, note: &str) -> Result<GeneratedInvoice> {
        let order = OrderService::new(self.conn).get(order_id)?;
        if order.status == OrderStatus::Cancelled {
            return CoreError::invalid("Cancelled orders can't be invoiced.");
        }
        let customer = CustomerService::new(self.conn).get(order.customer_id)?;
        let templates = TemplateService::new(self.conn);
        let template = match order.template_id {
            Some(id) => templates.get(id)?,
            None => templates.get_default()?,
        }
        .template;

        let tx = self.conn.unchecked_transaction()?;
        let status = if order.status == OrderStatus::Draft {
            OrderService::new(&tx).set_status(order_id, OrderStatus::Confirmed)?;
            OrderStatus::Confirmed
        } else {
            order.status
        };

        let invoices = InvoiceRepository::new(&tx);
        let (invoice_id, invoice_no) = match invoices.find_for_order(order_id)? {
            Some(found) => found,
            None => {
                let no = SettingRepository::new(&tx)
                    .next_number("seq.invoice", &template.settings.invoice_prefix)?;
                let id = invoices.insert(order_id, &no, &Clock::now_string())?;
                (id, no)
            }
        };

        let latest = invoices.latest_version(invoice_id)?;
        let version = latest.as_ref().map_or(1, |(v, _)| v + 1);

        let snapshot = InvoiceSnapshot {
            invoice_no,
            version,
            issue_date: Clock::today_string(),
            due_date: order.due_date.clone(),
            order_no: order.order_no.clone(),
            order_date: order.order_date.clone(),
            status,
            customer: CustomerSnapshot {
                name: customer.name,
                email: customer.email,
                phone: customer.phone,
                address: customer.address,
            },
            items: order.items.clone(),
            tax_rate: order.tax_rate,
            totals: order.totals,
            notes: order.notes.clone(),
            template,
        };

        if let Some((v, json)) = &latest
            && let Ok(prev) = serde_json::from_str::<InvoiceSnapshot>(json)
            && prev.same_content(&snapshot)
        {
            return CoreError::invalid(format!(
                "Nothing has changed since version {v}. Download that version instead."
            ));
        }

        let version_id = invoices.insert_version(
            invoice_id,
            version,
            &serde_json::to_string(&snapshot)?,
            snapshot.totals.total_cents,
            note.trim(),
            &Clock::now_string(),
        )?;
        tx.commit()?;
        Ok(GeneratedInvoice {
            invoice_id,
            version_id,
            snapshot,
        })
    }

    pub fn list(&self, search: &str) -> Result<Vec<InvoiceSummary>> {
        InvoiceRepository::new(self.conn).search(search)
    }

    pub fn versions(&self, invoice_id: i64) -> Result<Vec<InvoiceVersion>> {
        InvoiceRepository::new(self.conn).versions(invoice_id)
    }

    pub fn invoice_for_order(&self, order_id: i64) -> Result<Option<i64>> {
        InvoiceRepository::new(self.conn).id_for_order(order_id)
    }

    pub fn load_version(&self, version_id: i64) -> Result<InvoiceSnapshot> {
        let json = InvoiceRepository::new(self.conn)
            .snapshot_json(version_id)?
            .ok_or(CoreError::NotFound("Invoice version"))?;
        Ok(serde_json::from_str(&json)?)
    }

    pub fn latest_version_id(&self, invoice_id: i64) -> Result<i64> {
        InvoiceRepository::new(self.conn)
            .latest_version_id(invoice_id)?
            .ok_or(CoreError::NotFound("Invoice version"))
    }

    pub fn render_pdf(snapshot: &InvoiceSnapshot) -> Result<Vec<u8>> {
        PdfRenderer::render_invoice(snapshot)
    }
}
