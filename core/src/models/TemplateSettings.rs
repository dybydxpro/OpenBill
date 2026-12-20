use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct TemplateSettings {
    pub title: String,
    pub currency_code: String,
    pub currency_symbol: String,
    pub invoice_prefix: String,
    pub tax_label: String,
    pub default_tax_rate: f64,
    pub payment_terms_days: u32,
    pub accent_color: String,
}

impl Default for TemplateSettings {
    fn default() -> Self {
        Self {
            title: "INVOICE".into(),
            currency_code: "USD".into(),
            currency_symbol: "$".into(),
            invoice_prefix: "INV-".into(),
            tax_label: "Tax".into(),
            default_tax_rate: 0.0,
            payment_terms_days: 14,
            accent_color: "#171717".into(),
        }
    }
}
