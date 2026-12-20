use dioxus::prelude::*;

use super::screens;
use super::widgets::Icon;
use super::{APP_ICON, use_ui};
use crate::bridge::{Api, AppState, MainWindow};

struct NavEntry {
    key: &'static str,
    label: &'static str,
    short: &'static str,
    icon: &'static str,
}

const ENTRIES: [NavEntry; 8] = [
    NavEntry {
        key: "dashboard",
        label: "Dashboard",
        short: "Home",
        icon: "dashboard",
    },
    NavEntry {
        key: "orders",
        label: "Orders",
        short: "Orders",
        icon: "orders",
    },
    NavEntry {
        key: "invoices",
        label: "Invoices",
        short: "Invoices",
        icon: "invoice",
    },
    NavEntry {
        key: "customers",
        label: "Customers",
        short: "Clients",
        icon: "customers",
    },
    NavEntry {
        key: "items",
        label: "Items & stock",
        short: "Items",
        icon: "package",
    },
    NavEntry {
        key: "templates",
        label: "Templates",
        short: "Templates",
        icon: "template",
    },
    NavEntry {
        key: "reports",
        label: "Reports",
        short: "Reports",
        icon: "reports",
    },
    NavEntry {
        key: "settings",
        label: "Backup & settings",
        short: "Settings",
        icon: "settings",
    },
];

const PRIMARY: usize = 4;

fn is_active(page: &str, key: &str) -> bool {
    key == page
        || (key == "orders" && (page == "order-edit" || page == "order-view"))
        || (key == "templates" && page == "template-edit")
        || (key == "items" && page == "item-edit")
}

fn in_more(page: &str) -> bool {
    matches!(
        page,
        "templates" | "template-edit" | "items" | "item-edit" | "reports" | "settings"
    )
}

fn navigate(ui: &MainWindow, key: &str) {
    ui.global::<AppState>().set_more_open(false);
    ui.global::<Api>().invoke_navigate(key.to_string());
}

#[component]
pub fn Shell() -> Element {
    let ui = use_ui();
    let page = ui.global::<AppState>().get_page();
    let more_open = ui.global::<AppState>().get_more_open();
    rsx! {
        div { class: "flex h-full",
            div { class: "hidden py-3.5 pl-3.5 wide:flex",
                Sidebar {}
            }
            div { class: "flex min-w-0 flex-1 flex-col",
                div { class: "wide:hidden", TopBar {} }
                main { class: "relative min-h-0 flex-1",
                    match page.as_str() {
                        "dashboard" => rsx! { screens::dashboard::DashboardPage {} },
                        "orders" => rsx! { screens::orders::OrdersPage {} },
                        "order-edit" => rsx! { screens::orders::OrderEditPage {} },
                        "order-view" => rsx! { screens::orders::OrderViewPage {} },
                        "invoices" => rsx! { screens::invoices::InvoicesPage {} },
                        "customers" => rsx! { screens::customers::CustomersPage {} },
                        "items" => rsx! { screens::items::ItemsPage {} },
                        "item-edit" => rsx! { screens::items::ItemEditPage {} },
                        "templates" => rsx! { screens::templates::TemplatesPage {} },
                        "template-edit" => rsx! { screens::templates::TemplateEditPage {} },
                        "reports" => rsx! { screens::reports::ReportsPage {} },
                        "settings" => rsx! { screens::settings::SettingsPage {} },
                        _ => rsx! {},
                    }
                    if more_open {
                        div { class: "wide:hidden", MoreSheet {} }
                    }
                }
                div { class: "px-3 pt-1.5 pb-2.5 wide:hidden", BottomNav {} }
            }
        }
    }
}

