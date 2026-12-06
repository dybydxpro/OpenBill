//! Core data -> Slint structs.

use app_core::customer_service::Customer;
use app_core::item_service::{Batch, Item};
use app_core::money::format_quantity;
use app_core::db::today_string;
use app_core::invoice_service::{InvoiceSummary, InvoiceVersion};
use app_core::money::format_money;
use app_core::order_service::OrderSummary;
use app_core::template_service::{TemplateRecord, parse_hex_color};
use slint::{Color, ModelRc, SharedString, VecModel};

use crate::{BatchRow, CatalogRow, CustomerRow, InvoiceRow, OrderRow, TemplateRow, VersionRow};

pub fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

pub fn strings<I: IntoIterator<Item = S>, S: Into<SharedString>>(
    items: I,
) -> ModelRc<SharedString> {
    model(items.into_iter().map(Into::into).collect())
}

pub fn order_row(o: &OrderSummary, symbol: &str, today: &str) -> OrderRow {
    OrderRow {
        id: o.id as i32,
        order_no: o.order_no.as_str().into(),
        customer: o.customer_name.as_str().into(),
        date: o.order_date.as_str().into(),
        due: o.due_date.as_str().into(),
        status: o.status.as_str().into(),
        status_label: o.status.label().into(),
        overdue: o.is_overdue(today),
        total: format_money(o.total_cents, symbol).into(),
        invoice_no: o.invoice_no.clone().unwrap_or_default().into(),
        versions: o.invoice_versions as i32,
    }
}

pub fn order_rows(list: &[OrderSummary], symbol: &str) -> Vec<OrderRow> {
    let today = today_string();
    list.iter().map(|o| order_row(o, symbol, &today)).collect()
}

pub fn initials(name: &str) -> String {
    let mut words = name.split_whitespace().filter_map(|w| w.chars().next());
    let first = words.next();
    let second = words.next();
    [first, second]
        .into_iter()
        .flatten()
        .flat_map(char::to_uppercase)
        .collect()
}

pub fn customer_row(c: &Customer, symbol: &str) -> CustomerRow {
    CustomerRow {
        id: c.id as i32,
        name: c.name.as_str().into(),
        initials: initials(&c.name).into(),
        email: c.email.as_str().into(),
        phone: c.phone.as_str().into(),
        address: c.address.as_str().into(),
        orders: c.order_count as i32,
        billed: format_money(c.billed_cents, symbol).into(),
    }
}

pub fn hex_color(hex: &str) -> Option<Color> {
    parse_hex_color(hex).map(|(r, g, b)| Color::from_rgb_u8(r, g, b))
}

pub fn template_row(t: &TemplateRecord) -> TemplateRow {
    let s = &t.template.settings;
    TemplateRow {
        id: t.id as i32,
        name: t.template.name.as_str().into(),
        business: t.template.business.name.as_str().into(),
        prefix: s.invoice_prefix.as_str().into(),
        currency: format!("{} {}", s.currency_symbol, s.currency_code)
            .trim()
            .into(),
        tax: format!(
            "{} {}%",
            s.tax_label,
            app_core::money::format_percent(s.default_tax_rate)
        )
        .into(),
        accent: hex_color(&s.accent_color).unwrap_or(Color::from_rgb_u8(79, 70, 229)),
        is_default: t.is_default,
        updated: t.updated_at.get(..10).unwrap_or(&t.updated_at).into(),
    }
}

pub fn invoice_row(i: &InvoiceSummary, symbol: &str) -> InvoiceRow {
    InvoiceRow {
        id: i.id as i32,
        invoice_no: i.invoice_no.as_str().into(),
        order_id: i.order_id as i32,
        order_no: i.order_no.as_str().into(),
        customer: i.customer_name.as_str().into(),
        status: i.status.as_str().into(),
        status_label: i.status.label().into(),
        version: i.latest_version as i32,
        total: format_money(i.latest_total_cents, symbol).into(),
        updated: short_time(&i.updated_at).into(),
    }
}

pub fn version_rows(versions: &[InvoiceVersion], symbol: &str) -> Vec<VersionRow> {
    versions
        .iter()
        .enumerate()
        .map(|(i, v)| VersionRow {
            id: v.id as i32,
            version: v.version as i32,
            created: short_time(&v.created_at).into(),
            total: format_money(v.total_cents, symbol).into(),
            note: v.note.as_str().into(),
            latest: i == 0,
        })
        .collect()
}

/// `2026-11-24 13:05:09` -> `2026-11-24 13:05`
pub fn short_time(s: &str) -> String {
    s.get(..16).unwrap_or(s).to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn initials() {
        assert_eq!(super::initials("ocean view hotel"), "OV");
        assert_eq!(super::initials("Acme"), "A");
        assert_eq!(super::initials(""), "");
    }
}

/// A stored template logo as a Slint image; `None` if there is none.
pub fn logo_image(stored: &str) -> Option<slint::Image> {
    let px = app_core::logo_service::decode(stored)?;
    let buffer = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
        &px.rgb, px.width, px.height,
    );
    Some(slint::Image::from_rgb8(buffer))
}

/// `12` + `kg` -> `12 kg`
pub fn quantity_with_unit(quantity: f64, unit: &str) -> String {
    format!("{} {unit}", format_quantity(quantity)).trim().to_string()
}

pub fn catalog_row(i: &Item, symbol: &str) -> CatalogRow {
    let (stock, tone) = if i.batch_count == 0 {
        ("Not tracked".to_string(), "none")
    } else if i.stock <= 0.0 {
        ("Out of stock".to_string(), "out")
    } else {
        (format!("{} in stock", quantity_with_unit(i.stock, &i.unit)), "ok")
    };
    let image = logo_image(&i.image);
    CatalogRow {
        id: i.id as i32,
        name: i.name.as_str().into(),
        initials: initials(&i.name).into(),
        sku: i.sku.as_str().into(),
        price: format_money(i.price_cents, symbol).into(),
        stock: stock.into(),
        stock_tone: tone.into(),
        batches: i.batch_count as i32,
        has_image: image.is_some(),
        image: image.unwrap_or_default(),
    }
}

pub fn batch_row(b: &Batch, unit: &str, symbol: &str, today: &str) -> BatchRow {
    BatchRow {
        id: b.id as i32,
        batch_no: b.batch_no.as_str().into(),
        received: b.received_date.as_str().into(),
        expiry: b.expiry_date.as_str().into(),
        expired: b.is_expired(today),
        cost: format_money(b.cost_cents, symbol).into(),
        price: format_money(b.price_cents, symbol).into(),
        quantity: quantity_with_unit(b.quantity, unit).into(),
        used: quantity_with_unit(b.used, unit).into(),
        available: quantity_with_unit(b.available().max(0.0), unit).into(),
        empty: b.available() <= 0.0,
    }
}

/// A batch in the order form's drop-down: `B-0002 · exp 2026-06-01 · 12 kg left`.
pub fn batch_choice(b: &Batch, unit: &str, today: &str) -> String {
    let mut label = b.batch_no.clone();
    if !b.expiry_date.is_empty() {
        label.push_str(&format!(" · exp {}", b.expiry_date));
        if b.is_expired(today) {
            label.push_str(" (expired)");
        }
    }
    let left = b.available();
    if left > 0.0 {
        label.push_str(&format!(" · {} left", quantity_with_unit(left, unit)));
    } else {
        label.push_str(" · none left");
    }
    label
}
