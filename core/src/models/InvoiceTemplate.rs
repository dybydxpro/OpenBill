use quick_xml::events::Event;
use serde::{Deserialize, Serialize};

use crate::libraries::{CoreError, FieldErrors, HexColor, Result};
use crate::models::{Business, Footer, TemplateSettings};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename = "invoice-template", rename_all = "kebab-case")]
pub struct InvoiceTemplate {
    #[serde(rename = "@version", default = "InvoiceTemplate::format_version")]
    pub version: u32,
    pub name: String,
    pub business: Business,
    #[serde(default)]
    pub settings: TemplateSettings,
    #[serde(default)]
    pub footer: Footer,
}

impl Default for InvoiceTemplate {
    fn default() -> Self {
        Self {
            version: Self::FORMAT_VERSION,
            name: "Standard".into(),
            business: Business {
                name: "My Business".into(),
                address: "123 Main Street\nYour City".into(),
                phone: String::new(),
                email: String::new(),
                website: String::new(),
                tax_id: String::new(),
                logo: String::new(),
            },
            settings: TemplateSettings::default(),
            footer: Footer {
                notes: "Thank you for your business!".into(),
                terms: "Payment is due within 14 days of the invoice date.".into(),
                payment_instructions: String::new(),
            },
        }
    }
}

impl InvoiceTemplate {
    pub const ROOT_ELEMENT: &'static str = "invoice-template";
    pub const FORMAT_VERSION: u32 = 1;

    fn format_version() -> u32 {
        Self::FORMAT_VERSION
    }

    pub fn validate(&self) -> Result<()> {
        let mut errors = FieldErrors::default();
        if self.name.trim().is_empty() {
            errors.add("name", "Give the template a name, e.g. Standard.");
        }
        if self.business.name.trim().is_empty() {
            errors.add("business-name", "Enter your business name.");
        }
        let s = &self.settings;
        if s.title.trim().is_empty() {
            errors.add("title", "Enter a document title, e.g. INVOICE.");
        }
        if s.currency_symbol.trim().is_empty() || s.currency_symbol.chars().count() > 6 {
            errors.add("currency-symbol", "Use 1 to 6 characters, e.g. $ or Rs.");
        }
        let prefix_ok = !s.invoice_prefix.is_empty()
            && s.invoice_prefix.len() <= 12
            && s.invoice_prefix
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '/'));
        if !prefix_ok {
            errors.add("prefix", "Use 1 to 12 letters, digits, '-', '_' or '/'.");
        }
        if !(0.0..=100.0).contains(&s.default_tax_rate) {
            errors.add("tax-rate", "Enter a tax rate from 0 to 100.");
        }
        if s.payment_terms_days > 365 {
            errors.add("terms-days", "Enter 365 days or fewer.");
        }
        if HexColor::parse(&s.accent_color).is_none() {
            errors.add("accent", "Use a colour code like #171717.");
        }
        errors.finish()
    }

    pub fn to_xml(&self) -> Result<String> {
        let mut body = String::new();
        let mut ser = quick_xml::se::Serializer::new(&mut body);
        ser.indent(' ', 2);
        self.serialize(ser)
            .map_err(|e| CoreError::Xml(e.to_string()))?;
        Ok(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!-- OpenBill invoice template. Edit the values, keep the element names. -->\n\
             {body}\n"
        ))
    }

    pub fn from_xml(xml: &str) -> Result<Self> {
        Self::check_root(xml)?;
        let t: InvoiceTemplate =
            quick_xml::de::from_str(xml).map_err(|e| CoreError::Xml(e.to_string()))?;
        if t.version > Self::FORMAT_VERSION {
            return Err(CoreError::Xml(format!(
                "template format version {} is newer than this app supports ({})",
                t.version,
                Self::FORMAT_VERSION
            )));
        }
        t.validate()?;
        Ok(t)
    }

    fn check_root(xml: &str) -> Result<()> {
        let mut reader = quick_xml::Reader::from_str(xml);
        loop {
            match reader.read_event() {
                Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                    let name = e.name().0.to_string();
                    return if name == Self::ROOT_ELEMENT {
                        Ok(())
                    } else {
                        Err(CoreError::Xml(format!(
                            "root element must be <{}>, found <{name}>",
                            Self::ROOT_ELEMENT
                        )))
                    };
                }
                Ok(Event::Eof) => return Err(CoreError::Xml("the document is empty".into())),
                Err(e) => return Err(CoreError::Xml(e.to_string())),
                Ok(_) => {}
            }
        }
    }
}
