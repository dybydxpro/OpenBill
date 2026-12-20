use crate::models::InvoiceSnapshot;

pub struct GeneratedInvoice {
    pub invoice_id: i64,
    pub version_id: i64,
    pub snapshot: InvoiceSnapshot,
}
