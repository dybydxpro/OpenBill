use dioxus::prelude::*;

use crate::bridge::{Api, Handle, TemplateForm, TemplateRow, TemplatesState};
use crate::views::use_ui;
use crate::views::widgets::{
    AreaField, Btn, Card, Chip, ErrorBanner, Field, FormRow, InfoBanner, Label, PageHeader,
    PageScroll, SectionTitle,
};

#[component]
fn TemplateCard(data: TemplateRow) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4, a5, a6) = (
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
    );
    let id = data.id;
    let border = if data.is_default {
        "border-2 border-primary"
    } else {
        "border border-glass-edge"
    };
    let meta = [
        ("Prefix", data.prefix.clone()),
        ("Currency", data.currency.clone()),
        ("Tax", data.tax.clone()),
        ("Updated", data.updated.clone()),
    ];
    rsx! {
        div { class: "overflow-hidden rounded-[26px] bg-[image:var(--ob-glass)] shadow-glass {border}",
            div { class: "h-1.5", style: "background:{data.accent}" }
            div { class: "flex flex-col gap-3 p-[18px]",
                div { class: "flex items-start gap-3",
                    div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                        div { class: "flex items-center gap-2",
                            span { class: "truncate text-lg font-bold", "{data.name}" }
                            if data.is_default {
                                span { class: "rounded-full bg-primary-soft px-[7px] py-0.5 text-xs font-bold text-link", "Default" }
                            }
                        }
                        span { class: "truncate text-muted", "{data.business}" }
                    }
                    Btn { class: "wide:hidden", icon: "edit", kind: "secondary", small: true, onclick: move |_| a1.invoke_edit_template(id) }
                    Btn { class: "hidden wide:inline-flex", text: "Edit", icon: "edit", kind: "secondary", small: true, onclick: move |_| a2.invoke_edit_template(id) }
                }
                div { class: "flex flex-wrap gap-[18px]",
                    for (k, v) in meta {
                        div { key: "{k}", class: "flex min-w-0 flex-col gap-0.5",
                            span { class: "text-xs font-semibold text-muted", "{k}" }
                            span { class: "truncate text-sm", "{v}" }
                        }
                    }
                }
                div { class: "flex flex-wrap gap-1",
                    Btn { text: "Export XML", icon: "download", kind: "ghost", small: true, onclick: move |_| a3.invoke_export_template(id) }
                    Btn { text: "Duplicate", icon: "copy", kind: "ghost", small: true, onclick: move |_| a4.invoke_duplicate_template(id) }
                    if !data.is_default {
                        Btn { text: "Make default", icon: "star", kind: "ghost", small: true, onclick: move |_| a5.invoke_default_template(id) }
                        Btn { icon: "trash", kind: "danger-ghost", small: true, onclick: move |_| a6.invoke_delete_template(id) }
                    }
                }
            }
        }
    }
}

#[component]
pub fn TemplatesPage() -> Element {
    let ui = use_ui();
    let rows = ui.global::<TemplatesState>().read().rows.clone();
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4) = (api.clone(), api.clone(), api.clone(), api.clone());
    rsx! {
        PageScroll {
            PageHeader { title: "Invoice templates", sub: "Business details and invoice settings, stored as XML.",
                Btn { class: "wide:hidden", icon: "upload", kind: "secondary", onclick: move |_| a1.invoke_import_template() }
                Btn { class: "hidden wide:inline-flex", text: "Import XML", icon: "upload", kind: "secondary", onclick: move |_| a2.invoke_import_template() }
                Btn { class: "wide:hidden", icon: "plus", onclick: move |_| a3.invoke_new_template() }
                Btn { class: "hidden wide:inline-flex", text: "New template", icon: "plus", onclick: move |_| a4.invoke_new_template() }
            }
            InfoBanner { text: "Each order uses a template for its invoice. Export a template to edit the XML in any text editor, then import it back — or edit it right here." }
            for row in rows.iter() {
                TemplateCard { key: "{row.id}", data: row.clone() }
            }
        }
    }
}

