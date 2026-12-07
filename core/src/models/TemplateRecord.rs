use crate::models::InvoiceTemplate;

#[derive(Debug, Clone)]
pub struct TemplateRecord {
    pub id: i64,
    pub is_default: bool,
    pub updated_at: String,
    pub xml: String,
    pub template: InvoiceTemplate,
}
