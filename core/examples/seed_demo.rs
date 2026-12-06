//! Fills a data folder with demo data for trying the app out.
//!
//! ```text
//! cargo run -p app-core --example seed_demo -- <data-dir>
//! OpenBill_DATA_DIR=<data-dir> cargo run -p open-billing
//! ```
//! The demo PIN is 205813.

use app_core::customer_service::{self, CustomerInput};
use app_core::item_service::{self, BatchInput, ItemInput};
use app_core::order_service::{self, OrderInput, OrderItem, OrderStatus};
use app_core::{App, auth_service, invoice_service, template_service};
use chrono::{Duration, Local};

fn main() -> app_core::Result<()> {
    let dir = std::env::args()
        .nth(1)
        .expect("usage: seed_demo <data-dir>");
    let app = App::open(std::path::Path::new(&dir))?;
    let c = app.conn();
    if !auth_service::is_initialized(c)? {
        let key = auth_service::setup(c, "205813", "205813")?;
        println!("PIN 205813, recovery key {key}");
    }

    let mut t = template_service::get_default(c)?.template;
    t.business.name = "Sunrise Bakery & Cafe".into();
    t.business.address = "42 Galle Road\nColombo 03".into();
    t.business.phone = "+94 11 234 5678".into();
    t.business.email = "hello@sunrise.example".into();
    t.settings.currency_code = "LKR".into();
    t.settings.currency_symbol = "Rs".into();
    t.settings.tax_label = "VAT".into();
    t.settings.default_tax_rate = 18.0;
    template_service::update(c, template_service::default_id(c)?, &t.to_xml()?)?;

    let names = [
        ("Ocean View Hotel", "accounts@oceanview.example"),
        ("Green Leaf Cafe", "orders@greenleaf.example"),
        ("Kandy Events Co.", "hello@kandyevents.example"),
        ("Lakeside School", "office@lakeside.example"),
        ("Nimal Perera", ""),
    ];
    let ids: Vec<i64> = names
        .iter()
        .enumerate()
        .map(|(k, (n, e))| {
            customer_service::create(
                c,
                &CustomerInput {
                    name: (*n).into(),
                    email: (*e).into(),
                    phone: format!("+94 77 {}23 45{:02}", k + 1, k * 11),
                    address: "Colombo".into(),
                },
            )
        })
        .collect::<Result<_, _>>()?;

    let products = [
        ("Sourdough loaf", 65000),
        ("Butter croissants (12)", 180000),
        ("Celebration cake", 1250000),
        ("Coffee beans 1kg", 420000),
        ("Catering platter", 850000),
    ];
    let today = Local::now().date_naive();
    let day = |d: chrono::NaiveDate| d.format("%Y-%m-%d").to_string();

    // The catalogue: every product with two deliveries (stock batches).
    for (k, (name, price)) in products.iter().enumerate() {
        let item = item_service::create(
            c,
            &ItemInput {
                name: (*name).into(),
                sku: format!("SB-{:03}", k + 1),
                unit: "pcs".into(),
                price_cents: *price,
                ..Default::default()
            },
        )?;
        for (b, received_days_ago) in [(0, 20), (1, 3)] {
            let received = today - Duration::days(received_days_ago);
            item_service::add_batch(
                c,
                item,
                &BatchInput {
                    batch_no: String::new(),
                    received_date: day(received),
                    expiry_date: day(received + Duration::days(30)),
                    cost_cents: price * 6 / 10,
                    price_cents: *price,
                    quantity: (20 + 10 * b) as f64,
                },
            )?;
        }
    }

    for n in 0..36i64 {
        let date = today - Duration::days(n * 5 + (n % 3));
        let items: Vec<OrderItem> = (0..(1 + n % 3))
            .map(|k| {
                let (d, p) = products[((n + k) % 5) as usize];
                OrderItem {
                    description: d.into(),
                    quantity: (1 + (n + k) % 4) as f64,
                    unit_price_cents: p,
                    ..Default::default()
                }
            })
            .collect();
        let status = match n % 7 {
            0 => OrderStatus::Draft,
            1 | 4 => OrderStatus::Confirmed,
            6 => OrderStatus::Cancelled,
            _ => OrderStatus::Paid,
        };
        let id = order_service::create(
            c,
            &OrderInput {
                customer_id: ids[(n % 5) as usize],
                template_id: None,
                status: OrderStatus::Draft,
                order_date: date.format("%Y-%m-%d").to_string(),
                due_date: (date + Duration::days(14)).format("%Y-%m-%d").to_string(),
                notes: String::new(),
                discount_cents: if n % 4 == 0 { 50000 } else { 0 },
                tax_rate: 18.0,
                items,
            },
        )?;
        if status != OrderStatus::Draft && status != OrderStatus::Cancelled {
            invoice_service::generate(c, id, "")?;
        }
        order_service::set_status(c, id, status)?;
    }
    println!("Seeded {dir}");
    Ok(())
}
