use dioxus::prelude::*;

use crate::bridge::{Api, BatchRow, CatalogRow, ItemForm, ItemsState};
use crate::views::use_ui;
use crate::views::widgets::{
    AreaField, Btn, Card, EmptyState, ErrorBanner, Field, FormRow, Icon, InfoBanner, Label, Modal,
    PageHeader, PageScroll, SearchBox, SectionTitle, StatusPill,
};

fn stock_status(tone: &str) -> String {
    match tone {
        "ok" => "paid",
        "low" => "confirmed",
        "out" => "overdue",
        _ => "draft",
    }
    .to_string()
}

#[component]
fn Thumb(
    image: String,
    #[props(default)] initials: String,
    #[props(default = 44)] size: u32,
) -> Element {
    let has_image = !image.is_empty();
    let bg = if has_image {
        "bg-white"
    } else {
        "bg-neutral-soft"
    };
    let font = (size as f32 * 0.34).round();
    let icon = (size as f32 * 0.42).round() as u32;
    rsx! {
        span {
            class: "flex shrink-0 items-center justify-center overflow-hidden rounded-sm border border-border {bg}",
            style: "width:{size}px;height:{size}px",
            if has_image {
                img { class: "h-full w-full object-cover", src: image, alt: "" }
            } else if !initials.is_empty() {
                span { class: "font-bold text-muted", style: "font-size:{font}px", "{initials}" }
            } else {
                Icon { name: "image", size: icon, class: "text-subtle" }
            }
        }
    }
}

#[component]
fn CatalogRowView(data: CatalogRow) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let (a1, a2) = (api.clone(), api.clone());
    let id = data.id;
    let batches = match data.batches {
        0 => "No batches".to_string(),
        1 => "1 batch".to_string(),
        n => format!("{n} batches"),
    };
    let detail = if data.sku.is_empty() {
        batches
    } else {
        format!("{} · {batches}", data.sku)
    };
    rsx! {
        div {
            role: "button",
            tabindex: "0",
            class: "flex h-[66px] cursor-pointer items-center gap-3 border-b border-border pr-2.5 pl-4 hover:bg-glass-soft",
            onclick: move |_| a1.invoke_edit_item(id),
            Thumb { image: data.image.clone(), initials: data.initials.clone() }
            div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                span { class: "truncate font-bold", "{data.name}" }
                span { class: "truncate text-sm text-muted", "{detail}" }
            }
            StatusPill { status: stock_status(&data.stock_tone), label: data.stock.clone() }
            span { class: "hidden w-[110px] text-right font-bold wide:block", "{data.price}" }
            Btn { kind: "danger-ghost", small: true, icon: "trash", onclick: move |_| a2.invoke_delete_item(id) }
        }
    }
}

