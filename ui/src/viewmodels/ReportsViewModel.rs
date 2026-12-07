use app_core::dto::OrderFilter;
use app_core::libraries::Money;
use app_core::services::{CustomerService, ReportService};
use chrono::{Datelike, Local, NaiveDate};
use slint::{ComponentHandle, SharedString};
use std::rc::Rc;

use crate::libraries::{StatusIndex, ViewMapper};
use crate::models::Ctx;
use crate::services::FileService;
use crate::{Api, Bar, Kpi, NameTotal, ReportsState};

const MAX_ROWS: usize = 300;

pub(crate) struct ReportsViewModel;

impl ReportsViewModel {
    pub(crate) fn init(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let api = ui.global::<Api>();
        let c = ctx.clone();
        api.on_run_report(move || Self::run(&c));
        let c = ctx.clone();
        api.on_report_preset(move |key| {
            Self::apply_preset(&c, key.as_str());
            Self::run(&c);
        });
        let c = ctx.clone();
        api.on_export_report(move || Self::export(&c));
    }

    pub(crate) fn open(ctx: &Rc<Ctx>) {
        let ui_ = ctx.ui();
        let s = ui_.global::<ReportsState>();
        let list = ctx
            .with_conn(|c| CustomerService::new(c).list(""))
            .unwrap_or_default();
        let selected = s.get_customer_index();
        let selected_id = (selected > 0)
            .then(|| {
                ctx.report_customer_ids
                    .borrow()
                    .get(selected as usize - 1)
                    .copied()
            })
            .flatten();
        *ctx.report_customer_ids.borrow_mut() = list.iter().map(|c| c.id).collect();
        s.set_customers(ViewMapper::strings(
            std::iter::once("All customers".to_string()).chain(list.iter().map(|c| c.name.clone())),
        ));
        s.set_customer_index(
            selected_id
                .and_then(|id| list.iter().position(|c| c.id == id))
                .map_or(0, |i| i as i32 + 1),
        );
        if s.get_from().is_empty() && s.get_to().is_empty() {
            Self::apply_preset(ctx, "this-month");
        }
        Self::run(ctx);
    }

    fn ymd(d: NaiveDate) -> SharedString {
        d.format("%Y-%m-%d").to_string().into()
    }

    fn apply_preset(ctx: &Ctx, key: &str) {
        let ui_ = ctx.ui();
        let s = ui_.global::<ReportsState>();
        let today = Local::now().date_naive();
        let first_of_month = today.with_day(1).unwrap();
        let (from, to) = match key {
            "this-month" => (Some(first_of_month), Some(today)),
            "last-month" => {
                let last_day = first_of_month.pred_opt().unwrap();
                (Some(last_day.with_day(1).unwrap()), Some(last_day))
            }
            "this-year" => (NaiveDate::from_ymd_opt(today.year(), 1, 1), Some(today)),
            _ => (None, None),
        };
        s.set_from(from.map(Self::ymd).unwrap_or_default());
        s.set_to(to.map(Self::ymd).unwrap_or_default());
    }

    fn current_filter(ctx: &Ctx) -> OrderFilter {
        let ui_ = ctx.ui();
        let s = ui_.global::<ReportsState>();
        let status_idx = s.get_status_index();
        let cust_idx = s.get_customer_index();
        OrderFilter {
            from: Some(s.get_from().to_string()),
            to: Some(s.get_to().to_string()),
            status: (status_idx > 0).then(|| StatusIndex::status(status_idx - 1)),
            customer_id: (cust_idx > 0)
                .then(|| {
                    ctx.report_customer_ids
                        .borrow()
                        .get(cust_idx as usize - 1)
                        .copied()
                })
                .flatten(),
            ..Default::default()
        }
    }

    fn kpi(label: &str, value: String, hint: String, tone: &str) -> Kpi {
        Kpi {
            label: label.into(),
            value: value.into(),
            hint: hint.into(),
            tone: tone.into(),
        }
    }

