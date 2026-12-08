use app_core::libraries::Money;
use app_core::models::{InvoiceSnapshot, OrderStatus};
use slint::ComponentHandle;

use crate::libraries::ViewMapper;
use crate::models::Ctx;
use crate::{InvoiceDoc, ItemRow};

pub(crate) struct InvoicePreviewViewModel;

impl InvoicePreviewViewModel {
    fn join_lines(lines: impl IntoIterator<Item = String>) -> String {
        lines
            .into_iter()
            .filter(|l| !l.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(crate) fn show(ctx: &Ctx, snap: &InvoiceSnapshot, version_id: i64) {
        let t = &snap.template;
        let sym = t.settings.currency_symbol.as_str();
        let money = |c: i64| Money::format(c, sym);

        let ui = ctx.ui();
        let d = ui.global::<InvoiceDoc>();
        d.set_version_id(version_id as i32);
        d.set_file_name(snap.file_name().into());
        if let Some(c) = ViewMapper::hex_color(&t.settings.accent_color) {
            d.set_accent(c);
        }
        match ViewMapper::logo_image(&t.business.logo) {
            Some(img) => {
                d.set_logo(img);
                d.set_has_logo(true);
            }
            None => {
                d.set_logo(Default::default());
                d.set_has_logo(false);
            }
        }
        d.set_business_name(t.business.name.as_str().into());
        d.set_business_details(
            Self::join_lines(t.business.address.lines().map(str::to_string).chain([
                t.business.phone.clone(),
                t.business.email.clone(),
                t.business.website.clone(),
                if t.business.tax_id.trim().is_empty() {
                    String::new()
                } else {
                    format!("Tax ID: {}", t.business.tax_id)
                },
            ]))
            .into(),
        );
        d.set_title(t.settings.title.as_str().into());

        let mut meta = vec![
            ("Invoice no.", snap.invoice_no.clone()),
            ("Issue date", snap.issue_date.clone()),
            ("Due date", snap.due_date.clone()),
            ("Order no.", snap.order_no.clone()),
        ];
        if snap.version > 1 {
            meta.push(("Revision", snap.version.to_string()));
        }
        d.set_meta_labels(ViewMapper::strings(meta.iter().map(|(l, _)| l.to_string())));
        d.set_meta_values(ViewMapper::strings(meta.into_iter().map(|(_, v)| v)));
        d.set_paid(snap.status == OrderStatus::Paid);

        d.set_customer_name(snap.customer.name.as_str().into());
        d.set_customer_details(
            Self::join_lines(
                snap.customer
                    .address
                    .lines()
                    .map(str::to_string)
                    .chain([snap.customer.phone.clone(), snap.customer.email.clone()]),
            )
            .into(),
        );
        d.set_items(ViewMapper::model(
            snap.items
                .iter()
                .map(|i| ItemRow {
                    description: i.description.as_str().into(),
                    quantity: Money::format_quantity(i.quantity).into(),
                    price: money(i.unit_price_cents).into(),
                    amount: money(i.line_total_cents()).into(),
                    ..Default::default()
                })
                .collect(),
        ));

        d.set_subtotal(money(snap.totals.subtotal_cents).into());
        d.set_has_discount(snap.totals.discount_cents > 0);
        d.set_discount(format!("-{}", money(snap.totals.discount_cents)).into());
        d.set_has_tax(snap.tax_rate > 0.0 || snap.totals.tax_cents != 0);
        d.set_tax_label(
            format!(
                "{} ({}%)",
                t.settings.tax_label,
                Money::format_percent(snap.tax_rate)
            )
            .into(),
        );
        d.set_tax(money(snap.totals.tax_cents).into());
        let code = t.settings.currency_code.trim();
        d.set_total(
            if code.is_empty() {
                money(snap.totals.total_cents)
            } else {
                format!("{} {code}", money(snap.totals.total_cents))
            }
            .into(),
        );
        d.set_notes(snap.notes.as_str().into());
        d.set_payment(t.footer.payment_instructions.as_str().into());
        d.set_terms(t.footer.terms.as_str().into());
        d.set_footer_note(t.footer.notes.as_str().into());
        d.set_visible(true);
    }

    pub(crate) fn close(ctx: &Ctx) {
        ctx.ui().global::<InvoiceDoc>().set_visible(false);
    }
}
