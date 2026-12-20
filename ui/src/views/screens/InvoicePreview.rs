use dioxus::prelude::*;

use crate::bridge::{Api, InvoiceDoc};
use crate::views::use_ui;
use crate::views::widgets::Btn;

const INK: &str = "#0f172a";
const MUTED: &str = "#64748b";
const LINE: &str = "#e2e8f0";
const PAID: &str = "#047857";

#[component]
fn Heading(text: &'static str, accent: String, #[props(default)] class: String) -> Element {
    rsx! {
        div { class: "text-[9px] font-bold {class}", style: "color:{accent}", "{text}" }
    }
}

#[component]
fn Muted(text: String, #[props(default)] class: String) -> Element {
    rsx! {
        div { class: "text-[10px] break-words whitespace-pre-line {class}", style: "color:{MUTED}", "{text}" }
    }
}

#[component]
fn Section(label: &'static str, text: String, accent: String) -> Element {
    rsx! {
        if !text.is_empty() {
            div { class: "flex flex-col gap-[3px]",
                Heading { text: label, accent }
                Muted { text }
            }
        }
    }
}

#[component]
fn Paper(d: InvoiceDoc) -> Element {
    let accent = d.accent.clone();
    rsx! {
        div {
            class: "overflow-hidden rounded bg-white shadow-[0_4px_14px_#0f172a33]",
            style: "color:{INK}",
            div { class: "h-1.5", style: "background:{accent}" }
            div { class: "flex flex-col gap-3.5 p-[18px] text-[11px]",
                div { class: "flex gap-3",
                    div { class: "flex min-w-0 flex-1 flex-col gap-[3px]",
                        if d.has_logo {
                            img { class: "h-12 self-start object-contain", src: "{d.logo}", alt: "" }
                        }
                        div { class: "text-[15px] font-bold break-words", "{d.business_name}" }
                        Muted { text: d.business_details.clone() }
                    }
                    div { class: "flex flex-col items-end gap-1",
                        div { class: "text-[20px] font-bold", style: "color:{accent}", "{d.title}" }
                        if d.paid {
                            div { class: "text-[13px] font-bold", style: "color:{PAID}", "PAID" }
                        }
                    }
                }
                div { class: "flex flex-col gap-[3px]",
                    for (i, label) in d.meta_labels.iter().enumerate() {
                        div { key: "{i}", class: "flex gap-2",
                            Muted { text: label.clone(), class: "flex-1" }
                            div { class: "text-right font-bold", {d.meta_values.get(i).cloned().unwrap_or_default()} }
                        }
                    }
                }
                div { class: "flex flex-col gap-[3px]",
                    Heading { text: "BILL TO", accent: accent.clone() }
                    div { class: "text-[13px] font-bold break-words", "{d.customer_name}" }
                    if !d.customer_details.is_empty() {
                        Muted { text: d.customer_details.clone() }
                    }
                }
                div { class: "flex flex-col",
                    div { class: "relative flex h-[22px] items-center gap-1.5 px-1.5",
                        div { class: "absolute inset-0 opacity-10", style: "background:{accent}" }
                        Heading { text: "DESCRIPTION", accent: accent.clone(), class: "relative flex-1" }
                        Heading { text: "QTY", accent: accent.clone(), class: "relative w-[34px] text-right" }
                        Heading { text: "AMOUNT", accent: accent.clone(), class: "relative w-[76px] text-right" }
                    }
                    for (i, item) in d.items.iter().enumerate() {
                        div { key: "{i}", class: "flex gap-1.5 border-b p-1.5", style: "border-color:{LINE}",
                            div { class: "flex min-w-0 flex-1 flex-col gap-px",
                                div { class: "break-words", "{item.description}" }
                                div { class: "text-[9px]", style: "color:{MUTED}", "@ {item.price}" }
                            }
                            div { class: "w-[34px] text-right", "{item.quantity}" }
                            div { class: "w-[76px] text-right", "{item.amount}" }
                        }
                    }
                }
                div { class: "flex flex-col gap-1",
                    div { class: "flex", Muted { text: "Subtotal", class: "flex-1" } div { "{d.subtotal}" } }
                    if d.has_discount {
                        div { class: "flex", Muted { text: "Discount", class: "flex-1" } div { "{d.discount}" } }
                    }
                    if d.has_tax {
                        div { class: "flex", Muted { text: d.tax_label.clone(), class: "flex-1" } div { "{d.tax}" } }
                    }
                    div { class: "flex h-[30px] items-center gap-2 px-2 font-bold text-white", style: "background:{accent}",
                        span { class: "flex-1", "TOTAL" }
                        span { class: "text-[13px]", "{d.total}" }
                    }
                }
                Section { label: "NOTES", text: d.notes.clone(), accent: accent.clone() }
                Section { label: "PAYMENT DETAILS", text: d.payment.clone(), accent: accent.clone() }
                Section { label: "TERMS", text: d.terms.clone(), accent: accent.clone() }
                if !d.footer_note.is_empty() {
                    div { class: "text-center text-[10px] font-bold break-words", style: "color:{accent}", "{d.footer_note}" }
                }
            }
        }
    }
}

#[component]
pub fn InvoicePreviewScreen() -> Element {
    let ui = use_ui();
    let d = ui.global::<InvoiceDoc>().read().clone();
    let doc = ui.global::<InvoiceDoc>();
    let api = ui.global::<Api>();
    let version = d.version_id;
    rsx! {
        div { class: "backdrop fixed inset-0 z-30 flex flex-col",
            div { class: "flex h-14 shrink-0 items-center gap-2 border-b border-border bg-glass-strong pr-3 pl-2",
                Btn { kind: "ghost", icon: "chevron-left", text: "Back", onclick: move |_| doc.set_visible(false) }
                div { class: "min-w-0 flex-1 truncate text-lg font-bold", "Invoice preview" }
                Btn { text: "Download", icon: "download", onclick: move |_| api.invoke_download_version(version) }
            }
            div { class: "ob-scroll flex-1",
                div { class: "mx-auto max-w-[720px] p-3.5 pb-7", Paper { d } }
            }
        }
    }
}