#[component]
fn InvoicePreview() -> Element {
    let ui = use_ui();
    let f = ui.global::<TemplateForm>().read().clone();
    let accent = f.accent_preview.clone();
    let business = if f.business_name.is_empty() {
        "Business name".to_string()
    } else {
        f.business_name.clone()
    };
    rsx! {
        div { class: "overflow-hidden rounded-sm border border-border bg-white text-[#0f172a] shadow-[0_0_8px_var(--ob-shadow-sm)]",
            div { class: "h-[5px]", style: "background:{accent}" }
            div { class: "flex flex-col gap-2.5 p-4",
                div { class: "flex gap-2",
                    div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                        if f.has_logo {
                            img { class: "h-[26px] self-start object-contain", src: f.logo.clone(), alt: "" }
                        }
                        div { class: "truncate text-[14px] font-bold", "{business}" }
                        div { class: "max-h-10 overflow-hidden text-[10px] whitespace-pre-wrap text-[#64748b]", "{f.address}" }
                    }
                    div { class: "text-[18px] font-bold", style: "color:{accent}", "{f.title}" }
                }
                div { class: "flex h-[18px] items-center px-1.5 text-[8px] font-bold", style: "color:{accent};background:color-mix(in srgb, {accent} 12%, transparent)",
                    span { class: "flex-1", "DESCRIPTION" }
                    span { "AMOUNT" }
                }
                for w in [0.7f32, 0.5, 0.6] {
                    div { class: "flex h-1.5 gap-1.5 px-1.5",
                        span { class: "rounded-[3px] bg-[#f1f5f9]", style: "width:{w * 180.0}px" }
                        span { class: "flex-1" }
                        span { class: "w-[34px] rounded-[3px] bg-[#f1f5f9]" }
                    }
                }
                div { class: "flex justify-end",
                    div { class: "flex h-5 w-[110px] items-center justify-center text-[9px] font-bold whitespace-pre text-white", style: "background:{accent}",
                        "TOTAL  {f.currency_symbol} 0.00"
                    }
                }
                div { class: "truncate text-center text-[9px] font-bold", style: "color:{accent}", "{f.notes}" }
            }
        }
    }
}

const SWATCHES: [&str; 7] = [
    "#171717", "#525252", "#0EA5E9", "#059669", "#D97706", "#DC2626", "#DB2777",
];

type Tf = Handle<TemplateForm>;

fn bind(form: &Tf, set: fn(&Tf, String)) -> impl FnMut(String) + 'static {
    let form = form.clone();
    move |t| set(&form, t)
}

#[component]
fn TemplateFormBody() -> Element {
    let ui = use_ui();
    let f = ui.global::<TemplateForm>().read().clone();
    let form = ui.global::<TemplateForm>();
    let api = ui.global::<Api>();
    let (a1, a2, a3) = (api.clone(), api.clone(), api.clone());
    let accent_form = form.clone();
    rsx! {
        div { class: "flex flex-col gap-[18px]",
            Card {
                SectionTitle { text: "Template" }
                Field {
                    field: "template.name",
                    label: "Template name *",
                    placeholder: "e.g. Standard, Retail, Wholesale",
                    value: f.name.clone(),
                    oninput: bind(&form, Tf::set_name),
                }
            }
            Card {
                SectionTitle { text: "Business details", sub: "Printed at the top of every invoice." }
                div { class: "flex items-center gap-3.5",
                    div { class: "flex h-16 w-24 shrink-0 items-center justify-center overflow-hidden rounded-sm border border-border bg-white",
                        if f.has_logo {
                            img { class: "h-[calc(100%-8px)] w-[calc(100%-8px)] object-contain", src: f.logo.clone(), alt: "" }
                        } else {
                            span { class: "text-xs text-[#64748b]", "No logo" }
                        }
                    }
                    div { class: "flex flex-col gap-1.5",
                        Label { text: "Logo" }
                        div { class: "flex gap-2",
                            Btn {
                                text: if f.has_logo { "Change" } else { "Add logo" },
                                icon: "upload",
                                kind: "secondary",
                                small: true,
                                onclick: move |_| a1.invoke_template_pick_logo(),
                            }
                            if f.has_logo {
                                Btn { text: "Remove", kind: "danger-ghost", small: true, onclick: move |_| a2.invoke_template_remove_logo() }
                            }
                        }
                    }
                }
                Field { field: "template.business-name", label: "Business name *", value: f.business_name.clone(), oninput: bind(&form, Tf::set_business_name) }
                AreaField { field: "template.address", label: "Address", height: 70, value: f.address.clone(), oninput: bind(&form, Tf::set_address) }
                FormRow {
                    Field { field: "template.phone", label: "Phone", value: f.phone.clone(), oninput: bind(&form, Tf::set_phone) }
                    Field { field: "template.email", label: "Email", value: f.email.clone(), oninput: bind(&form, Tf::set_email) }
                }
                FormRow {
                    Field { field: "template.website", label: "Website", value: f.website.clone(), oninput: bind(&form, Tf::set_website) }
                    Field { field: "template.tax-id", label: "Tax / VAT number", value: f.tax_id.clone(), oninput: bind(&form, Tf::set_tax_id) }
                }
            }
            Card {
                SectionTitle { text: "Invoice settings" }
                FormRow {
                    Field { field: "template.title", label: "Document title *", placeholder: "INVOICE", value: f.title.clone(), oninput: bind(&form, Tf::set_title) }
                    Field {
                        field: "template.prefix",
                        label: "Invoice number prefix *",
                        placeholder: "INV-",
                        hint: "Numbers continue across templates.",
                        value: f.prefix.clone(),
                        oninput: bind(&form, Tf::set_prefix),
                    }
                }
                FormRow {
                    Field { field: "template.currency-code", label: "Currency code", placeholder: "USD", value: f.currency_code.clone(), oninput: bind(&form, Tf::set_currency_code) }
                    Field { field: "template.currency-symbol", label: "Currency symbol *", placeholder: "$", value: f.currency_symbol.clone(), oninput: bind(&form, Tf::set_currency_symbol) }
                }
                FormRow {
                    Field { field: "template.tax-label", label: "Tax label", placeholder: "Tax, VAT, GST", value: f.tax_label.clone(), oninput: bind(&form, Tf::set_tax_label) }
                    Field {
                        field: "template.tax-rate",
                        label: "Default tax rate %",
                        placeholder: "0",
                        input_type: "decimal",
                        value: f.tax_rate.clone(),
                        oninput: bind(&form, Tf::set_tax_rate),
                    }
                    Field {
                        field: "template.terms-days",
                        label: "Payment terms (days)",
                        placeholder: "14",
                        input_type: "number",
                        value: f.terms_days.clone(),
                        oninput: bind(&form, Tf::set_terms_days),
                    }
                }
                div { class: "flex flex-col gap-2",
                    Label { text: "Accent colour" }
                    div { class: "flex flex-wrap items-center gap-2.5",
                        for hex in SWATCHES {
                            {
                                let (form, api) = (form.clone(), api.clone());
                                let ring = if f.accent == hex { "ring-[3px] ring-text ring-offset-0" } else { "" };
                                rsx! {
                                    button {
                                        key: "{hex}",
                                        r#type: "button",
                                        "aria-label": "{hex}",
                                        class: "h-[26px] w-[26px] rounded-full {ring}",
                                        style: "background:{hex}",
                                        onclick: move |_| {
                                            form.set_accent(hex.to_string());
                                            api.invoke_template_accent_edited();
                                        },
                                    }
                                }
                            }
                        }
                    }
                    div { class: "max-w-[220px]",
                        Field {
                            field: "template.accent",
                            placeholder: "#171717",
                            value: f.accent.clone(),
                            oninput: move |t| {
                                accent_form.set_accent(t);
                                a3.invoke_template_accent_edited();
                            },
                        }
                    }
                }
            }
            Card {
                SectionTitle { text: "Footer" }
                Field { field: "template.notes", label: "Thank-you line", placeholder: "Thank you for your business!", value: f.notes.clone(), oninput: bind(&form, Tf::set_notes) }
                AreaField { field: "template.payment", label: "Payment instructions", placeholder: "Bank name, account number…", height: 64, value: f.payment.clone(), oninput: bind(&form, Tf::set_payment) }
                AreaField { field: "template.terms", label: "Terms", placeholder: "Payment is due within 14 days.", height: 64, value: f.terms.clone(), oninput: bind(&form, Tf::set_terms) }
            }
        }
    }
}

