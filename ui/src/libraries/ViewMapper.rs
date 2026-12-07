use app_core::dto::{InvoiceSummary, OrderSummary};
use app_core::libraries::{BackupRotation, Clock, HexColor, LogoImage, Money};
use app_core::models::{
    BackupTargetState, Batch, Customer, DriveFile, Frequency, InvoiceVersion, Item, TemplateRecord,
};
use chrono::{Local, NaiveDateTime};
use slint::{Color, ModelRc, SharedString, VecModel};

use crate::{BatchRow, CatalogRow, CustomerRow, InvoiceRow, OrderRow, TemplateRow, VersionRow};

pub(crate) struct ViewMapper;

impl ViewMapper {
    pub(crate) const TIME_FORMAT: &'static str = "%Y-%m-%d %H:%M:%S";

    pub(crate) fn nice_time(s: &str) -> String {
        if let Ok(t) = NaiveDateTime::parse_from_str(s, Self::TIME_FORMAT) {
            return t.format("%-d %b %Y, %H:%M").to_string();
        }
        if let Ok(t) = chrono::DateTime::parse_from_rfc3339(s) {
            return t
                .with_timezone(&Local)
                .format("%-d %b %Y, %H:%M")
                .to_string();
        }
        s.to_string()
    }

    pub(crate) fn backup_status_text(
        frequency: Frequency,
        state: &BackupTargetState,
        now: NaiveDateTime,
    ) -> (String, bool) {
        if let Some(error) = &state.last_error {
            return (format!("Last attempt failed: {error}"), true);
        }
        let Some(last) = &state.last_run else {
            return (
                "No automatic backup yet. The first one runs shortly.".into(),
                false,
            );
        };
        let next = NaiveDateTime::parse_from_str(last, Self::TIME_FORMAT)
            .ok()
            .and_then(|t| frequency.next_after(t));
        let next = match next {
            Some(t) if t > now => Self::nice_time(&t.format(Self::TIME_FORMAT).to_string()),
            _ => "soon".into(),
        };
        (
            format!("Last backup {}. Next: {next}.", Self::nice_time(last)),
            false,
        )
    }

    pub(crate) fn drive_detail(f: &DriveFile) -> String {
        let kind = if f.name.starts_with(BackupRotation::AUTO_PREFIX) {
            "automatic"
        } else {
            "saved by hand"
        };
        format!(
            "{} · {} · {kind}",
            Self::nice_time(&f.created_time),
            ViewMapper::human_size(f.size)
        )
    }

