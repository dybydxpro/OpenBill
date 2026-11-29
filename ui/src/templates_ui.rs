//! Invoice templates: list, form/XML editor, import and export.

use app_core::money::{format_percent, parse_percent};
use app_core::template_service::{self, Business, Footer, InvoiceTemplate, TemplateSettings};
use app_core::{CoreError, FieldErrors, Result};
use slint::{ComponentHandle, SharedString};
use std::rc::Rc;

use crate::convert::{hex_color, logo_image, model, template_row};
use crate::ctx::Ctx;
use crate::{Api, AppState, TemplateForm, TemplatesState, files, forms, nav};

const XML_FILTER: (&str, &[&str]) = ("Invoice template (XML)", &["xml"]);

pub fn init(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    let api = ui.global::<Api>();

    let c = ctx.clone();
    api.on_new_template(move || {
        let t = InvoiceTemplate {
            name: "New template".into(),
            ..Default::default()
        };
        open_editor(&c, 0, &t);
    });
    let c = ctx.clone();
    api.on_edit_template(
        move |id| match c.with_conn(|conn| template_service::get(conn, id as i64)) {
            Ok(rec) => open_editor(&c, rec.id, &rec.template),
            Err(e) => c.fail(&e),
        },
    );
    let c = ctx.clone();
    api.on_duplicate_template(move |id| {
        match c.with_conn(|conn| template_service::duplicate(conn, id as i64)) {
            Ok(_) => {
                c.success("Template duplicated");
                refresh(&c);
            }
            Err(e) => c.fail(&e),
        }
    });
    let c = ctx.clone();
    api.on_default_template(move |id| {
        match c.with_conn(|conn| template_service::set_default(conn, id as i64)) {
            Ok(()) => {
                c.success("Default template updated");
                nav::refresh_business_name(&c);
                refresh(&c);
            }
            Err(e) => c.fail(&e),
        }
    });
    let c = ctx.clone();
    api.on_delete_template(move |id| {
        c.confirm(
            "Delete this template?",
            "Orders that use it will switch to the default template. Invoices already generated keep their original look.",
            "Delete",
            true,
            move |c| match c.with_conn(|conn| template_service::delete(conn, id as i64)) {
                Ok(()) => {
                    c.success("Template deleted");
                    refresh(c);
                }
                Err(e) => c.fail(&e),
            },
        );
    });
    let c = ctx.clone();
    api.on_import_template(move || import(&c));
    let c = ctx.clone();
    api.on_export_template(
        move |id| match c.with_conn(|conn| template_service::get(conn, id as i64)) {
            Ok(rec) => export(&c, &rec.template.name, &rec.xml),
            Err(e) => c.fail(&e),
        },
    );

    let c = ctx.clone();
    api.on_template_tab(move |tab| switch_tab(&c, tab.as_str()));
    let c = ctx.clone();
    api.on_template_accent_edited(move || {
        let ui_ = c.ui();
        let f = ui_.global::<TemplateForm>();
        if let Some(color) = hex_color(&f.get_accent()) {
            f.set_accent_preview(color);
        }
    });
    let c = ctx.clone();
    api.on_template_pick_logo(move || pick_logo(&c));
    let c = ctx.clone();
    api.on_template_remove_logo(move || remove_logo(&c));
    let c = ctx.clone();
    api.on_template_save(move || save(&c));
    let c = ctx.clone();
    api.on_template_cancel(move || nav::navigate(&c, "templates"));
    let c = ctx.clone();
    api.on_template_export_current(move || match current_xml(&c) {
        Ok((t, xml)) => export(&c, &t.name, &xml),
        Err(e) => show_error(&c, &c.ui().global::<TemplateForm>(), &e, ""),
    });
}

pub fn refresh(ctx: &Rc<Ctx>) {
    match ctx.with_conn(template_service::list) {
        Ok(list) => ctx
            .ui()
            .global::<TemplatesState>()
            .set_rows(model(list.iter().map(template_row).collect())),
        Err(e) => ctx.fail(&e),
    }
}

