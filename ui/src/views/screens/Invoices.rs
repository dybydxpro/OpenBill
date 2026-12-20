use dioxus::prelude::*;

use crate::bridge::{Api, InvoiceRow, InvoicesState};
use crate::views::use_ui;
use crate::views::widgets::{Btn, EmptyState, Icon, PageHeader, SearchBox, StatusPill};

#[component]
fn InvoiceRowView(data: InvoiceRow) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let (a1, a2, a3) = (api.clone(), api.clone(), api.clone());
    let (id, order_id) = (data.id, data.order_id);
    rsx! {
        div {
            role: "button",
            tabindex: "0",
            class: "flex h-16 cursor-pointer items-center gap-3 border-b border-border pr-2.5 pl-4 hover:bg-glass-soft wide:h-[54px]",
            onclick: move |_| a1.invoke_open_order(order_id),
            span { class: "flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-primary-soft text-link",
                Icon { name: "invoice", size: 18 }
            }
            div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                div { class: "flex items-baseline gap-2",
                    span { class: "font-bold", "{data.invoice_no}" }
                    span { class: "text-sm font-semibold text-muted", "v{data.version}" }
                }
                div { class: "truncate text-sm text-muted", "{data.customer} · {data.order_no}" }
            }
            span { class: "hidden w-[140px] text-sm text-muted wide:block", "{data.updated}" }
            span { class: "hidden w-[92px] wide:block",
                StatusPill { status: data.status.clone(), label: data.status_label.clone() }
            }
            span { class: "w-[120px] text-right font-bold", "{data.total}" }
            Btn { kind: "ghost", small: true, icon: "open", onclick: move |_| a2.invoke_open_latest(id) }
            Btn { kind: "ghost", small: true, icon: "download", onclick: move |_| a3.invoke_download_latest(id) }
        }
    }
}

#[component]
pub fn InvoicesPage() -> Element {
    let ui = use_ui();
    let s = ui.global::<InvoicesState>().read().clone();
    let state = ui.global::<InvoicesState>();
    let api = ui.global::<Api>();
    rsx! {
        div { class: "flex h-full flex-col gap-4 p-4 wide:p-6",
            PageHeader { title: "Invoices", sub: "Every generated invoice, with its revision history." }
            SearchBox {
                placeholder: "Search by invoice, order or customer",
                value: s.search.clone(),
                oninput: move |t| {
                    state.set_search(t);
                    api.invoke_invoices_search();
                },
            }
            div { class: "glass flex min-h-0 flex-1 flex-col overflow-hidden",
                if s.rows.is_empty() {
                    EmptyState {
                        icon: "invoice",
                        title: if s.search.is_empty() { "No invoices yet" } else { "No matching invoices" },
                        message: if s.search.is_empty() { "Open an order and choose “Generate invoice” to create one." } else { "Try a different search." },
                    }
                } else {
                    div { class: "ob-scroll min-h-0 flex-1",
                        for row in s.rows.iter() {
                            InvoiceRowView { key: "{row.id}", data: row.clone() }
                        }
                    }
                }
            }
        }
    }
}
