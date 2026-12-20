use dioxus::prelude::*;

use crate::bridge::{Api, Forms, ItemRow, OrderForm, OrderRow, OrderView, OrdersState, VersionRow};
use crate::views::use_ui;
use crate::views::widgets::{
    AreaField, Btn, Card, Chip, Divider, EmptyState, ErrorBanner, Field, FormRow, InfoBanner,
    Label, Modal, PageHeader, PageScroll, SearchBox, SectionTitle, SelectField, StatusPill,
};

#[component]
pub fn OrdersHeader() -> Element {
    rsx! {
        div { class: "hidden h-[38px] items-center gap-3 border-b border-border bg-glass-soft px-4 text-sm font-semibold text-muted wide:flex",
            span { class: "w-[100px]", "ORDER" }
            span { class: "flex-1", "CUSTOMER" }
            span { class: "w-[92px]", "DATE" }
            span { class: "w-[92px]", "DUE" }
            span { class: "w-[96px]", "INVOICE" }
            span { class: "w-[92px]", "STATUS" }
            span { class: "w-[120px] text-right", "TOTAL" }
        }
    }
}

#[component]
pub fn OrderRowView(data: OrderRow) -> Element {
    let ui = use_ui();
    let (pill_status, pill_label) = if data.overdue {
        ("overdue".to_string(), "Overdue".to_string())
    } else {
        (data.status.clone(), data.status_label.clone())
    };
    let invoice = if data.invoice_no.is_empty() {
        "—".to_string()
    } else if data.versions > 1 {
        format!("{} · v{}", data.invoice_no, data.versions)
    } else {
        data.invoice_no.clone()
    };
    let due_color = if data.overdue {
        "text-danger-fg"
    } else {
        "text-muted"
    };
    let id = data.id;
    rsx! {
        button {
            r#type: "button",
            class: "flex h-16 w-full items-center gap-2.5 border-b border-border px-4 text-left hover:bg-glass-soft wide:h-[52px] wide:gap-3",
            "aria-label": "{data.order_no} {data.customer} {data.total}",
            onclick: move |_| ui.global::<Api>().invoke_open_order(id),

            span { class: "hidden w-[100px] truncate font-semibold text-link wide:block", "{data.order_no}" }
            span { class: "hidden flex-1 truncate wide:block", "{data.customer}" }
            span { class: "hidden w-[92px] text-muted wide:block", "{data.date}" }
            span { class: "hidden w-[92px] wide:block {due_color}", "{data.due}" }
            span { class: "hidden w-[96px] truncate text-sm text-muted wide:block", "{invoice}" }
            span { class: "hidden w-[92px] wide:block",
                StatusPill { status: pill_status.clone(), label: pill_label.clone() }
            }
            span { class: "hidden w-[120px] text-right font-bold wide:block", "{data.total}" }

            span { class: "flex min-w-0 flex-1 flex-col gap-[3px] wide:hidden",
                span { class: "truncate font-semibold", "{data.customer}" }
                span { class: "truncate text-sm text-muted", "{data.order_no} · {data.date}" }
            }
            span { class: "flex flex-col items-end gap-1 wide:hidden",
                span { class: "font-bold", "{data.total}" }
                StatusPill { status: pill_status, label: pill_label }
            }
        }
    }
}

const FILTERS: [(&str, &str); 6] = [
    ("all", "All"),
    ("draft", "Draft"),
    ("confirmed", "Unpaid"),
    ("overdue", "Overdue"),
    ("paid", "Paid"),
    ("cancelled", "Cancelled"),
];