fn fill_form(f: &TemplateForm, t: &InvoiceTemplate) {
    let s = &t.settings;
    f.set_name(t.name.as_str().into());
    f.set_business_name(t.business.name.as_str().into());
    f.set_address(t.business.address.as_str().into());
    f.set_phone(t.business.phone.as_str().into());
    f.set_email(t.business.email.as_str().into());
    f.set_website(t.business.website.as_str().into());
    f.set_tax_id(t.business.tax_id.as_str().into());
    f.set_title(s.title.as_str().into());
    f.set_currency_code(s.currency_code.as_str().into());
    f.set_currency_symbol(s.currency_symbol.as_str().into());
    f.set_prefix(s.invoice_prefix.as_str().into());
    f.set_tax_label(s.tax_label.as_str().into());
    f.set_tax_rate(format_percent(s.default_tax_rate).into());
    f.set_terms_days(s.payment_terms_days.to_string().into());
    f.set_accent(s.accent_color.as_str().into());
    if let Some(c) = hex_color(&s.accent_color) {
        f.set_accent_preview(c);
    }
    f.set_notes(t.footer.notes.as_str().into());
    f.set_terms(t.footer.terms.as_str().into());
    f.set_payment(t.footer.payment_instructions.as_str().into());
}

/// Reads the form. Every problem is reported against its field (keys as in
/// `InvoiceTemplate::validate`), not just the first one.
fn template_from_form(f: &TemplateForm, logo: &str) -> Result<InvoiceTemplate> {
    let mut errors = FieldErrors::default();
    let days_text = f.get_terms_days();
    let days = if days_text.trim().is_empty() {
        0
    } else {
        days_text.trim().parse::<u32>().unwrap_or_else(|_| {
            errors.add("terms-days", "Enter a whole number of days, e.g. 14.");
            0
        })
    };
    let tax_rate = errors
        .check("tax-rate", parse_percent(&f.get_tax_rate()))
        .unwrap_or(0.0);
    let t = InvoiceTemplate {
        version: template_service::FORMAT_VERSION,
        name: f.get_name().trim().to_string(),
        business: Business {
            name: f.get_business_name().trim().to_string(),
            address: f.get_address().trim().to_string(),
            phone: f.get_phone().trim().to_string(),
            email: f.get_email().trim().to_string(),
            website: f.get_website().trim().to_string(),
            tax_id: f.get_tax_id().trim().to_string(),
            logo: logo.to_string(),
        },
        settings: TemplateSettings {
            title: f.get_title().trim().to_string(),
            currency_code: f.get_currency_code().trim().to_string(),
            currency_symbol: f.get_currency_symbol().trim().to_string(),
            invoice_prefix: f.get_prefix().trim().to_string(),
            tax_label: f.get_tax_label().trim().to_string(),
            default_tax_rate: tax_rate,
            payment_terms_days: days,
            accent_color: f.get_accent().trim().to_uppercase(),
        },
        footer: Footer {
            notes: f.get_notes().trim().to_string(),
            terms: f.get_terms().trim().to_string(),
            payment_instructions: f.get_payment().trim().to_string(),
        },
    };
    if let Err(e) = t.validate() {
        errors.extend_from(e, str::to_string);
    }
    errors.finish()?;
    Ok(t)
}

/// Prefix of this form's field keys (`template.name`, ...).
const FORM: &str = "template";

/// Shows a failed check: next to the fields on the form tab, as one message
/// on the XML tab (which has no fields).
fn show_error(ctx: &Ctx, f: &TemplateForm, e: &CoreError, form_banner: &str) {
    if f.get_tab() == "form" {
        let rest = forms::show(ctx, FORM, e);
        let banner = if matches!(e, CoreError::Fields(_)) && rest.is_empty() {
            form_banner.to_string()
        } else {
            rest
        };
        f.set_error(banner.into());
    } else {
        f.set_error(e.to_string().into());
    }
}

/// The template being edited, validated, plus its XML (from whichever tab is active).
fn current_xml(ctx: &Ctx) -> Result<(InvoiceTemplate, String)> {
    let ui_ = ctx.ui();
    let f = ui_.global::<TemplateForm>();
    if f.get_tab() == "xml" {
        let xml = f.get_xml().to_string();
        let mut t = InvoiceTemplate::from_xml(&xml)?;
        // The logo isn't shown in the XML tab; it travels separately.
        t.business.logo = ctx.logo.borrow().clone();
        let xml = t.to_xml()?;
        Ok((t, xml))
    } else {
        let t = template_from_form(&f, &ctx.logo.borrow())?;
        let xml = t.to_xml()?;
        Ok((t, xml))
    }
}

