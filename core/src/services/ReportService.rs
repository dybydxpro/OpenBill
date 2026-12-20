use chrono::{Datelike, Local, NaiveDate};
use rusqlite::Connection;
use std::collections::BTreeMap;

use crate::dto::{CustomerTotal, Dashboard, OrderFilter, Report, ReportSummary};
use crate::libraries::Result;
use crate::models::OrderStatus;
use crate::repositories::{CustomerRepository, ReportRepository};
use crate::services::OrderService;

pub struct ReportService<'a> {
    conn: &'a Connection,
}

impl<'a> ReportService<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn dashboard(&self) -> Result<Dashboard> {
        self.dashboard_at(Local::now().date_naive())
    }

    pub fn dashboard_at(&self, today: NaiveDate) -> Result<Dashboard> {
        let reports = ReportRepository::new(self.conn);
        let this_month = Self::month_start(today);
        let next_month = Self::add_months(this_month, 1);
        let last_month = Self::add_months(this_month, -1);
        let fmt = |d: NaiveDate| d.format("%Y-%m-%d").to_string();

        let sales_between = |from: NaiveDate, to: NaiveDate, statuses: &str| {
            reports.totals_between(&fmt(from), &fmt(to), statuses)
        };

        let mut d = Dashboard {
            sales_this_month_cents: sales_between(this_month, next_month, "'confirmed','paid'")?.0,
            sales_last_month_cents: sales_between(last_month, this_month, "'confirmed','paid'")?.0,
            collected_this_month_cents: sales_between(this_month, next_month, "'paid'")?.0,
            orders_this_month: sales_between(this_month, next_month, "'draft','confirmed','paid'")?
                .1,
            ..Default::default()
        };

        (d.outstanding_cents, d.outstanding_count) = reports.outstanding()?;
        (d.overdue_cents, d.overdue_count) = reports.overdue(&fmt(today))?;
        d.customer_count = CustomerRepository::new(self.conn).count()?;

        for i in (0..6).rev() {
            let start = Self::add_months(this_month, -i);
            let (sum, _) = sales_between(start, Self::add_months(start, 1), "'confirmed','paid'")?;
            d.monthly_sales.push((start.format("%b").to_string(), sum));
        }

        for status in OrderStatus::ALL {
            d.status_counts
                .push((status, reports.status_count(status)?));
        }

        d.recent_orders = OrderService::new(self.conn).list(&OrderFilter {
            limit: Some(6),
            ..Default::default()
        })?;
        Ok(d)
    }

    pub fn run(&self, filter: &OrderFilter) -> Result<Report> {
        let orders = OrderService::new(self.conn).list(&OrderFilter {
            limit: None,
            ..filter.clone()
        })?;
        let mut s = ReportSummary {
            order_count: orders.len() as i64,
            ..Default::default()
        };
        let mut customers: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        let mut months: BTreeMap<String, i64> = BTreeMap::new();

        for o in &orders {
            match o.status {
                OrderStatus::Draft => s.draft_count += 1,
                OrderStatus::Cancelled => s.cancelled_count += 1,
                OrderStatus::Paid => s.paid_cents += o.total_cents,
                OrderStatus::Confirmed => s.outstanding_cents += o.total_cents,
            }
            if o.status.counts_as_sale() {
                s.sales_cents += o.total_cents;
                s.tax_cents += o.tax_cents;
                let c = customers.entry(o.customer_name.clone()).or_default();
                c.0 += 1;
                c.1 += o.total_cents;
                *months
                    .entry(o.order_date.get(..7).unwrap_or("").to_string())
                    .or_default() += o.total_cents;
            }
        }
        let sale_count = orders.iter().filter(|o| o.status.counts_as_sale()).count() as i64;
        if sale_count > 0 {
            s.average_order_cents = s.sales_cents / sale_count;
        }

        let mut by_customer: Vec<CustomerTotal> = customers
            .into_iter()
            .map(
                |(customer_name, (order_count, sales_cents))| CustomerTotal {
                    customer_name,
                    order_count,
                    sales_cents,
                },
            )
            .collect();
        by_customer.sort_by_key(|c| std::cmp::Reverse(c.sales_cents));

        Ok(Report {
            summary: s,
            by_customer,
            by_month: months.into_iter().collect(),
            orders,
        })
    }

    pub(crate) fn month_start(d: NaiveDate) -> NaiveDate {
        d.with_day(1).expect("day 1 exists")
    }

    pub(crate) fn add_months(d: NaiveDate, months: i32) -> NaiveDate {
        let total = d.year() * 12 + d.month0() as i32 + months;
        NaiveDate::from_ymd_opt(total.div_euclid(12), total.rem_euclid(12) as u32 + 1, 1)
            .expect("valid month")
    }
}