    fn run(ctx: &Rc<Ctx>) {
        let ui_ = ctx.ui();
        let s = ui_.global::<ReportsState>();
        let filter = Self::current_filter(ctx);
        let report = match ctx.with_conn(|c| ReportService::new(c).run(&filter)) {
            Ok(r) => r,
            Err(e) => {
                s.set_error(e.to_string().into());
                return;
            }
        };
        s.set_error(SharedString::new());
        let sym = ctx.symbol();
        let money = |c: i64| Money::format(c, &sym);
        let sum = &report.summary;

        let from = filter.from.as_deref().filter(|v| !v.trim().is_empty());
        let to = filter.to.as_deref().filter(|v| !v.trim().is_empty());
        s.set_range_label(
            match (from, to) {
                (Some(f), Some(t)) => format!("{f} to {t}"),
                (Some(f), None) => format!("From {f}"),
                (None, Some(t)) => format!("Up to {t}"),
                (None, None) => "All time".into(),
            }
            .into(),
        );

        s.set_kpis(ViewMapper::model(vec![
            Self::kpi(
                "Sales",
                money(sum.sales_cents),
                "Unpaid + paid orders".into(),
                "neutral",
            ),
            Self::kpi(
                "Paid",
                money(sum.paid_cents),
                "Money received".into(),
                "good",
            ),
            Self::kpi(
                "Outstanding",
                money(sum.outstanding_cents),
                "Awaiting payment".into(),
                if sum.outstanding_cents > 0 {
                    "warn"
                } else {
                    "neutral"
                },
            ),
        ]));
        s.set_kpis_2(ViewMapper::model(vec![
            Self::kpi(
                "Orders",
                sum.order_count.to_string(),
                format!(
                    "{} draft · {} cancelled",
                    sum.draft_count, sum.cancelled_count
                ),
                "neutral",
            ),
            Self::kpi(
                "Average order",
                money(sum.average_order_cents),
                "Per unpaid or paid order".into(),
                "neutral",
            ),
            Self::kpi(
                "Tax",
                money(sum.tax_cents),
                "Included in sales".into(),
                "neutral",
            ),
        ]));

        let max = report
            .by_month
            .iter()
            .map(|(_, v)| *v)
            .max()
            .unwrap_or(0)
            .max(1);
        let months = &report.by_month[report.by_month.len().saturating_sub(12)..];
        s.set_by_month(ViewMapper::model(
            months
                .iter()
                .map(|(ym, v)| Bar {
                    label: NaiveDate::parse_from_str(&format!("{ym}-01"), "%Y-%m-%d")
                        .map(|d| d.format("%b %y").to_string())
                        .unwrap_or_else(|_| ym.clone())
                        .into(),
                    value: ViewMapper::compact_money(*v, "").into(),
                    ratio: *v as f32 / max as f32,
                })
                .collect(),
        ));

        let top = report
            .by_customer
            .first()
            .map_or(1, |c| c.sales_cents.max(1));
        s.set_by_customer(ViewMapper::model(
            report
                .by_customer
                .iter()
                .take(8)
                .map(|c| NameTotal {
                    name: c.customer_name.as_str().into(),
                    detail: format!(
                        "{} order{}",
                        c.order_count,
                        if c.order_count == 1 { "" } else { "s" }
                    )
                    .into(),
                    total: money(c.sales_cents).into(),
                    ratio: c.sales_cents as f32 / top as f32,
                })
                .collect(),
        ));

        let shown = &report.orders[..report.orders.len().min(MAX_ROWS)];
        s.set_rows(ViewMapper::model(ViewMapper::order_rows(shown, &sym)));
    }

    fn export(ctx: &Rc<Ctx>) {
        let filter = Self::current_filter(ctx);
        let report = match ctx.with_conn(|c| ReportService::new(c).run(&filter)) {
            Ok(r) => r,
            Err(e) => return ctx.fail(&e),
        };
        let name = format!("OpenBill-report-{}.csv", Local::now().format("%Y-%m-%d"));
        let csv = format!("\u{feff}{}", report.to_csv());
        FileService::save(
            ctx,
            "Export report",
            &name,
            ("CSV spreadsheet", &["csv"]),
            csv.as_bytes(),
        );
    }
}