/// XML for the editor's XML tab. The logo is left out because a wall of base64
/// is useless to edit by hand; it stays attached via [`Ctx::logo`].
fn display_xml(t: &InvoiceTemplate) -> String {
    let mut t = t.clone();
    t.business.logo.clear();
    t.to_xml().unwrap_or_default()
}

fn show_logo(f: &TemplateForm, stored: &str) {
    match logo_image(stored) {
        Some(img) => {
            f.set_logo(img);
            f.set_has_logo(true);
        }
        None => {
            f.set_logo(Default::default());
            f.set_has_logo(false);
        }
    }
}

fn pick_logo(ctx: &Rc<Ctx>) {
    files::pick(
        ctx,
        "Choose a logo",
        ("Picture", &["png", "jpg", "jpeg"]),
        |ctx, path| {
            let result = std::fs::read(&path)
                .map_err(CoreError::from)
                .and_then(|bytes| app_core::logo_service::from_file_bytes(&bytes));
            match result {
                Ok(stored) => {
                    show_logo(&ctx.ui().global::<TemplateForm>(), &stored);
                    *ctx.logo.borrow_mut() = stored;
                }
                Err(e) => ctx.fail(&e),
            }
        },
    );
}

fn remove_logo(ctx: &Ctx) {
    ctx.logo.borrow_mut().clear();
    show_logo(&ctx.ui().global::<TemplateForm>(), "");
}

fn open_editor(ctx: &Rc<Ctx>, id: i64, t: &InvoiceTemplate) {
    let ui = ctx.ui();
    let f = ui.global::<TemplateForm>();
    f.set_id(id as i32);
    f.set_tab("form".into());
    f.set_error(SharedString::new());
    forms::clear(ctx, FORM);
    *ctx.logo.borrow_mut() = t.business.logo.clone();
    f.set_xml(display_xml(t).into());
    show_logo(&f, &t.business.logo);
    fill_form(&f, t);
    ui.global::<AppState>().set_page("template-edit".into());
}

fn switch_tab(ctx: &Rc<Ctx>, tab: &str) {
    let ui_ = ctx.ui();
    let f = ui_.global::<TemplateForm>();
    if f.get_tab() == tab {
        return;
    }
    // Carry edits across tabs; refuse to switch while the source is invalid
    // so nothing the user typed is silently lost.
    match current_xml(ctx) {
        Ok((t, _)) => {
            if tab == "xml" {
                f.set_xml(display_xml(&t).into());
            } else {
                fill_form(&f, &t);
            }
            f.set_error(SharedString::new());
            f.set_tab(tab.into());
        }
        Err(e) if f.get_tab() == "form" => {
            show_error(ctx, &f, &e, "Fix the highlighted fields before switching to XML.")
        }
        Err(e) => f.set_error(format!("Fix this before switching: {e}").into()),
    }
}

fn save(ctx: &Rc<Ctx>) {
    let ui_ = ctx.ui();
    let f = ui_.global::<TemplateForm>();
    let id = f.get_id() as i64;
    let result = current_xml(ctx).and_then(|(_, xml)| {
        ctx.with_conn(|c| {
            if id == 0 {
                template_service::create(c, &xml).map(|_| ())
            } else {
                template_service::update(c, id, &xml)
            }
        })
    });
    match result {
        Ok(()) => {
            forms::clear(ctx, FORM);
            ctx.success("Template saved");
            nav::navigate(ctx, "templates");
        }
        Err(e) => show_error(ctx, &f, &e, ""),
    }
}

fn safe_file_stem(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "template".into() } else { s }
}

fn export(ctx: &Ctx, name: &str, xml: &str) {
    let file = format!("{}.xml", safe_file_stem(name));
    files::save(ctx, "Export template", &file, XML_FILTER, xml.as_bytes());
}

fn import(ctx: &Rc<Ctx>) {
    files::pick(ctx, "Import template", XML_FILTER, |ctx, path| {
        let xml = match std::fs::read_to_string(&path) {
            Ok(x) => x,
            Err(e) => return ctx.toast("error", format!("Couldn't read the file: {e}")),
        };
        match ctx.with_conn(|c| template_service::create(c, &xml)) {
            Ok(_) => {
                ctx.success(format!("Imported {}", files::display_name(&path)));
                refresh(ctx);
            }
            Err(e) => ctx.fail(&e),
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn file_stems() {
        assert_eq!(
            super::safe_file_stem("Retail / Wholesale"),
            "Retail---Wholesale"
        );
        assert_eq!(super::safe_file_stem("///"), "template");
    }
}
