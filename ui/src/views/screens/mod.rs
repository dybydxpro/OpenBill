use dioxus::prelude::*;

use crate::bridge::{
    Api, AppState, BackupState, CustomersState, FilePicker, InvoiceDoc, ItemForm, OrderView,
};
use crate::views::use_ui;
use crate::views::widgets::{Btn, Chip, Icon, Modal};

#[path = "Auth.rs"]
pub mod auth;
#[path = "Customers.rs"]
pub mod customers;
#[path = "Dashboard.rs"]
pub mod dashboard;
#[path = "InvoicePreview.rs"]
pub mod invoice_preview;
#[path = "Invoices.rs"]
pub mod invoices;
#[path = "Items.rs"]
pub mod items;
#[path = "Orders.rs"]
pub mod orders;
#[path = "Reports.rs"]
pub mod reports;
#[path = "Settings.rs"]
pub mod settings;
#[path = "Templates.rs"]
pub mod templates;

#[component]
pub fn Dialogs() -> Element {
    let ui = use_ui();
    let customer = ui.global::<CustomersState>().get_dialog_visible();
    let batch = ui.global::<ItemForm>().get_batch_visible();
    let generate = ui.global::<OrderView>().get_generate_visible();
    let preview = ui.global::<InvoiceDoc>().get_visible();
    let backup = ui.global::<BackupState>().read().clone();
    let picker = ui.global::<FilePicker>().get_visible();
    let confirm = ui.global::<AppState>().get_confirm_visible();
    rsx! {
        if customer { customers::CustomerDialog {} }
        if batch { items::BatchDialog {} }
        if generate { orders::GenerateInvoiceDialog {} }
        if preview { invoice_preview::InvoicePreviewScreen {} }
        if backup.drive_list_visible { settings::DriveRestoreDialog {} }
        if backup.unlock_visible { settings::UnlockBackupDialog {} }
        if picker { FilePickerDialog {} }
        if confirm { ConfirmDialog {} }
    }
}

#[component]
fn ConfirmDialog() -> Element {
    let ui = use_ui();
    let s = ui.global::<AppState>().read().clone();
    let api = ui.global::<Api>();
    let (a1, a2, a3) = (api.clone(), api.clone(), api.clone());
    let accept_kind: &'static str = if s.confirm_danger {
        "danger"
    } else {
        "primary"
    };
    rsx! {
        Modal {
            title: s.confirm_title.clone(),
            sub: s.confirm_message.clone(),
            width: 460,
            onclose: move |_| a1.invoke_confirm_cancelled(),
            div { class: "flex justify-end gap-2",
                Btn { text: "Cancel", kind: "secondary", onclick: move |_| a2.invoke_confirm_cancelled() }
                Btn {
                    text: s.confirm_action_label.clone(),
                    kind: accept_kind,
                    onclick: move |_| a3.invoke_confirm_accepted(),
                }
            }
        }
    }
}

#[component]
fn FilePickerDialog() -> Element {
    let ui = use_ui();
    let p = ui.global::<FilePicker>().read().clone();
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4) = (api.clone(), api.clone(), api.clone(), api.clone());
    rsx! {
        Modal {
            title: p.title.clone(),
            sub: p.location.clone(),
            onclose: move |_| a1.invoke_file_picker_cancel(),
            if p.places.len() > 1 {
                div { class: "ob-scroll flex shrink-0 gap-2 overflow-x-auto pb-1",
                    for (i, place) in p.places.iter().enumerate() {
                        {
                            let api = api.clone();
                            rsx! {
                                Chip {
                                    key: "{i}",
                                    text: place.clone(),
                                    active: i as i32 == p.place,
                                    onclick: move |_| api.invoke_file_picker_place(i as i32),
                                }
                            }
                        }
                    }
                }
            }
            if p.can_up {
                div {
                    Btn { text: "Up one folder", icon: "chevron-left", kind: "ghost", small: true, onclick: move |_| a2.invoke_file_picker_up() }
                }
            }
            if p.files.is_empty() {
                div { class: "break-words text-muted", "{p.empty_text}" }
            } else {
                div { class: "ob-scroll flex max-h-[360px] flex-col",
                    for (i, f) in p.files.iter().enumerate() {
                        {
                            let api = api.clone();
                            let glyph: &'static str = if f.folder { "folder" } else { "invoice" };
                            let tile = if f.folder { "bg-surface text-muted" } else { "bg-primary-soft text-link" };
                            rsx! {
                                button {
                                    key: "{i}",
                                    r#type: "button",
                                    class: "flex h-[58px] shrink-0 items-center gap-3 rounded-sm px-2.5 text-left hover:bg-primary-soft active:bg-primary-soft-2",
                                    onclick: move |_| api.invoke_file_picked(i as i32),
                                    span { class: "flex h-9 w-9 shrink-0 items-center justify-center rounded-lg {tile}",
                                        Icon { name: glyph, size: 18 }
                                    }
                                    span { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                                        span { class: "truncate font-semibold", "{f.name}" }
                                        span { class: "text-xs text-muted", "{f.detail}" }
                                    }
                                    if f.folder {
                                        span { class: "text-subtle", Icon { name: "chevron-right", size: 16 } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "flex justify-end gap-2",
                Btn { text: "Cancel", kind: "secondary", onclick: move |_| a3.invoke_file_picker_cancel() }
                if p.choose_folder {
                    Btn { text: "Save here", icon: "check", onclick: move |_| a4.invoke_file_picker_here() }
                }
            }
        }
    }
}
