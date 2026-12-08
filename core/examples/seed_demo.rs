use app_core::DbContext;
use app_core::dto::{BatchInput, CustomerInput, ItemInput, OrderInput};
use app_core::models::{OrderItem, OrderStatus};
use app_core::services::{
    AuthService, BatchService, CustomerService, InvoiceService, ItemService, OrderService,
    TemplateService,
};
use chrono::{Duration, Local};

fn main() -> app_core::Result<()> {
    let dir = std::env::args()
        .nth(1)
        .expect("usage: seed_demo <data-dir>");
    let db = DbContext::open(std::path::Path::new(&dir))?;
    let c = db.conn();
    let auth = AuthService::new(c);
    if !auth.is_initialized()? {
        let key = auth.setup("205813", "205813")?;
        println!("PIN 205813, recovery key {key}");
    }

    let templates = TemplateService::new(c);
    let mut t = templates.get_default()?.template;
    t.business.name = "Sunrise Bakery & Cafe".into();
    t.business.address = "42 Galle Road\nColombo 03".into();
    t.business.phone = "+94 11 234 5678".into();
    t.business.email = "hello@sunrise.example".into();
    t.settings.currency_code = "LKR".into();
    t.settings.currency_symbol = "Rs".into();
    t.settings.tax_label = "VAT".into();
    t.settings.default_tax_rate = 18.0;
    templates.update(templates.default_id()?, &t.to_xml()?)?;

    let customers = CustomerService::new(c);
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
            customers.create(&CustomerInput {
                name: (*n).into(),
                email: (*e).into(),
                phone: format!("+94 77 {}23 45{:02}", k + 1, k * 11),
                address: "Colombo".into(),
            })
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

    let items = ItemService::new(c);
    let batches = BatchService::new(c);
    for (k, (name, price)) in products.iter().enumerate() {
        let item = items.create(&ItemInput {
            name: (*name).into(),
            sku: format!("SB-{:03}", k + 1),
            unit: "pcs".into(),
            price_cents: *price,
            ..Default::default()
        })?;
        for (b, received_days_ago) in [(0, 20), (1, 3)] {
            let received = today - Duration::days(received_days_ago);
            batches.add(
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

    let orders = OrderService::new(c);
    let invoices = InvoiceService::new(c);
    for n in 0..36i64 {
        let date = today - Duration::days(n * 5 + (n % 3));
        let lines: Vec<OrderItem> = (0..(1 + n % 3))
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
        let id = orders.create(&OrderInput {
            customer_id: ids[(n % 5) as usize],
            template_id: None,
            status: OrderStatus::Draft,
            order_date: date.format("%Y-%m-%d").to_string(),
            due_date: (date + Duration::days(14)).format("%Y-%m-%d").to_string(),
            notes: String::new(),
            discount_cents: if n % 4 == 0 { 50000 } else { 0 },
            tax_rate: 18.0,
            items: lines,
        })?;
        if status != OrderStatus::Draft && status != OrderStatus::Cancelled {
            invoices.generate(id, "")?;
        }
        orders.set_status(id, status)?;
    }
    println!("Seeded {dir}");
    Ok(())
}