#[component]
fn Sidebar() -> Element {
    let ui = use_ui();
    let page = ui.global::<AppState>().get_page();
    let business = ui.global::<AppState>().get_business_name();
    let lock_ui = ui.clone();
    rsx! {
        nav { class: "glass flex w-[236px] flex-col gap-1 p-3.5",
            div { class: "flex items-center gap-2.5 p-1.5 pb-[22px]",
                img { class: "h-[38px] w-[38px]", src: APP_ICON, alt: "" }
                div { class: "flex min-w-0 flex-col gap-px",
                    div { class: "text-lg font-bold", "OpenBill" }
                    div { class: "truncate text-xs text-muted", "{business}" }
                }
            }
            for entry in ENTRIES.iter() {
                SideNavItem {
                    key: "{entry.key}",
                    page_key: entry.key,
                    label: entry.label,
                    icon: entry.icon,
                    active: is_active(&page, entry.key),
                }
            }
            div { class: "flex-1" }
            button {
                r#type: "button",
                class: "flex h-11 items-center gap-3 rounded-full pl-4 text-base text-muted hover:bg-glass-soft",
                onclick: move |_| lock_ui.global::<Api>().invoke_lock(),
                Icon { name: "lock", size: 19 }
                "Lock"
            }
        }
    }
}

#[component]
fn SideNavItem(
    page_key: &'static str,
    label: &'static str,
    icon: &'static str,
    active: bool,
) -> Element {
    let ui = use_ui();
    let look = if active {
        "bg-primary hover:bg-primary-hover text-on-primary font-bold border border-accent-border shadow-glow"
    } else {
        "hover:bg-glass-soft text-muted font-medium"
    };
    rsx! {
        button {
            r#type: "button",
            role: "tab",
            "aria-selected": if active { "true" } else { "false" },
            class: "flex h-11 items-center gap-3 rounded-full pl-4 text-base transition-colors duration-100 {look}",
            onclick: move |_| navigate(&ui, page_key),
            Icon { name: icon, size: 19 }
            "{label}"
        }
    }
}

#[component]
fn TopBar() -> Element {
    let ui = use_ui();
    let business = ui.global::<AppState>().get_business_name();
    rsx! {
        div { class: "flex h-14 items-center gap-2.5 pr-2 pl-4",
            img { class: "h-8 w-8", src: APP_ICON, alt: "" }
            div { class: "min-w-0 flex-1 truncate text-lg font-bold", "{business}" }
            button {
                r#type: "button",
                "aria-label": "Lock",
                class: "flex h-10 w-10 items-center justify-center rounded-full border border-glass-edge bg-glass-soft text-muted hover:bg-glass-strong",
                onclick: move |_| ui.global::<Api>().invoke_lock(),
                Icon { name: "lock", size: 20 }
            }
        }
    }
}

#[component]
fn BottomNav() -> Element {
    let ui = use_ui();
    let app = ui.global::<AppState>();
    let page = app.get_page();
    let more_open = app.get_more_open();
    let more_ui = ui.clone();
    rsx! {
        nav { class: "flex h-[66px] rounded-full border border-glass-edge bg-glass-strong px-1.5 shadow-[0_6px_24px_var(--ob-shadow)]",
            for entry in ENTRIES[..PRIMARY].iter() {
                BottomTab {
                    key: "{entry.key}",
                    page_key: entry.key,
                    label: entry.short,
                    icon: entry.icon,
                    active: !more_open && is_active(&page, entry.key),
                }
            }
            button {
                r#type: "button",
                role: "tab",
                class: "flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5",
                onclick: move |_| {
                    let app = more_ui.global::<AppState>();
                    app.set_more_open(!app.get_more_open());
                },
                TabFace { label: "More", icon: "more", active: more_open || in_more(&page) }
            }
        }
    }
}

#[component]
fn BottomTab(
    page_key: &'static str,
    label: &'static str,
    icon: &'static str,
    active: bool,
) -> Element {
    let ui = use_ui();
    rsx! {
        button {
            r#type: "button",
            role: "tab",
            "aria-selected": if active { "true" } else { "false" },
            class: "flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5",
            onclick: move |_| navigate(&ui, page_key),
            TabFace { label, icon, active }
        }
    }
}

#[component]
fn TabFace(label: &'static str, icon: &'static str, active: bool) -> Element {
    let (circle, text) = if active {
        (
            "bg-primary text-on-primary border border-accent-border",
            "text-link font-bold",
        )
    } else {
        ("text-subtle", "text-muted font-medium")
    };
    rsx! {
        span { class: "flex h-[38px] w-[38px] items-center justify-center rounded-full transition-colors duration-150 {circle}",
            Icon { name: icon, size: 20 }
        }
        span { class: "max-w-full truncate text-xs {text}", "{label}" }
    }
}