#[component]
pub fn ItemsPage() -> Element {
    let ui = use_ui();
    let s = ui.global::<ItemsState>().read().clone();
    let state = ui.global::<ItemsState>();
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4) = (api.clone(), api.clone(), api.clone(), api.clone());
    let n = s.rows.len();
    rsx! {
        div { class: "flex h-full flex-col gap-4 p-4 wide:p-6",
            PageHeader { title: "Items", sub: format!("{n} {}", if n == 1 { "item" } else { "items" }),
                Btn { class: "wide:hidden", icon: "plus", onclick: move |_| a1.invoke_new_item() }
                Btn { class: "hidden wide:inline-flex", text: "New item", icon: "plus", onclick: move |_| a2.invoke_new_item() }
            }
            SearchBox {
                placeholder: "Search by name or code",
                value: s.search.clone(),
                oninput: move |t| {
                    state.set_search(t);
                    a3.invoke_items_search();
                },
            }
            div { class: "glass flex min-h-0 flex-1 flex-col overflow-hidden",
                if s.rows.is_empty() {
                    EmptyState {
                        icon: "package",
                        title: if s.search.is_empty() { "No items yet" } else { "No matching items" },
                        message: if s.search.is_empty() { "Add the products you sell, then record each delivery as a stock batch." } else { "Try a different search." },
                        if s.search.is_empty() {
                            Btn { text: "Add item", icon: "plus", onclick: move |_| a4.invoke_new_item() }
                        }
                    }
                } else {
                    div { class: "ob-scroll min-h-0 flex-1",
                        for row in s.rows.iter() {
                            CatalogRowView { key: "{row.id}", data: row.clone() }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn BatchRowView(b: BatchRow) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let (a1, a2) = (api.clone(), api.clone());
    let id = b.id;
    let mut detail = format!("Received {}", b.received);
    if !b.expiry.is_empty() {
        detail.push_str(&format!(" · expires {}", b.expiry));
    }
    detail.push_str(&format!(" · cost {} · sells at {}", b.cost, b.price));
    let left = if b.empty { "text-danger-fg" } else { "" };
    rsx! {
        div {
            role: "button",
            tabindex: "0",
            class: "flex cursor-pointer items-center gap-3 rounded-sm border-b border-border p-2.5 hover:bg-glass-soft",
            onclick: move |_| a1.invoke_edit_batch(id),
            div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                div { class: "flex items-center gap-2",
                    span { class: "truncate font-bold", "{b.batch_no}" }
                    if b.expired {
                        StatusPill { status: "overdue", label: "Expired" }
                    }
                }
                div { class: "text-sm text-muted", "{detail}" }
            }
            div { class: "flex flex-col items-end gap-0.5",
                span { class: "font-bold {left}", "{b.available} left" }
                span { class: "text-sm text-muted", "of {b.quantity}" }
            }
            Btn { kind: "danger-ghost", small: true, icon: "trash", onclick: move |_| a2.invoke_delete_batch(id) }
        }
    }
}

#[component]
pub fn ItemEditPage() -> Element {
    let ui = use_ui();
    let f = ui.global::<ItemForm>().read().clone();
    let form = ui.global::<ItemForm>();
    let api = ui.global::<Api>();
    let (a1, a2, a3, a4, a5) = (
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
    );
    let (f1, f2, f3, f4, f5) = (
        form.clone(),
        form.clone(),
        form.clone(),
        form.clone(),
        form.clone(),
    );
    let sub = if f.id == 0 {
        "Save the item, then add its stock batches.".to_string()
    } else {
        f.stock_summary.clone()
    };
    rsx! {
        PageScroll {
            PageHeader { title: f.title.clone(), sub,
                Btn { text: "Back", kind: "secondary", icon: "chevron-left", onclick: move |_| a1.invoke_item_back() }
                Btn { text: "Save item", icon: "check", onclick: move |_| a2.invoke_item_save() }
            }
            ErrorBanner { text: f.error.clone() }
            Card {
                SectionTitle { text: "Item" }
                div { class: "flex items-center gap-3.5",
                    Thumb { image: f.image.clone(), size: 72 }
                    div { class: "flex flex-col gap-1.5",
                        Label { text: "Picture (optional)" }
                        div { class: "flex gap-2",
                            Btn {
                                text: if f.has_image { "Change" } else { "Add picture" },
                                icon: "upload",
                                kind: "secondary",
                                small: true,
                                onclick: move |_| a3.invoke_item_pick_image(),
                            }
                            if f.has_image {
                                Btn { text: "Remove", kind: "danger-ghost", small: true, onclick: move |_| a4.invoke_item_remove_image() }
                            }
                        }
                    }
                }
                Field {
                    field: "item.name",
                    label: "Name *",
                    placeholder: "e.g. Wheat flour 1 kg",
                    value: f.name.clone(),
                    oninput: move |t| f1.set_name(t),
                }
                FormRow {
                    Field {
                        field: "item.sku",
                        label: "Code / SKU",
                        placeholder: "Optional",
                        value: f.sku.clone(),
                        oninput: move |t| f2.set_sku(t),
                    }
                    Field {
                        field: "item.unit",
                        label: "Unit",
                        placeholder: "e.g. kg, box, pcs",
                        value: f.unit.clone(),
                        oninput: move |t| f3.set_unit(t),
                    }
                    Field {
                        field: "item.price",
                        label: "Default price",
                        placeholder: "0.00",
                        input_type: "decimal",
                        hint: "Used when a line has no batch.",
                        value: f.price.clone(),
                        oninput: move |t| f4.set_price(t),
                    }
                }
                AreaField {
                    field: "item.notes",
                    label: "Notes",
                    height: 70,
                    value: f.notes.clone(),
                    oninput: move |t| f5.set_notes(t),
                }
            }
            Card {
                SectionTitle {
                    text: "Stock batches",
                    sub: "Each delivery you receive. Orders sell from the batch that expires first.",
                }
                if f.id == 0 {
                    InfoBanner { text: "Save the item first, then add its batches here." }
                } else if f.batches.is_empty() {
                    div { class: "text-muted", "No batches yet. Without batches, stock isn't tracked for this item." }
                }
                div { class: "flex flex-col",
                    for b in f.batches.iter() {
                        BatchRowView { key: "{b.id}", b: b.clone() }
                    }
                }
                if f.id != 0 {
                    div {
                        Btn { text: "Add batch", icon: "plus", kind: "ghost", onclick: move |_| a5.invoke_new_batch() }
                    }
                }
            }
        }
    }
}

#[component]
pub fn BatchDialog() -> Element {
    let ui = use_ui();
    let f = ui.global::<ItemForm>().read().clone();
    let form = ui.global::<ItemForm>();
    let api = ui.global::<Api>();
    let (a1, a2, a3) = (api.clone(), api.clone(), api.clone());
    let (f1, f2, f3, f4, f5, f6) = (
        form.clone(),
        form.clone(),
        form.clone(),
        form.clone(),
        form.clone(),
        form.clone(),
    );
    rsx! {
        Modal {
            title: if f.batch_id == 0 { "New batch" } else { "Edit batch" },
            sub: f.name.clone(),
            onclose: move |_| a1.invoke_batch_cancel(),
            ErrorBanner { text: f.batch_error.clone() }
            FormRow {
                Field {
                    field: "batch.batch-no",
                    label: "Batch number",
                    placeholder: "Left blank: B-0001…",
                    value: f.batch_no.clone(),
                    oninput: move |t| f1.set_batch_no(t),
                }
                Field {
                    field: "batch.quantity",
                    label: "Quantity received *",
                    placeholder: "0",
                    input_type: "decimal",
                    value: f.quantity.clone(),
                    oninput: move |t| f2.set_quantity(t),
                }
            }
            FormRow {
                Field {
                    field: "batch.received-date",
                    label: "Received *",
                    placeholder: "YYYY-MM-DD",
                    value: f.received.clone(),
                    oninput: move |t| f3.set_received(t),
                }
                Field {
                    field: "batch.expiry-date",
                    label: "Expires",
                    placeholder: "YYYY-MM-DD (optional)",
                    value: f.expiry.clone(),
                    oninput: move |t| f4.set_expiry(t),
                }
            }
            FormRow {
                Field {
                    field: "batch.cost",
                    label: "Cost price (each)",
                    placeholder: "0.00",
                    input_type: "decimal",
                    value: f.cost.clone(),
                    oninput: move |t| f5.set_cost(t),
                }
                Field {
                    field: "batch.price",
                    label: "Selling price (each)",
                    placeholder: "0.00",
                    input_type: "decimal",
                    value: f.batch_price.clone(),
                    oninput: move |t| f6.set_batch_price(t),
                }
            }
            div { class: "flex justify-end gap-2",
                Btn { text: "Cancel", kind: "secondary", onclick: move |_| a2.invoke_batch_cancel() }
                Btn { text: "Save batch", icon: "check", onclick: move |_| a3.invoke_batch_save() }
            }
        }
    }
}
