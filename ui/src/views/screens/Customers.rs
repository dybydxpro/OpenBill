use dioxus::prelude::*;

use crate::bridge::{Api, CustomerRow, CustomersState};
use crate::views::use_ui;
use crate::views::widgets::{
    AreaField, Avatar, Btn, EmptyState, ErrorBanner, Field, FormRow, Modal, PageHeader, SearchBox,
};

#[component]
fn CustomerRowView(data: CustomerRow) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let (a1, a2, a3) = (api.clone(), api.clone(), api.clone());
    let id = data.id;
    let contact = if !data.email.is_empty() {
        data.email.clone()
    } else if !data.phone.is_empty() {
        data.phone.clone()
    } else {
        "No contact details".to_string()
    };
    let orders = format!(
        "{} {}",
        data.orders,
        if data.orders == 1 { "order" } else { "orders" }
    );
    rsx! {
        div {
            role: "button",
            tabindex: "0",
            class: "flex h-[62px] cursor-pointer items-center gap-3 border-b border-border pr-2.5 pl-4 hover:bg-glass-soft",
            onclick: move |_| a1.invoke_edit_customer(id),
            Avatar { initials: data.initials.clone() }
            div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                span { class: "truncate font-bold", "{data.name}" }
                span { class: "truncate text-sm text-muted", "{contact}" }
            }
            span { class: "hidden w-[140px] truncate text-muted wide:block", "{data.phone}" }
            span { class: "hidden w-20 text-muted wide:block", "{orders}" }
            span { class: "w-[120px] text-right font-bold", "{data.billed}" }
            Btn { kind: "ghost", small: true, icon: "orders", onclick: move |_| a2.invoke_customer_orders(id) }
            Btn { kind: "danger-ghost", small: true, icon: "trash", onclick: move |_| a3.invoke_delete_customer(id) }
        }
    }
}

#[component]
pub fn CustomersPage() -> Element {
    let ui = use_ui();
    let s = ui.global::<CustomersState>().read().clone();
    let state = ui.global::<CustomersState>();
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4) = (api.clone(), api.clone(), api.clone(), api.clone());
    let n = s.rows.len();
    rsx! {
        div { class: "flex h-full flex-col gap-4 p-4 wide:p-6",
            PageHeader { title: "Customers", sub: format!("{n} {}", if n == 1 { "customer" } else { "customers" }),
                Btn { class: "wide:hidden", icon: "plus", onclick: move |_| a1.invoke_new_customer(false) }
                Btn { class: "hidden wide:inline-flex", text: "New customer", icon: "plus", onclick: move |_| a2.invoke_new_customer(false) }
            }
            SearchBox {
                placeholder: "Search by name, email or phone",
                value: s.search.clone(),
                oninput: move |t| {
                    state.set_search(t);
                    a3.invoke_customers_search();
                },
            }
            div { class: "glass flex min-h-0 flex-1 flex-col overflow-hidden",
                if s.rows.is_empty() {
                    EmptyState {
                        icon: "customers",
                        title: if s.search.is_empty() { "No customers yet" } else { "No matching customers" },
                        message: if s.search.is_empty() { "Add the people and businesses you sell to." } else { "Try a different search." },
                        if s.search.is_empty() {
                            Btn { text: "Add customer", icon: "plus", onclick: move |_| a4.invoke_new_customer(false) }
                        }
                    }
                } else {
                    div { class: "ob-scroll min-h-0 flex-1",
                        for row in s.rows.iter() {
                            CustomerRowView { key: "{row.id}", data: row.clone() }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn CustomerDialog() -> Element {
    let ui = use_ui();
    let s = ui.global::<CustomersState>().read().clone();
    let st = ui.global::<CustomersState>();
    let api = ui.global::<Api>();
    let (st1, st2, st3, st4) = (st.clone(), st.clone(), st.clone(), st.clone());
    let (a1, a2, a3) = (api.clone(), api.clone(), api.clone());
    rsx! {
        Modal {
            title: if s.edit_id == 0 { "New customer" } else { "Edit customer" },
            onclose: move |_| a1.invoke_customer_cancel(),
            ErrorBanner { text: s.error.clone() }
            Field {
                field: "customer.name",
                label: "Name *",
                placeholder: "Customer or company name",
                autofocus: true,
                value: s.name.clone(),
                oninput: move |t| st1.set_name(t),
            }
            FormRow {
                Field {
                    field: "customer.email",
                    label: "Email",
                    placeholder: "name@example.com",
                    value: s.email.clone(),
                    oninput: move |t| st2.set_email(t),
                }
                Field {
                    field: "customer.phone",
                    label: "Phone",
                    placeholder: "+1 555 0100",
                    value: s.phone.clone(),
                    oninput: move |t| st3.set_phone(t),
                }
            }
            AreaField {
                field: "customer.address",
                label: "Billing address",
                placeholder: "Street, city, postcode",
                height: 80,
                value: s.address.clone(),
                oninput: move |t| st4.set_address(t),
            }
            div { class: "flex justify-end gap-2",
                Btn { text: "Cancel", kind: "secondary", onclick: move |_| a2.invoke_customer_cancel() }
                Btn { text: "Save customer", icon: "check", onclick: move |_| a3.invoke_customer_save() }
            }
        }
    }
}