#[component]
fn MoreSheet() -> Element {
    let ui = use_ui();
    let page = ui.global::<AppState>().get_page();
    let close_ui = ui.clone();
    let lock_ui = ui.clone();
    rsx! {
        div {
            class: "absolute inset-0 z-30 flex items-end bg-scrim",
            onclick: move |_| close_ui.global::<AppState>().set_more_open(false),
            div {
                class: "ob-rise flex w-full flex-col gap-1 rounded-[26px] border border-glass-edge bg-dialog p-4 pb-6 shadow-dialog",
                onclick: move |e| e.stop_propagation(),
                div { class: "flex justify-center pb-2",
                    span { class: "h-1 w-10 rounded-sm bg-border" }
                }
                for entry in ENTRIES[PRIMARY..].iter() {
                    MoreRow {
                        key: "{entry.key}",
                        page_key: entry.key,
                        label: if entry.key == "templates" { "Invoice templates" } else { entry.label },
                        icon: entry.icon,
                        active: is_active(&page, entry.key),
                    }
                }
                div { class: "my-1 h-px bg-border" }
                button {
                    r#type: "button",
                    class: "flex h-14 items-center gap-3.5 rounded-sm px-3 text-left active:bg-primary-soft-2",
                    onclick: move |_| {
                        lock_ui.global::<AppState>().set_more_open(false);
                        lock_ui.global::<Api>().invoke_lock();
                    },
                    span { class: "flex h-[38px] w-[38px] items-center justify-center rounded-full bg-danger-soft text-danger-fg",
                        Icon { name: "lock", size: 19 }
                    }
                    span { class: "flex-1 text-lg font-semibold text-danger-fg", "Lock" }
                }
            }
        }
    }
}

#[component]
fn MoreRow(
    page_key: &'static str,
    label: &'static str,
    icon: &'static str,
    active: bool,
) -> Element {
    let ui = use_ui();
    let bg = if active { "bg-primary-soft" } else { "" };
    rsx! {
        button {
            r#type: "button",
            class: "flex h-14 items-center gap-3.5 rounded-sm px-3 text-left active:bg-primary-soft-2 {bg}",
            onclick: move |_| navigate(&ui, page_key),
            span { class: "flex h-[38px] w-[38px] items-center justify-center rounded-full bg-primary-soft text-link",
                Icon { name: icon, size: 19 }
            }
            span { class: "flex-1 text-lg font-semibold", "{label}" }
            Icon { name: "chevron-right", size: 16, class: "text-subtle" }
        }
    }
}

#[component]
pub fn Toast() -> Element {
    let ui = use_ui();
    let app = ui.global::<AppState>();
    if !app.get_toast_visible() {
        return rsx! {};
    }
    let kind = app.get_toast_kind();
    let text = app.get_toast_text();
    let (tone, icon) = match kind.as_str() {
        "error" => ("bg-danger text-ink", "alert"),
        "success" => ("bg-success text-ink", "check"),
        _ => ("bg-primary text-on-primary", "info"),
    };

    let lift = if app.get_screen() == "app" {
        "bottom-[94px] wide:bottom-6"
    } else {
        "bottom-6"
    };
    rsx! {
        div { class: "pointer-events-none absolute inset-x-0 z-50 flex justify-center px-4 {lift}",
            div {
                class: "ob-rise pointer-events-auto flex min-h-12 w-fit max-w-[560px] min-w-[280px] items-center gap-2.5 rounded-md border border-glass-edge bg-dialog py-[13px] pr-1.5 pl-3.5 shadow-[0_4px_18px_var(--ob-shadow)]",
                role: "status",
                span { class: "flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-full border border-accent-border {tone}",
                    Icon { name: icon, size: 13 }
                }
                span { class: "flex-1 text-base", "{text}" }
                button {
                    r#type: "button",
                    "aria-label": "Dismiss",
                    class: "flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-muted hover:bg-glass-soft",
                    onclick: move |_| ui.global::<Api>().invoke_dismiss_toast(),
                    Icon { name: "close", size: 15 }
                }
            }
        }
    }
}