#[component]
pub fn TemplateEditPage() -> Element {
    let ui = use_ui();
    let f = ui.global::<TemplateForm>().read().clone();
    let form = ui.global::<TemplateForm>();
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4, a5) = (
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
    );
    rsx! {
        PageScroll {
            div {
                Btn { text: "All templates", icon: "chevron-left", kind: "ghost", small: true, onclick: move |_| a1.invoke_template_cancel() }
            }
            PageHeader { title: if f.id == 0 { "New template" } else { "Edit template" },
                Btn { class: "wide:hidden", icon: "download", kind: "secondary", onclick: { let a = a2.clone(); move |_| a.invoke_template_export_current() } }
                Btn { class: "hidden wide:inline-flex", text: "Export XML", icon: "download", kind: "secondary", onclick: move |_| a2.invoke_template_export_current() }
                Btn { text: "Save", icon: "check", onclick: move |_| a3.invoke_template_save() }
            }
            ErrorBanner { text: f.error.clone() }
            div { class: "flex gap-2",
                Chip { text: "Form", active: f.tab == "form", onclick: move |_| a4.invoke_template_tab("form".into()) }
                Chip { text: "XML source", active: f.tab == "xml", onclick: move |_| a5.invoke_template_tab("xml".into()) }
            }
            if f.tab == "form" {

                div { class: "flex flex-col-reverse gap-[18px] wide:flex-row wide:items-start",
                    div { class: "min-w-0 wide:flex-[3]", TemplateFormBody {} }
                    div { class: "flex flex-col gap-2 wide:max-w-[380px] wide:min-w-[260px] wide:flex-[2]",
                        div { class: "hidden wide:block", Label { text: "PREVIEW" } }
                        InvoicePreview {}
                    }
                }
            } else {
                Card {
                    SectionTitle {
                        text: "XML source",
                        sub: "Root element <invoice-template>. Unknown elements are ignored; missing optional ones use defaults.",
                    }
                    AreaField {
                        height: 460,
                        mono: true,
                        value: f.xml.clone(),
                        oninput: move |t| form.set_xml(t),
                    }
                }
            }
        }
    }
}
