use dioxus::prelude::*;

use super::dashboard::{BarChart, BreakdownList};
use super::orders::{OrderRowView, OrdersHeader};
use crate::bridge::{Api, ReportsState};
use crate::views::use_ui;
use crate::views::widgets::{
    Btn, Card, Chip, ErrorBanner, Field, KpiCard, PageHeader, PageScroll, SectionTitle, SelectField,
};

const PRESETS: [(&str, &str); 4] = [
    ("this-month", "This month"),
    ("last-month", "Last month"),
    ("this-year", "This year"),
    ("all", "All time"),
];

#[component]
pub fn ReportsPage() -> Element {
    let ui = use_ui();
    let s = ui.global::<ReportsState>().read().clone();
    let st = ui.global::<ReportsState>();
    let api = ui.global::<Api>();
    let (a1, a2, a3) = (api.clone(), api.clone(), api.clone());
    let (st1, st2, st3, st4) = (st.clone(), st.clone(), st.clone(), st.clone());
    let orders_sub = if s.rows.is_empty() {
        "No orders match these filters.".to_string()
    } else {
        format!("{} shown", s.rows.len())
    };
    rsx! {
        PageScroll {
            PageHeader { title: "Reports", sub: s.range_label.clone(),
                Btn { class: "wide:hidden", icon: "download", kind: "secondary", onclick: move |_| a1.invoke_export_report() }
                Btn { class: "hidden wide:inline-flex", text: "Export CSV", icon: "download", kind: "secondary", onclick: move |_| a2.invoke_export_report() }
            }
            Card {
                div { class: "flex flex-wrap gap-2",
                    for (key, label) in PRESETS {
                        {
                            let api = api.clone();
                            rsx! {
                                Chip { key: "{key}", text: label, active: false, onclick: move |_| api.invoke_report_preset(key.to_string()) }
                            }
                        }
                    }
                }
                div { class: "flex flex-col gap-3 wide:flex-row wide:items-end",
                    div { class: "flex flex-1 gap-2.5 wide:gap-3",
                        Field {
                            label: "From",
                            placeholder: "YYYY-MM-DD",
                            value: s.from.clone(),
                            oninput: move |t| st1.set_from(t),
                            onaccept: { let a = a3.clone(); move |_| a.invoke_run_report() },
                        }
                        Field {
                            label: "To",
                            placeholder: "YYYY-MM-DD",
                            value: s.to.clone(),
                            oninput: move |t| st2.set_to(t),
                            onaccept: { let a = a3.clone(); move |_| a.invoke_run_report() },
                        }
                    }
                    SelectField {
                        label: "Status",
                        options: s.statuses.clone(),
                        selected: s.status_index,
                        onselect: move |i| st3.set_status_index(i),
                    }
                    SelectField {
                        label: "Customer",
                        options: s.customers.clone(),
                        selected: s.customer_index,
                        onselect: move |i| st4.set_customer_index(i),
                    }
                    Btn { text: "Apply", icon: "filter", onclick: move |_| a3.invoke_run_report() }
                }
                ErrorBanner { text: s.error.clone() }
            }
            for row in [&s.kpis, &s.kpis_2] {
                div { class: "flex flex-col gap-3 wide:flex-row wide:gap-4",
                    for (i, k) in row.iter().enumerate() {
                        KpiCard { key: "{i}", label: k.label.clone(), value: k.value.clone(), hint: k.hint.clone(), tone: k.tone.clone() }
                    }
                }
            }
            div { class: "flex flex-col gap-4 wide:flex-row",
                Card { class: "min-w-0 wide:flex-[3]",
                    SectionTitle { text: "Sales by month" }
                    div { class: "hidden wide:block", BarChart { bars: s.by_month.clone() } }
                    div { class: "wide:hidden", BarChart { bars: s.by_month.clone(), height: 120 } }
                }
                Card { class: "min-w-0 wide:flex-[2]",
                    SectionTitle { text: "Top customers" }
                    BreakdownList { rows: s.by_customer.clone(), empty_text: "No sales in this range." }
                }
            }
            div { class: "glass flex flex-col overflow-hidden",
                div { class: "p-5 pb-2",
                    SectionTitle { text: "Orders", sub: orders_sub }
                }
                if !s.rows.is_empty() {
                    div { class: "pb-1.5",
                        OrdersHeader {}
                        for row in s.rows.iter() {
                            OrderRowView { key: "{row.id}", data: row.clone() }
                        }
                    }
                }
            }
        }
    }
}
