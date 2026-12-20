use super::{Color, Image, ModelRc, SharedString};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrderRow {
    pub id: i32,
    pub order_no: SharedString,
    pub customer: SharedString,
    pub date: SharedString,
    pub due: SharedString,

    pub status: SharedString,
    pub status_label: SharedString,
    pub overdue: bool,
    pub total: SharedString,
    pub invoice_no: SharedString,
    pub versions: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CustomerRow {
    pub id: i32,
    pub name: SharedString,
    pub initials: SharedString,
    pub email: SharedString,
    pub phone: SharedString,
    pub address: SharedString,
    pub orders: i32,
    pub billed: SharedString,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TemplateRow {
    pub id: i32,
    pub name: SharedString,
    pub business: SharedString,
    pub prefix: SharedString,
    pub currency: SharedString,
    pub tax: SharedString,
    pub accent: Color,
    pub is_default: bool,
    pub updated: SharedString,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InvoiceRow {
    pub id: i32,
    pub invoice_no: SharedString,
    pub order_id: i32,
    pub order_no: SharedString,
    pub customer: SharedString,
    pub status: SharedString,
    pub status_label: SharedString,
    pub version: i32,
    pub total: SharedString,
    pub updated: SharedString,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VersionRow {
    pub id: i32,
    pub version: i32,
    pub created: SharedString,
    pub total: SharedString,
    pub note: SharedString,
    pub latest: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemRow {
    pub description: SharedString,
    pub quantity: SharedString,
    pub price: SharedString,
    pub amount: SharedString,

    pub item_index: i32,
    pub has_batches: bool,
    pub batch_choices: ModelRc<SharedString>,
    pub batch_index: i32,

    pub note: SharedString,

    pub pick: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CatalogRow {
    pub id: i32,
    pub name: SharedString,
    pub initials: SharedString,
    pub sku: SharedString,
    pub price: SharedString,
    pub stock: SharedString,

    pub stock_tone: SharedString,
    pub batches: i32,
    pub image: Image,
    pub has_image: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatchRow {
    pub id: i32,
    pub batch_no: SharedString,
    pub received: SharedString,
    pub expiry: SharedString,
    pub expired: bool,
    pub cost: SharedString,
    pub price: SharedString,
    pub quantity: SharedString,
    pub used: SharedString,
    pub available: SharedString,
    pub empty: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kpi {
    pub label: SharedString,
    pub value: SharedString,
    pub hint: SharedString,

    pub tone: SharedString,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bar {
    pub label: SharedString,
    pub value: SharedString,

    pub ratio: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NameTotal {
    pub name: SharedString,
    pub detail: SharedString,
    pub total: SharedString,
    pub ratio: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileRow {
    pub name: SharedString,
    pub detail: SharedString,

    pub folder: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DriveBackupRow {
    pub name: SharedString,

    pub detail: SharedString,
}