    pub(crate) fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
        ModelRc::new(VecModel::from(items))
    }

    pub(crate) fn strings<I: IntoIterator<Item = S>, S: Into<SharedString>>(
        items: I,
    ) -> ModelRc<SharedString> {
        Self::model(items.into_iter().map(Into::into).collect())
    }

    pub(crate) fn order_row(o: &OrderSummary, symbol: &str, today: &str) -> OrderRow {
        OrderRow {
            id: o.id as i32,
            order_no: o.order_no.as_str().into(),
            customer: o.customer_name.as_str().into(),
            date: o.order_date.as_str().into(),
            due: o.due_date.as_str().into(),
            status: o.status.as_str().into(),
            status_label: o.status.label().into(),
            overdue: o.is_overdue(today),
            total: Money::format(o.total_cents, symbol).into(),
            invoice_no: o.invoice_no.clone().unwrap_or_default().into(),
            versions: o.invoice_versions as i32,
        }
    }

    pub(crate) fn order_rows(list: &[OrderSummary], symbol: &str) -> Vec<OrderRow> {
        let today = Clock::today_string();
        list.iter()
            .map(|o| Self::order_row(o, symbol, &today))
            .collect()
    }

    pub(crate) fn initials(name: &str) -> String {
        let mut words = name.split_whitespace().filter_map(|w| w.chars().next());
        let first = words.next();
        let second = words.next();
        [first, second]
            .into_iter()
            .flatten()
            .flat_map(char::to_uppercase)
            .collect()
    }

    pub(crate) fn customer_row(c: &Customer, symbol: &str) -> CustomerRow {
        CustomerRow {
            id: c.id as i32,
            name: c.name.as_str().into(),
            initials: Self::initials(&c.name).into(),
            email: c.email.as_str().into(),
            phone: c.phone.as_str().into(),
            address: c.address.as_str().into(),
            orders: c.order_count as i32,
            billed: Money::format(c.billed_cents, symbol).into(),
        }
    }

    pub(crate) fn hex_color(hex: &str) -> Option<Color> {
        HexColor::parse(hex).map(|(r, g, b)| Color::from_rgb_u8(r, g, b))
    }

    pub(crate) fn template_row(t: &TemplateRecord) -> TemplateRow {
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
                Money::format_percent(s.default_tax_rate)
            )
            .into(),
            accent: Self::hex_color(&s.accent_color).unwrap_or(Color::from_rgb_u8(79, 70, 229)),
            is_default: t.is_default,
            updated: t.updated_at.get(..10).unwrap_or(&t.updated_at).into(),
        }
    }

    pub(crate) fn invoice_row(i: &InvoiceSummary, symbol: &str) -> InvoiceRow {
        InvoiceRow {
            id: i.id as i32,
            invoice_no: i.invoice_no.as_str().into(),
            order_id: i.order_id as i32,
            order_no: i.order_no.as_str().into(),
            customer: i.customer_name.as_str().into(),
            status: i.status.as_str().into(),
            status_label: i.status.label().into(),
            version: i.latest_version as i32,
            total: Money::format(i.latest_total_cents, symbol).into(),
            updated: Self::short_time(&i.updated_at).into(),
        }
    }

    pub(crate) fn version_rows(versions: &[InvoiceVersion], symbol: &str) -> Vec<VersionRow> {
        versions
            .iter()
            .enumerate()
            .map(|(i, v)| VersionRow {
                id: v.id as i32,
                version: v.version as i32,
                created: Self::short_time(&v.created_at).into(),
                total: Money::format(v.total_cents, symbol).into(),
                note: v.note.as_str().into(),
                latest: i == 0,
            })
            .collect()
    }

    pub(crate) fn short_time(s: &str) -> String {
        s.get(..16).unwrap_or(s).to_string()
    }

    pub(crate) fn logo_image(stored: &str) -> Option<slint::Image> {
        let px = LogoImage::decode(stored)?;
        let buffer = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
            &px.rgb, px.width, px.height,
        );
        Some(slint::Image::from_rgb8(buffer))
    }

    pub(crate) fn quantity_with_unit(quantity: f64, unit: &str) -> String {
        format!("{} {unit}", Money::format_quantity(quantity))
            .trim()
            .to_string()
    }

    pub(crate) fn catalog_row(i: &Item, symbol: &str) -> CatalogRow {
        let (stock, tone) = if i.batch_count == 0 {
            ("Not tracked".to_string(), "none")
        } else if i.stock <= 0.0 {
            ("Out of stock".to_string(), "out")
        } else {
            (
                format!("{} in stock", Self::quantity_with_unit(i.stock, &i.unit)),
                "ok",
            )
        };
        let image = Self::logo_image(&i.image);
        CatalogRow {
            id: i.id as i32,
            name: i.name.as_str().into(),
            initials: Self::initials(&i.name).into(),
            sku: i.sku.as_str().into(),
            price: Money::format(i.price_cents, symbol).into(),
            stock: stock.into(),
            stock_tone: tone.into(),
            batches: i.batch_count as i32,
            has_image: image.is_some(),
            image: image.unwrap_or_default(),
        }
    }

    pub(crate) fn batch_row(b: &Batch, unit: &str, symbol: &str, today: &str) -> BatchRow {
        BatchRow {
            id: b.id as i32,
            batch_no: b.batch_no.as_str().into(),
            received: b.received_date.as_str().into(),
            expiry: b.expiry_date.as_str().into(),
            expired: b.is_expired(today),
            cost: Money::format(b.cost_cents, symbol).into(),
            price: Money::format(b.price_cents, symbol).into(),
            quantity: Self::quantity_with_unit(b.quantity, unit).into(),
            used: Self::quantity_with_unit(b.used, unit).into(),
            available: Self::quantity_with_unit(b.available().max(0.0), unit).into(),
            empty: b.available() <= 0.0,
        }
    }

    pub(crate) fn batch_choice(b: &Batch, unit: &str, today: &str) -> String {
        let mut label = b.batch_no.clone();
        if !b.expiry_date.is_empty() {
            label.push_str(&format!(" · exp {}", b.expiry_date));
            if b.is_expired(today) {
                label.push_str(" (expired)");
            }
        }
        let left = b.available();
        if left > 0.0 {
            label.push_str(&format!(" · {} left", Self::quantity_with_unit(left, unit)));
        } else {
            label.push_str(" · none left");
        }
        label
    }

    pub(crate) fn compact_money(cents: i64, symbol: &str) -> String {
        let v = cents as f64 / 100.0;
        let (n, suffix) = if v.abs() >= 1_000_000.0 {
            (v / 1_000_000.0, "M")
        } else if v.abs() >= 1_000.0 {
            (v / 1_000.0, "k")
        } else {
            (v, "")
        };
        let num = if suffix.is_empty() {
            format!("{n:.0}")
        } else {
            format!("{n:.1}")
        };
        let num = num.trim_end_matches(".0").to_string();
        if symbol.chars().last().is_some_and(char::is_alphabetic) {
            format!("{symbol} {num}{suffix}")
        } else {
            format!("{symbol}{num}{suffix}")
        }
    }

    pub(crate) fn human_size(bytes: u64) -> String {
        match bytes {
            b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / (1 << 20) as f64),
            b if b >= 1 << 10 => format!("{:.0} KB", b as f64 / (1 << 10) as f64),
            b => format!("{b} B"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ViewMapper;

    #[test]
    fn initials() {
        assert_eq!(ViewMapper::initials("ocean view hotel"), "OV");
        assert_eq!(ViewMapper::initials("Acme"), "A");
        assert_eq!(ViewMapper::initials(""), "");
    }
}