#[component]
pub fn OrdersPage() -> Element {
    let ui = use_ui();
    let s = ui.global::<OrdersState>().read().clone();
    let api = ui.global::<Api>();
    let state = ui.global::<OrdersState>();
    let unfiltered = s.search.is_empty() && s.status_filter == "all";
    let (a1, a2, a3) = (api.clone(), api.clone(), api.clone());
    let (st1, st2) = (state.clone(), state.clone());
    rsx! {
        div { class: "flex h-full flex-col gap-4 p-4 wide:p-6",
            PageHeader { title: "Orders", sub: s.summary.clone(),
                Btn { class: "wide:hidden", icon: "plus", onclick: move |_| a1.invoke_new_order() }
                Btn { class: "hidden wide:inline-flex", text: "New order", icon: "plus", onclick: move |_| a2.invoke_new_order() }
            }
            div { class: "flex flex-col gap-2.5",
                SearchBox {
                    placeholder: "Search by order, invoice or customer",
                    value: s.search.clone(),
                    oninput: move |t| {
                        st1.set_search(t);
                        a3.invoke_orders_search();
                    },
                }
                div { class: "flex gap-2 overflow-x-auto",
                    for (key, label) in FILTERS {
                        Chip {
                            key: "{key}",
                            text: label,
                            active: s.status_filter == key,
                            onclick: {
                                let st = st2.clone();
                                let api = api.clone();
                                move |_| {
                                    st.set_status_filter(key.to_string());
                                    api.invoke_orders_search();
                                }
                            },
                        }
                    }
                }
            }
            div { class: "glass flex min-h-0 flex-1 flex-col overflow-hidden",
                if s.rows.is_empty() {
                    EmptyState {
                        icon: "orders",
                        title: if unfiltered { "No orders yet" } else { "No matching orders" },
                        message: if unfiltered { "Create your first order to start invoicing customers." } else { "Try a different search or filter." },
                        if unfiltered {
                            Btn { text: "Create order", icon: "plus", onclick: move |_| api.invoke_new_order() }
                        }
                    }
                } else {
                    OrdersHeader {}
                    div { class: "ob-scroll min-h-0 flex-1",
                        for row in s.rows.iter() {
                            OrderRowView { key: "{row.id}", data: row.clone() }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn TotalLine(label: String, value: String, #[props(default)] strong: bool) -> Element {
    let (l, v) = if strong {
        ("text-lg font-bold", "text-xl font-extrabold")
    } else {
        ("text-base text-muted", "text-base font-semibold")
    };
    rsx! {
        div { class: "flex items-baseline gap-3",
            span { class: "flex-1 {l}", "{label}" }
            span { class: "text-right {v}", "{value}" }
        }
    }
}

#[component]
fn ItemEditor(item: ItemRow, index: i32, removable: bool, choices: Vec<String>) -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    let key = format!("order.item-{index}-");
    let edit = move |api: crate::bridge::Handle<Api>, field: &'static str| {
        move |t: String| api.invoke_order_item_edited(index, field.to_string(), t)
    };
    let (a1, a2, a3, a4, a5, a6) = (
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
    );
    let (b1, b2, b3, b4, b5) = (
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
    );
    rsx! {
        div { class: "flex flex-col gap-2 border-b border-border py-3 wide:py-1.5",

            div { class: "hidden items-start gap-2.5 wide:flex",
                div { class: "w-[180px] shrink-0",
                    SelectField {
                        field: "{key}item",
                        options: choices.clone(),
                        selected: item.item_index,
                        onselect: move |i| a1.invoke_order_item_chosen(index, i),
                    }
                }
                Field {
                    field: "{key}description",
                    placeholder: "Item or service",
                    value: item.description.clone(),
                    oninput: edit(a2, "description"),
                }
                div { class: "w-[84px] shrink-0",
                    Field {
                        field: "{key}quantity",
                        align_right: true,
                        placeholder: "Qty",
                        input_type: "decimal",
                        value: item.quantity.clone(),
                        oninput: edit(a3, "quantity"),
                    }
                }
                div { class: "w-[120px] shrink-0",
                    Field {
                        field: "{key}price",
                        align_right: true,
                        placeholder: "0.00",
                        input_type: "decimal",
                        value: item.price.clone(),
                        oninput: edit(a4, "price"),
                    }
                }
                div { class: "flex h-control w-[110px] shrink-0 items-center justify-end font-semibold", "{item.amount}" }
                Btn {
                    kind: "danger-ghost",
                    small: true,
                    icon: "trash",
                    enabled: removable,
                    onclick: move |_| a5.invoke_order_remove_item(index),
                }
            }
            if item.has_batches || !item.note.is_empty() {
                div { class: "hidden items-start gap-2.5 pl-[190px] wide:flex",
                    if item.has_batches {
                        div { class: "w-[320px]",
                            SelectField {
                                field: "{key}batch",
                                options: item.batch_choices.clone(),
                                selected: item.batch_index,
                                onselect: move |i| a6.invoke_order_batch_chosen(index, i),
                            }
                        }
                    }
                    if !item.note.is_empty() {
                        div { class: "flex h-control min-w-0 flex-1 items-center truncate text-sm text-muted", "{item.note}" }
                    }
                }
            }

            div { class: "flex flex-col gap-3.5 wide:hidden",
                div { class: "flex items-center gap-2",
                    div { class: "flex-1", Label { text: format!("Item {}", index + 1) } }
                    Btn {
                        text: "Remove",
                        kind: "danger-ghost",
                        small: true,
                        icon: "trash",
                        enabled: removable,
                        onclick: move |_| b1.invoke_order_remove_item(index),
                    }
                }
                SelectField {
                    field: "{key}item",
                    label: "From your items",
                    options: choices,
                    selected: item.item_index,
                    onselect: move |i| b2.invoke_order_item_chosen(index, i),
                }
                if item.has_batches {
                    SelectField {
                        field: "{key}batch",
                        options: item.batch_choices.clone(),
                        selected: item.batch_index,
                        onselect: move |i| b3.invoke_order_batch_chosen(index, i),
                    }
                }
                Field {
                    field: "{key}description",
                    label: "Item or service *",
                    placeholder: "What you sold",
                    hint: item.note.clone(),
                    value: item.description.clone(),
                    oninput: edit(b4, "description"),
                }
                Field {
                    field: "{key}quantity",
                    label: "Quantity *",
                    placeholder: "1",
                    input_type: "decimal",
                    value: item.quantity.clone(),
                    oninput: edit(b5, "quantity"),
                }
                Field {
                    field: "{key}price",
                    label: "Unit price",
                    placeholder: "0.00",
                    input_type: "decimal",
                    value: item.price.clone(),
                    oninput: edit(api, "price"),
                }
                div { class: "flex",
                    span { class: "flex-1 text-muted", "Amount" }
                    span { class: "font-bold", "{item.amount}" }
                }
            }
        }
    }
}

#[component]
pub fn OrderEditPage() -> Element {
    let ui = use_ui();
    let f = ui.global::<OrderForm>().read().clone();
    let form = ui.global::<OrderForm>();
    let api = ui.global::<Api>();
    let forms = ui.global::<Forms>();
    let items_error = forms.invoke_error_for("order.items".into(), forms.get_errors_version());
    let removable = f.items.len() > 1;
    let sub = if f.id == 0 {
        "Fill in the details, add items, then save."
    } else {
        "Changes don't affect invoices already generated."
    };
    let tax_rate_label = format!("{} rate %", f.tax_label);

    let (a_cancel1, a_save1, a_cancel2, a_save2) =
        (api.clone(), api.clone(), api.clone(), api.clone());
    let (a_search, a_cust, a_new_c, a_tpl, a_add) = (
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
        api.clone(),
    );
    let (fm1, fm2, fm3, fm4, fm5, fm6) = (
        form.clone(),
        form.clone(),
        form.clone(),
        form.clone(),
        form.clone(),
        form.clone(),
    );
    let (fm7, fm9) = (form.clone(), form.clone());

    let discount = {
        let (form, api) = (form.clone(), api.clone());
        move |t: String| {
            form.set_discount(t);
            api.invoke_order_recalc();
        }
    };
    let tax_rate = {
        let (form, api) = (form.clone(), api.clone());
        move |t: String| {
            form.set_tax_rate(t);
            api.invoke_order_recalc();
        }
    };
    let notes = move |t: String| fm9.set_notes(t);
    let totals = rsx! {
        TotalLine { label: "Subtotal", value: f.subtotal.clone() }
        TotalLine { label: "Discount", value: f.discount_total.clone() }
        TotalLine { label: f.tax_label.clone(), value: f.tax_total.clone() }
        Divider {}
        TotalLine { label: "Total", value: f.total.clone(), strong: true }
    };

    rsx! {
        PageScroll {
            PageHeader { title: f.title.clone(), sub,
                Btn { text: "Cancel", kind: "secondary", onclick: move |_| a_cancel1.invoke_order_cancel() }
                Btn { text: "Save order", icon: "check", onclick: move |_| a_save1.invoke_order_save() }
            }
            ErrorBanner { text: f.error.clone() }
            Card {
                SectionTitle { text: "Customer & details" }
                div { class: "flex flex-col gap-1.5",
                    Label { text: "Customer *" }
                    Field {
                        placeholder: "Find by name or phone number",
                        value: f.customer_search.clone(),
                        oninput: move |t| {
                            fm1.set_customer_search(t);
                            a_search.invoke_order_customer_search();
                        },
                    }
                    div { class: "flex items-start gap-2.5",
                        SelectField {
                            field: "order.customer",
                            placeholder: "Choose a customer",
                            options: f.customers.clone(),
                            selected: f.customer_index,
                            onselect: move |i| {
                                fm2.set_customer_index(i);
                                a_cust.invoke_order_customer_chosen(i);
                            },
                        }
                        Btn { class: "wide:hidden", icon: "plus", kind: "secondary", onclick: { let a = a_new_c.clone(); move |_| a.invoke_new_customer(true) } }
                        Btn { class: "hidden wide:inline-flex", text: "New customer", icon: "plus", kind: "secondary", onclick: move |_| a_new_c.invoke_new_customer(true) }
                    }
                }
                FormRow {
                    Field {
                        field: "order.order-date",
                        label: "Order date *",
                        placeholder: "YYYY-MM-DD",
                        value: f.order_date.clone(),
                        oninput: move |t| fm3.set_order_date(t),
                    }
                    Field {
                        field: "order.due-date",
                        label: "Due date *",
                        placeholder: "YYYY-MM-DD",
                        value: f.due_date.clone(),
                        oninput: move |t| fm4.set_due_date(t),
                    }
                    SelectField {
                        label: "Status",
                        options: f.statuses.clone(),
                        selected: f.status_index,
                        onselect: move |i| fm5.set_status_index(i),
                    }
                    SelectField {
                        label: "Invoice template",
                        options: f.templates.clone(),
                        selected: f.template_index,
                        onselect: move |i| {
                            fm6.set_template_index(i);
                            a_tpl.invoke_order_template_chosen(i);
                        },
                    }
                }
            }
            Card {
                SectionTitle { text: "Items", sub: "Quantities can be decimals, e.g. 1.5 kg." }
                div { class: "hidden gap-2.5 wide:flex",
                    span { class: "w-[180px]", Label { text: "Item" } }
                    span { class: "flex-1", Label { text: "Description" } }
                    span { class: "w-[84px] text-right", Label { text: "Qty" } }
                    span { class: "w-[120px] text-right", Label { text: "Unit price" } }
                    span { class: "w-[110px] text-right", Label { text: "Amount" } }
                    span { class: "w-[var(--ob-control-sm)]" }
                }
                if !items_error.is_empty() {
                    div { class: "text-sm font-semibold text-danger-fg", role: "alert", "{items_error}" }
                }
                div { class: "flex flex-col",
                    for (i, item) in f.items.iter().enumerate() {
                        ItemEditor {
                            key: "{i}",
                            item: item.clone(),
                            index: i as i32,
                            removable,
                            choices: f.item_choices.clone(),
                        }
                    }
                }
                div {
                    Btn { text: "Add item", icon: "plus", kind: "ghost", onclick: move |_| a_add.invoke_order_add_item() }
                }
            }
            Card {
                SectionTitle { text: "Summary" }

                div { class: "hidden gap-6 wide:flex",
                    AreaField {
                        label: "Notes (printed on the invoice)",
                        placeholder: "Delivery details, references…",
                        height: 150,
                        value: f.notes.clone(),
                        oninput: notes.clone(),
                    }
                    div { class: "flex w-[320px] shrink-0 flex-col gap-2.5",
                        div { class: "flex gap-3",
                            Field {
                                field: "order.discount",
                                label: "Discount",
                                placeholder: "0.00",
                                input_type: "decimal",
                                value: f.discount.clone(),
                                oninput: discount.clone(),
                            }
                            Field {
                                field: "order.tax-rate",
                                label: tax_rate_label.clone(),
                                placeholder: "0",
                                input_type: "decimal",
                                value: f.tax_rate.clone(),
                                oninput: tax_rate.clone(),
                            }
                        }
                        {totals.clone()}
                    }
                }

                div { class: "flex flex-col gap-3.5 wide:hidden",
                    Field {
                        field: "order.discount",
                        label: "Discount",
                        placeholder: "0.00",
                        input_type: "decimal",
                        value: f.discount.clone(),
                        oninput: discount,
                    }
                    Field {
                        field: "order.tax-rate",
                        label: tax_rate_label,
                        placeholder: "0",
                        input_type: "decimal",
                        value: f.tax_rate.clone(),
                        oninput: tax_rate,
                    }
                    {totals}
                    AreaField {
                        label: "Notes (printed on the invoice)",
                        value: f.notes.clone(),
                        oninput: move |t| fm7.set_notes(t),
                    }
                }
            }
            div { class: "flex justify-end gap-2",
                Btn { text: "Cancel", kind: "secondary", onclick: move |_| a_cancel2.invoke_order_cancel() }
                Btn { text: "Save order", icon: "check", onclick: move |_| a_save2.invoke_order_save() }
            }
        }
    }
}

#[component]
fn VersionRowView(v: VersionRow) -> Element {
    let ui = use_ui();
    let (open, download) = (ui.global::<Api>(), ui.global::<Api>());
    let (row, badge, badge_text) = if v.latest {
        ("bg-primary-soft", "bg-primary", "text-on-primary")
    } else {
        ("", "bg-neutral-soft", "text-muted")
    };
    let detail = if v.note.is_empty() {
        v.created.clone()
    } else {
        format!("{} · {}", v.created, v.note)
    };
    let id = v.id;
    rsx! {
        div { class: "flex items-center gap-2.5 rounded-sm p-2.5 {row}",
            span { class: "flex h-9 w-9 shrink-0 items-center justify-center rounded-full text-sm font-bold {badge} {badge_text}", "v{v.version}" }
            div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                div { class: "flex items-baseline gap-1.5",
                    span { class: "font-bold", "{v.total}" }
                    if v.latest {
                        span { class: "text-xs font-bold text-link", "Latest" }
                    }
                }
                div { class: "truncate text-xs text-muted", "{detail}" }
            }
            Btn { kind: "ghost", small: true, icon: "open", onclick: move |_| open.invoke_open_version(id) }
            Btn { kind: "ghost", small: true, icon: "download", onclick: move |_| download.invoke_download_version(id) }
        }
    }
}

#[component]
fn OrderItemsCard() -> Element {
    let ui = use_ui();
    let v = ui.global::<OrderView>().read().clone();
    rsx! {
        Card {
            SectionTitle { text: "Items" }
            div { class: "flex flex-col",
                for (i, item) in v.items.iter().enumerate() {
                    div { key: "{i}", class: "flex gap-3 border-b border-border py-2.5",
                        div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                            div { class: "break-words", "{item.description}" }
                            div { class: "text-sm text-muted",
                                "{item.quantity} × {item.price}"
                                if !item.note.is_empty() { " · {item.note}" }
                            }
                        }
                        div { class: "text-right font-semibold", "{item.amount}" }
                    }
                }
            }
            div { class: "flex flex-col gap-2",
                TotalLine { label: "Subtotal", value: v.subtotal.clone() }
                if v.has_discount {
                    TotalLine { label: "Discount", value: v.discount.clone() }
                }
                TotalLine { label: v.tax_label.clone(), value: v.tax.clone() }
                Divider {}
                TotalLine { label: "Total", value: v.total.clone(), strong: true }
            }
            if !v.notes.is_empty() {
                div { class: "flex flex-col gap-1",
                    Label { text: "NOTES" }
                    div { class: "whitespace-pre-wrap text-muted", "{v.notes}" }
                }
            }
        }
    }
}

#[component]
fn DetailLine(label: &'static str, value: String, #[props(default)] alert: bool) -> Element {
    let color = if alert { "text-danger-fg" } else { "" };
    rsx! {
        div { class: "flex gap-3",
            span { class: "text-muted", "{label}" }
            span { class: "min-w-0 flex-1 truncate text-right {color}", "{value}" }
        }
    }
}

#[component]
fn OrderSideCards() -> Element {
    let ui = use_ui();
    let v = ui.global::<OrderView>().read().clone();
    let api = ui.global::<Api>();
    let view = ui.global::<OrderView>();
    let (a1, a2, a3, a4) = (api.clone(), api.clone(), api.clone(), api.clone());
    let id = v.id;
    let invoice_sub = if v.invoice_no.is_empty() {
        "Not generated yet".to_string()
    } else {
        let n = v.versions.len();
        format!(
            "{} · {n} {}",
            v.invoice_no,
            if n == 1 { "version" } else { "versions" }
        )
    };
    let paid_or_cancelled = v.status == "paid" || v.status == "cancelled";
    rsx! {
        div { class: "flex flex-col gap-[18px]",
            Card {
                SectionTitle { text: "Details" }
                div { class: "flex flex-col gap-2",
                    div { class: "flex gap-3",
                        span { class: "text-muted", "Customer" }
                        span { class: "min-w-0 flex-1 truncate text-right font-semibold", "{v.customer}" }
                    }
                    DetailLine { label: "Contact", value: if v.customer_contact.is_empty() { "—".to_string() } else { v.customer_contact.clone() } }
                    DetailLine { label: "Order date", value: v.date.clone() }
                    DetailLine { label: "Due date", value: v.due.clone(), alert: v.overdue }
                    DetailLine { label: "Template", value: v.template_name.clone() }
                }
            }
            Card {
                SectionTitle { text: "Payment status" }
                if v.status == "draft" {
                    InfoBanner { text: "Drafts don't count towards sales. Generating an invoice confirms the order." }
                }
                div { class: "flex flex-wrap gap-2",
                    if !paid_or_cancelled {
                        Btn { text: "Mark as paid", icon: "check", onclick: move |_| a1.invoke_set_order_status(id, "paid".into()) }
                    } else {
                        Btn {
                            text: if v.status == "paid" { "Mark unpaid" } else { "Reopen" },
                            kind: "secondary",
                            onclick: move |_| a2.invoke_set_order_status(id, "confirmed".into()),
                        }
                    }
                    if v.status != "cancelled" {
                        Btn { text: "Cancel order", kind: "danger-ghost", onclick: move |_| a3.invoke_set_order_status(id, "cancelled".into()) }
                    }
                }
            }
            Card {
                SectionTitle { text: "Invoice", sub: invoice_sub }
                if v.invoice_no.is_empty() {
                    InfoBanner { text: "Generate a PDF invoice from this order. If you edit the order later, generate again to create a new version — earlier versions are kept." }
                    div {
                        Btn {
                            text: "Generate invoice",
                            icon: "invoice",
                            enabled: v.status != "cancelled",
                            onclick: move |_| a4.invoke_generate_invoice(),
                        }
                    }
                } else {
                    div { class: "flex flex-col gap-1.5",
                        for row in v.versions.iter() {
                            VersionRowView { key: "{row.id}", v: row.clone() }
                        }
                        div { class: "pt-1.5",
                            Btn {
                                text: "Generate new version",
                                icon: "refresh",
                                kind: "secondary",
                                enabled: v.status != "cancelled",
                                onclick: move |_| {
                                    view.set_version_note(String::new());
                                    view.set_generate_visible(true);
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn OrderViewPage() -> Element {
    let ui = use_ui();
    let v = ui.global::<OrderView>().read().clone();
    let api = ui.global::<Api>();
    let (a1, a2, a3) = (api.clone(), api.clone(), api.clone());
    let id = v.id;
    let (pill_status, pill_label) = if v.overdue {
        ("overdue".to_string(), "Overdue".to_string())
    } else {
        (v.status.clone(), v.status_label.clone())
    };
    rsx! {
        PageScroll {
            div {
                Btn { text: "All orders", icon: "chevron-left", kind: "ghost", small: true, onclick: move |_| a1.invoke_navigate("orders".into()) }
            }
            PageHeader { title: v.order_no.clone(), sub: format!("{} · {}", v.customer, v.total),
                StatusPill { status: pill_status, label: pill_label }
                Btn { class: "wide:hidden", icon: "edit", kind: "secondary", onclick: { let a = a2.clone(); move |_| a.invoke_edit_order(id) } }
                Btn { class: "hidden wide:inline-flex", text: "Edit", icon: "edit", kind: "secondary", onclick: move |_| a2.invoke_edit_order(id) }
                if v.invoice_no.is_empty() {
                    Btn { icon: "trash", kind: "danger-ghost", onclick: move |_| a3.invoke_delete_order(id) }
                }
            }

            div { class: "flex flex-col-reverse gap-[18px] wide:flex-row wide:items-start",
                div { class: "min-w-0 flex-1", OrderItemsCard {} }
                div { class: "wide:w-[380px] wide:shrink-0", OrderSideCards {} }
            }
        }
    }
}

#[component]
pub fn GenerateInvoiceDialog() -> Element {
    let ui = use_ui();
    let v = ui.global::<OrderView>().read().clone();
    let view = ui.global::<OrderView>();
    let api = ui.global::<Api>();
    let (vw1, vw2, vw3) = (view.clone(), view.clone(), view.clone());
    let (a1, a2) = (api.clone(), api.clone());
    rsx! {
        Modal {
            title: if v.invoice_no.is_empty() { "Generate invoice" } else { "New invoice version" },
            sub: "A snapshot of the order, customer and template is saved as a new version. Earlier versions stay available.",
            onclose: move |_| vw1.set_generate_visible(false),
            Field {
                label: "What changed? (optional)",
                placeholder: "e.g. Added delivery charge",
                value: v.version_note.clone(),
                oninput: move |t| vw2.set_version_note(t),
                onaccept: move |_| a1.invoke_generate_invoice(),
            }
            div { class: "flex justify-end gap-2",
                Btn { text: "Cancel", kind: "secondary", onclick: move |_| vw3.set_generate_visible(false) }
                Btn { text: "Generate", icon: "invoice", onclick: move |_| a2.invoke_generate_invoice() }
            }
        }
    }
}
