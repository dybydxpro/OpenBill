use app_core::libraries::Money;
use app_core::services::ReportService;
use chrono::{Local, Timelike};
use slint::ComponentHandle;
use std::rc::Rc;

use crate::libraries::ViewMapper;
use crate::models::Ctx;
use crate::{Api, Bar, DashboardState, Kpi, NameTotal};

pub(crate) struct DashboardViewModel;

impl DashboardViewModel {
    pub(crate) fn init(ctx: &Rc<Ctx>) {
        let c = ctx.clone();
        ctx.ui()
            .global::<Api>()
            .on_refresh_dashboard(move || Self::refresh(&c));
    }

    fn kpi(label: &str, value: String, hint: String, tone: &str) -> Kpi {
        Kpi {
            label: label.into(),
            value: value.into(),
            hint: hint.into(),
            tone: tone.into(),
        }
    }

    fn plural(n: i64, one: &str, many: &str) -> String {
        format!("{n} {}", if n == 1 { one } else { many })
    }

    pub(crate) fn refresh(ctx: &Rc<Ctx>) {
        let d = match ctx.with_conn(|c| ReportService::new(c).dashboard()) {
            Ok(d) => d,
            Err(e) => return ctx.fail(&e),
        };
        let sym = ctx.symbol();
        let money = |c: i64| Money::format(c, &sym);
        let ui = ctx.ui();
        let s = ui.global::<DashboardState>();

        let now = Local::now();
        s.set_greeting(
            match now.hour() {
                5..=11 => "Good morning",
                12..=17 => "Good afternoon",
                _ => "Good evening",
            }
            .into(),
        );
        s.set_today(now.format("%A, %-d %B %Y").to_string().into());

        let trend = if d.sales_last_month_cents > 0 {
            let pct = (d.sales_this_month_cents - d.sales_last_month_cents) as f64 * 100.0
                / d.sales_last_month_cents as f64;
            format!(
                "{}{:.0}% vs last month",
                if pct >= 0.0 { "▲ " } else { "▼ " },
                pct.abs()
            )
        } else {
            format!(
                "{} this month",
                Self::plural(d.orders_this_month, "order", "orders")
            )
        };
        let trend_tone = if d.sales_this_month_cents >= d.sales_last_month_cents {
            "good"
        } else {
            "warn"
        };

        s.set_kpis(ViewMapper::model(vec![
            Self::kpi(
                "Sales this month",
                money(d.sales_this_month_cents),
                trend,
                trend_tone,
            ),
            Self::kpi(
                "Outstanding",
                money(d.outstanding_cents),
                format!(
                    "{} unpaid",
                    Self::plural(d.outstanding_count, "order", "orders")
                ),
                if d.outstanding_count > 0 {
                    "warn"
                } else {
                    "neutral"
                },
            ),
            Self::kpi(
                "Overdue",
                money(d.overdue_cents),
                if d.overdue_count > 0 {
                    format!(
                        "{} past due date",
                        Self::plural(d.overdue_count, "order", "orders")
                    )
                } else {
                    "Nothing overdue".into()
                },
                if d.overdue_count > 0 { "bad" } else { "good" },
            ),
            Self::kpi(
                "Collected this month",
                money(d.collected_this_month_cents),
                format!(
                    "{} total",
                    Self::plural(d.customer_count, "customer", "customers")
                ),
                "good",
            ),
        ]));

        let max = d
            .monthly_sales
            .iter()
            .map(|(_, v)| *v)
            .max()
            .unwrap_or(0)
            .max(1);
        s.set_monthly(ViewMapper::model(
            d.monthly_sales
                .iter()
                .map(|(label, v)| Bar {
                    label: label.as_str().into(),
                    value: if *v > 0 {
                        ViewMapper::compact_money(*v, "")
                    } else {
                        String::new()
                    }
                    .into(),
                    ratio: *v as f32 / max as f32,
                })
                .collect(),
        ));
        s.set_monthly_total(money(d.monthly_sales.iter().map(|(_, v)| v).sum()).into());

        let max_count = d
            .status_counts
            .iter()
            .map(|(_, n)| *n)
            .max()
            .unwrap_or(0)
            .max(1);
        s.set_statuses(ViewMapper::model(
            d.status_counts
                .iter()
                .map(|(st, n)| NameTotal {
                    name: st.label().into(),
                    detail: String::new().into(),
                    total: n.to_string().into(),
                    ratio: *n as f32 / max_count as f32,
                })
                .collect(),
        ));

        s.set_recent(ViewMapper::model(ViewMapper::order_rows(
            &d.recent_orders,
            &sym,
        )));
        let total_orders: i64 = d.status_counts.iter().map(|(_, n)| n).sum();
        s.set_empty(total_orders == 0);
    }
}
