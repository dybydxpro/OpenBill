use dioxus::prelude::*;

use super::orders::{OrderRowView, OrdersHeader};
use crate::bridge::{Api, Bar, DashboardState, NameTotal};
use crate::views::use_ui;
use crate::views::widgets::{Btn, Card, KpiCard, PageHeader, PageScroll, RatioBar, SectionTitle};

#[component]
pub fn BarChart(bars: Vec<Bar>, #[props(default = 170)] height: u32) -> Element {
    rsx! {
        div { class: "flex items-end gap-2.5", style: "height:{height + 44}px",
            for (i, bar) in bars.iter().enumerate() {
                div { key: "{i}", class: "flex min-w-0 flex-1 flex-col items-center justify-end gap-1.5",
                    div { class: "w-full truncate text-center text-xs text-muted", "{bar.value}" }
                    {
                        let h = (height as f32 * bar.ratio).max(6.0);
                        let fill = if bar.ratio > 0.0 {
                            "bg-[linear-gradient(180deg,#5ba9cc_0%,rgb(91_169_204/0.45)_100%)]"
                        } else {
                            "bg-neutral-soft"
                        };
                        rsx! {
                            div { class: "w-[22px] rounded-full transition-[height] duration-500 ease-out wide:w-9 {fill}", style: "height:{h}px" }
                        }
                    }
                    div { class: "text-sm text-muted", "{bar.label}" }
                }
            }
        }
    }
}

#[component]
pub fn BreakdownList(
    rows: Vec<NameTotal>,
    #[props(default = "Nothing to show yet.".to_string())] empty_text: String,
) -> Element {
    rsx! {
        div { class: "flex flex-col gap-3.5",
            if rows.is_empty() {
                div { class: "text-muted", "{empty_text}" }
            }
            for (i, r) in rows.iter().enumerate() {
                div { key: "{i}", class: "flex flex-col gap-1.5",
                    div { class: "flex items-baseline gap-2",
                        span { class: "min-w-0 flex-1 truncate font-semibold", "{r.name}" }
                        span { class: "text-sm text-muted", "{r.detail}" }
                        span { class: "min-w-[70px] text-right font-bold", "{r.total}" }
                    }
                    RatioBar { ratio: r.ratio }
                }
            }
        }
    }
}

const STEPS: [(&str, &str, &str, &str); 3] = [
    (
        "Personalise your invoice template",
        "Add your business name, address, currency and tax settings.",
        "templates",
        "Open templates",
    ),
    (
        "Add your customers",
        "Save names and contact details once, reuse them on every order.",
        "customers",
        "Add customer",
    ),
    (
        "Create your first order",
        "Add items, then generate a PDF invoice in one click.",
        "new-order",
        "New order",
    ),
];

#[component]
fn GettingStarted() -> Element {
    let ui = use_ui();
    let api = ui.global::<Api>();
    rsx! {
        Card { class: "p-7",
            SectionTitle {
                text: "Let's get your business set up",
                sub: "Three quick steps and you'll be sending your first invoice.",
            }
            for (i, (title, body, action, label)) in STEPS.into_iter().enumerate() {
                div { key: "{i}", class: "flex items-center gap-3.5",
                    span { class: "flex h-8 w-8 shrink-0 items-center justify-center self-start rounded-full bg-primary-soft font-bold text-link", "{i + 1}" }
                    div { class: "flex min-w-0 flex-1 flex-col gap-0.5",
                        div { class: "font-bold", "{title}" }
                        div { class: "text-sm text-muted", "{body}" }
                    }
                    {
                        let api = api.clone();
                        let go = move |_| {
                            if action == "new-order" {
                                api.invoke_new_order();
                            } else {
                                api.invoke_navigate(action.to_string());
                            }
                        };
                        let kind = if i == 2 { "primary" } else { "secondary" };
                        rsx! {
                            Btn { class: "wide:hidden", icon: "chevron-right", kind, small: true, onclick: go.clone() }
                            Btn { class: "hidden wide:inline-flex", text: label, icon: "chevron-right", kind, small: true, onclick: go }
                        }
                    }
                }
            }
        }
    }
}

const KPI_ICONS: [&str; 4] = ["wallet", "clock", "alert", "check"];

#[component]
pub fn DashboardPage() -> Element {
    let ui = use_ui();
    let s = ui.global::<DashboardState>().read().clone();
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
            PageHeader { title: s.greeting.clone(), sub: s.today.clone(),
                Btn { class: "wide:hidden", icon: "refresh", kind: "secondary", onclick: move |_| a1.invoke_refresh_dashboard() }
                Btn { class: "hidden wide:inline-flex", text: "Refresh", icon: "refresh", kind: "secondary", onclick: move |_| a2.invoke_refresh_dashboard() }
                Btn { class: "wide:hidden", icon: "plus", onclick: move |_| a3.invoke_new_order() }
                Btn { class: "hidden wide:inline-flex", text: "New order", icon: "plus", onclick: move |_| a4.invoke_new_order() }
            }
            if s.empty {
                GettingStarted {}
            }
            div { class: "flex flex-col gap-3 wide:flex-row wide:gap-4",
                for (i, k) in s.kpis.iter().enumerate() {
                    KpiCard {
                        key: "{i}",
                        label: k.label.clone(),
                        value: k.value.clone(),
                        hint: k.hint.clone(),
                        tone: k.tone.clone(),
                        icon: KPI_ICONS.get(i).copied().unwrap_or("check"),
                    }
                }
            }
            div { class: "flex flex-col gap-4 wide:flex-row",
                Card { class: "wide:flex-[3] min-w-0",

                    div { class: "hidden wide:block",
                        SectionTitle { text: "Sales", sub: "Confirmed and paid orders, last 6 months",
                            div { class: "text-right text-lg font-bold", "{s.monthly_total}" }
                        }
                    }
                    div { class: "wide:hidden",
                        SectionTitle { text: "Sales", sub: format!("Last 6 months · {}", s.monthly_total) }
                    }
                    div { class: "hidden wide:block", BarChart { bars: s.monthly.clone() } }
                    div { class: "wide:hidden", BarChart { bars: s.monthly.clone(), height: 120 } }
                }
                Card { class: "wide:flex-[2] min-w-0",
                    SectionTitle { text: "Orders by status" }
                    BreakdownList { rows: s.statuses.clone() }
                }
            }
            div { class: "glass flex flex-col overflow-hidden",
                div { class: "flex items-center p-5 pb-2",
                    div { class: "flex-1", SectionTitle { text: "Recent orders" } }
                    Btn { text: "View all", kind: "ghost", small: true, icon: "chevron-right", onclick: move |_| a5.invoke_navigate("orders".into()) }
                }
                if s.recent.is_empty() {
                    div { class: "flex h-[60px] items-center justify-center text-muted", "Orders you create will appear here." }
                } else {
                    div { class: "pb-1.5",
                        OrdersHeader {}
                        for row in s.recent.iter() {
                            OrderRowView { key: "{row.id}", data: row.clone() }
                        }
                    }
                }
            }
        }
    }
}
