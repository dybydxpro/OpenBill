use crate::bridge::SharedString;
use app_core::libraries::{LogoImage, Money};
use app_core::models::{Business, Footer, InvoiceTemplate, TemplateSettings};
use app_core::services::TemplateService;
use app_core::{CoreError, FieldErrors, Result};
use std::rc::Rc;

use crate::bridge::{Api, AppState, TemplateForm, TemplatesState};
use crate::libraries::ViewMapper;
use crate::models::Ctx;
use crate::services::{FileService, NavigationService};
use crate::viewmodels::FormsViewModel;

const XML_FILTER: (&str, &[&str]) = ("Invoice template (XML)", &["xml"]);

const FORM: &str = "template";

pub(crate) struct TemplatesViewModel;

impl TemplatesViewModel {
    pub(crate) fn init(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let api = ui.global::<Api>();

        let c = ctx.clone();
        api.on_new_template(move || {
            let t = InvoiceTemplate {
                name: "New template".into(),
                ..Default::default()
            };
            Self::open_editor(&c, 0, &t);
        });
        let c = ctx.clone();
        api.on_edit_template(move |id| {
            match c.with_conn(|conn| TemplateService::new(conn).get(id as i64)) {
                Ok(rec) => Self::open_editor(&c, rec.id, &rec.template),
                Err(e) => c.fail(&e),
            }
        });
        let c = ctx.clone();
        api.on_duplicate_template(move |id| {
            match c.with_conn(|conn| TemplateService::new(conn).duplicate(id as i64)) {
                Ok(_) => {
                    c.success("Template duplicated");
                    Self::refresh(&c);
                }
                Err(e) => c.fail(&e),
            }
        });
        let c = ctx.clone();
        api.on_default_template(move |id| {
            match c.with_conn(|conn| TemplateService::new(conn).set_default(id as i64)) {
                Ok(()) => {
                    c.success("Default template updated");
                    NavigationService::refresh_business_name(&c);
                    Self::refresh(&c);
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
            move |c| match c.with_conn(|conn| TemplateService::new(conn).delete(id as i64)) {
                Ok(()) => {
                    c.success("Template deleted");
                    Self::refresh(c);
                }
                Err(e) => c.fail(&e),
            },
        );
    });
        let c = ctx.clone();
        api.on_import_template(move || Self::import(&c));
        let c = ctx.clone();
        api.on_export_template(move |id| {
            match c.with_conn(|conn| TemplateService::new(conn).get(id as i64)) {
                Ok(rec) => Self::export(&c, &rec.template.name, &rec.xml),
                Err(e) => c.fail(&e),
            }
        });

        let c = ctx.clone();
        api.on_template_tab(move |tab| Self::switch_tab(&c, tab.as_str()));
        let c = ctx.clone();
        api.on_template_accent_edited(move || {
            let ui_ = c.ui();
            let f = ui_.global::<TemplateForm>();
            if let Some(color) = ViewMapper::hex_color(&f.get_accent()) {
                f.set_accent_preview(color);
            }
        });
        let c = ctx.clone();
        api.on_template_pick_logo(move || Self::pick_logo(&c));
        let c = ctx.clone();
        api.on_template_remove_logo(move || Self::remove_logo(&c));
        let c = ctx.clone();
        api.on_template_save(move || Self::save(&c));
        let c = ctx.clone();
        api.on_template_cancel(move || NavigationService::navigate(&c, "templates"));
        let c = ctx.clone();
        api.on_template_export_current(move || match Self::current_xml(&c) {
            Ok((t, xml)) => Self::export(&c, &t.name, &xml),
            Err(e) => Self::show_error(&c, &c.ui().global::<TemplateForm>(), &e, ""),
        });
    }

    pub(crate) fn refresh(ctx: &Rc<Ctx>) {
        match ctx.with_conn(|c| TemplateService::new(c).list()) {
            Ok(list) => ctx
                .ui()
                .global::<TemplatesState>()
                .set_rows(ViewMapper::model(
                    list.iter().map(ViewMapper::template_row).collect(),
                )),
            Err(e) => ctx.fail(&e),
        }
    }

    fn fill_form(f: &crate::bridge::Handle<TemplateForm>, t: &InvoiceTemplate) {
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
        f.set_tax_rate(Money::format_percent(s.default_tax_rate).into());
        f.set_terms_days(s.payment_terms_days.to_string().into());
        f.set_accent(s.accent_color.as_str().into());
        if let Some(c) = ViewMapper::hex_color(&s.accent_color) {
            f.set_accent_preview(c);
        }
        f.set_notes(t.footer.notes.as_str().into());
        f.set_terms(t.footer.terms.as_str().into());
        f.set_payment(t.footer.payment_instructions.as_str().into());
    }

    fn template_from_form(
        f: &crate::bridge::Handle<TemplateForm>,
        logo: &str,
    ) -> Result<InvoiceTemplate> {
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
            .check("tax-rate", Money::parse_percent(&f.get_tax_rate()))
            .unwrap_or(0.0);
        let t = InvoiceTemplate {
            version: InvoiceTemplate::FORMAT_VERSION,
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

    fn show_error(
        ctx: &Ctx,
        f: &crate::bridge::Handle<TemplateForm>,
        e: &CoreError,
        form_banner: &str,
    ) {
        if f.get_tab() == "form" {
            let rest = FormsViewModel::show(ctx, FORM, e);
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

    fn current_xml(ctx: &Ctx) -> Result<(InvoiceTemplate, String)> {
        let ui_ = ctx.ui();
        let f = ui_.global::<TemplateForm>();
        if f.get_tab() == "xml" {
            let xml = f.get_xml().to_string();
            let mut t = InvoiceTemplate::from_xml(&xml)?;
            t.business.logo = ctx.logo.borrow().clone();
            let xml = t.to_xml()?;
            Ok((t, xml))
        } else {
            let t = Self::template_from_form(&f, &ctx.logo.borrow())?;
            let xml = t.to_xml()?;
            Ok((t, xml))
        }
    }

    fn display_xml(t: &InvoiceTemplate) -> String {
        let mut t = t.clone();
        t.business.logo.clear();
        t.to_xml().unwrap_or_default()
    }

    fn show_logo(f: &crate::bridge::Handle<TemplateForm>, stored: &str) {
        match ViewMapper::logo_image(stored) {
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
        FileService::pick_image(ctx, "Choose a logo", |ctx, path| {
            let result = std::fs::read(&path)
                .map_err(CoreError::from)
                .and_then(|bytes| LogoImage::from_file_bytes(&bytes));
            match result {
                Ok(stored) => {
                    Self::show_logo(&ctx.ui().global::<TemplateForm>(), &stored);
                    *ctx.logo.borrow_mut() = stored;
                }
                Err(e) => ctx.fail(&e),
            }
        });
    }

    fn remove_logo(ctx: &Ctx) {
        ctx.logo.borrow_mut().clear();
        Self::show_logo(&ctx.ui().global::<TemplateForm>(), "");
    }

    fn open_editor(ctx: &Rc<Ctx>, id: i64, t: &InvoiceTemplate) {
        let ui = ctx.ui();
        let f = ui.global::<TemplateForm>();
        f.set_id(id as i32);
        f.set_tab("form".into());
        f.set_error(SharedString::new());
        FormsViewModel::clear(ctx, FORM);
        *ctx.logo.borrow_mut() = t.business.logo.clone();
        f.set_xml(Self::display_xml(t).into());
        Self::show_logo(&f, &t.business.logo);
        Self::fill_form(&f, t);
        ui.global::<AppState>().set_page("template-edit".into());
    }

    fn switch_tab(ctx: &Rc<Ctx>, tab: &str) {
        let ui_ = ctx.ui();
        let f = ui_.global::<TemplateForm>();
        if f.get_tab() == tab {
            return;
        }
        match Self::current_xml(ctx) {
            Ok((t, _)) => {
                if tab == "xml" {
                    f.set_xml(Self::display_xml(&t).into());
                } else {
                    Self::fill_form(&f, &t);
                }
                f.set_error(SharedString::new());
                f.set_tab(tab.into());
            }
            Err(e) if f.get_tab() == "form" => Self::show_error(
                ctx,
                &f,
                &e,
                "Fix the highlighted fields before switching to XML.",
            ),
            Err(e) => f.set_error(format!("Fix this before switching: {e}").into()),
        }
    }

    fn save(ctx: &Rc<Ctx>) {
        let ui_ = ctx.ui();
        let f = ui_.global::<TemplateForm>();
        let id = f.get_id() as i64;
        let result = Self::current_xml(ctx).and_then(|(_, xml)| {
            ctx.with_conn(|c| {
                if id == 0 {
                    TemplateService::new(c).create(&xml).map(|_| ())
                } else {
                    TemplateService::new(c).update(id, &xml)
                }
            })
        });
        match result {
            Ok(()) => {
                FormsViewModel::clear(ctx, FORM);
                ctx.success("Template saved");
                NavigationService::navigate(ctx, "templates");
            }
            Err(e) => Self::show_error(ctx, &f, &e, ""),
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
        let file = format!("{}.xml", Self::safe_file_stem(name));
        FileService::save(ctx, "Export template", &file, XML_FILTER, xml.as_bytes());
    }

    fn import(ctx: &Rc<Ctx>) {
        FileService::pick(ctx, "Import template", XML_FILTER, |ctx, path| {
            let xml = match std::fs::read_to_string(&path) {
                Ok(x) => x,
                Err(e) => return ctx.toast("error", format!("Couldn't read the file: {e}")),
            };
            match ctx.with_conn(|c| TemplateService::new(c).create(&xml)) {
                Ok(_) => {
                    ctx.success(format!("Imported {}", FileService::display_name(&path)));
                    Self::refresh(ctx);
                }
                Err(e) => ctx.fail(&e),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::TemplatesViewModel;

    #[test]
    fn file_stems() {
        assert_eq!(
            TemplatesViewModel::safe_file_stem("Retail / Wholesale"),
            "Retail---Wholesale"
        );
        assert_eq!(TemplatesViewModel::safe_file_stem("///"), "template");
    }
}
