use crate::dto::{BatchInput, CustomerInput, ItemInput, OrderFilter, OrderInput};
use crate::libraries::LogoImage;
use crate::models::{InvoiceTemplate, OrderItem, OrderStatus};
use crate::services::{
    AuthService, BackupService, BatchService, CustomerService, InvoiceService, ItemService,
    OrderService, ReportService, TemplateService,
};
use crate::{CoreError, DbContext, Result};

fn customer(db: &DbContext, name: &str) -> i64 {
    CustomerService::new(db.conn())
        .create(&CustomerInput {
            name: name.into(),
            email: format!("{}@example.com", name.to_lowercase()),
            ..Default::default()
        })
        .unwrap()
}

fn order_input(customer_id: i64, date: &str) -> OrderInput {
    OrderInput {
        customer_id,
        template_id: None,
        status: OrderStatus::Draft,
        order_date: date.into(),
        due_date: date.into(),
        notes: String::new(),
        discount_cents: 0,
        tax_rate: 10.0,
        items: vec![
            OrderItem {
                description: "Widget".into(),
                quantity: 2.0,
                unit_price_cents: 1500,
                ..Default::default()
            },
            OrderItem {
                description: "Setup".into(),
                quantity: 1.0,
                unit_price_cents: 2000,
                ..Default::default()
            },
        ],
    }
}

fn field_keys<T: std::fmt::Debug>(result: Result<T>) -> Vec<String> {
    match result {
        Err(CoreError::Fields(list)) => list.into_iter().map(|e| e.field).collect(),
        other => panic!("expected field errors, got {other:?}"),
    }
}

#[test]
fn pin_setup_login_and_recovery() {
    let db = DbContext::open_in_memory().unwrap();
    let auth = AuthService::new(db.conn());
    assert!(!auth.is_initialized().unwrap());
    assert!(
        auth.setup("111111", "111111").is_err(),
        "repeated digits rejected"
    );
    assert!(auth.setup("123456", "123456").is_err(), "sequence rejected");
    assert!(auth.setup("205813", "205814").is_err(), "mismatch rejected");

    let key = auth.setup("205813", "205813").unwrap();
    assert_eq!(key.len(), 29);
    assert!(auth.is_initialized().unwrap());
    auth.verify_pin("205813").unwrap();
    assert!(matches!(auth.verify_pin("000001"), Err(CoreError::Auth(_))));

    let typed = key.to_lowercase().replace('-', " ");
    let new_key = auth
        .reset_with_recovery_key(&typed, "730194", "730194")
        .unwrap();
    assert_ne!(new_key, key);
    auth.verify_pin("730194").unwrap();
    assert!(
        auth.reset_with_recovery_key(&key, "482017", "482017")
            .is_err()
    );
}

#[test]
fn lockout_after_repeated_failures() {
    let db = DbContext::open_in_memory().unwrap();
    let auth = AuthService::new(db.conn());
    auth.setup("205813", "205813").unwrap();
    for _ in 0..4 {
        assert!(matches!(auth.verify_pin("999990"), Err(CoreError::Auth(_))));
    }
    assert!(matches!(
        auth.verify_pin("999990"),
        Err(CoreError::LockedOut(_))
    ));
    assert!(matches!(
        auth.verify_pin("205813"),
        Err(CoreError::LockedOut(_))
    ));
    assert!(auth.lockout_remaining().unwrap() > 0);
}

#[test]
fn biometric_unlock_toggle() {
    let db = DbContext::open_in_memory().unwrap();
    let auth = AuthService::new(db.conn());
    assert!(auth.set_biometric_enabled(true).is_err());
    assert!(!auth.biometric_enabled().unwrap());
    auth.setup("205813", "205813").unwrap();

    assert!(auth.biometric_enabled().unwrap());
    auth.set_biometric_enabled(false).unwrap();
    assert!(!auth.biometric_enabled().unwrap());
    assert!(auth.biometric_signed_in().is_err());

    auth.set_biometric_enabled(true).unwrap();
    assert!(auth.biometric_enabled().unwrap());

    for _ in 0..5 {
        let _ = auth.verify_pin("999990");
    }
    assert!(auth.lockout_remaining().unwrap() > 0);
    auth.biometric_signed_in().unwrap();
    assert_eq!(auth.lockout_remaining().unwrap(), 0);
    auth.verify_pin("205813").unwrap();

    auth.set_biometric_enabled(false).unwrap();
    assert!(!auth.biometric_enabled().unwrap());
}

#[test]
fn template_crud_and_default() {
    let db = DbContext::open_in_memory().unwrap();
    let templates = TemplateService::new(db.conn());
    let list = templates.list().unwrap();
    assert_eq!(list.len(), 1, "starter template is created");
    let first = list[0].id;

    let mut t = InvoiceTemplate {
        name: "Retail".into(),
        ..Default::default()
    };
    t.settings.invoice_prefix = "RT-".into();
    let id = templates.create(&t.to_xml().unwrap()).unwrap();
    templates.set_default(id).unwrap();
    assert_eq!(templates.default_id().unwrap(), id);
    assert!(
        templates
            .update(id, "<invoice-template><name/></invoice-template>")
            .is_err()
    );

    templates.delete(id).unwrap();
    assert_eq!(templates.default_id().unwrap(), first, "default falls back");
    assert!(templates.delete(first).is_err(), "last template is kept");
}

#[test]
fn order_invoice_versions_and_pdf() {
    let db = DbContext::open_in_memory().unwrap();
    let orders = OrderService::new(db.conn());
    let invoices = InvoiceService::new(db.conn());
    let cust = customer(&db, "Acme");
    let id = orders.create(&order_input(cust, "2026-03-10")).unwrap();
    let order = orders.get(id).unwrap();
    assert_eq!(order.order_no, "ORD-0001");
    assert_eq!(order.totals.total_cents, 5500);

    let g1 = invoices.generate(id, "").unwrap();
    assert_eq!(g1.snapshot.invoice_no, "INV-0001");
    assert_eq!(g1.snapshot.version, 1);
    assert_eq!(
        orders.get(id).unwrap().status,
        OrderStatus::Confirmed,
        "draft gets confirmed"
    );

    assert!(
        invoices.generate(id, "").is_err(),
        "no-op regeneration refused"
    );

    let mut input = orders.get(id).unwrap().to_input();
    input.items[0].quantity = 3.0;
    orders.update(id, &input).unwrap();
    let g2 = invoices.generate(id, "Added a widget").unwrap();
    assert_eq!(g2.snapshot.version, 2);
    assert_eq!(
        g2.snapshot.invoice_no, "INV-0001",
        "number is stable across versions"
    );

    let versions = invoices.versions(g1.invoice_id).unwrap();
    assert_eq!(versions.len(), 2);
    let v1 = invoices.load_version(versions[1].id).unwrap();
    assert_eq!(v1.totals.total_cents, 5500, "old version is frozen");

    let pdf = InvoiceService::render_pdf(&g2.snapshot).unwrap();
    assert!(pdf.starts_with(b"%PDF"));

    assert!(
        orders.delete(id).is_err(),
        "invoiced orders can't be deleted"
    );
    assert!(
        CustomerService::new(db.conn()).delete(cust).is_err(),
        "customers with orders can't be deleted"
    );
}

#[test]
fn many_items_paginate() {
    let db = DbContext::open_in_memory().unwrap();
    let cust = customer(&db, "Bulk");
    let mut input = order_input(cust, "2026-03-10");
    input.items = (0..80)
        .map(|i| OrderItem {
            description: format!(
                "Item number {i} with a fairly long description that needs wrapping onto a second line"
            ),
            quantity: 1.0,
            unit_price_cents: 100,
            ..Default::default()
        })
        .collect();
    let id = OrderService::new(db.conn()).create(&input).unwrap();
    let g = InvoiceService::new(db.conn()).generate(id, "").unwrap();
    let pdf = InvoiceService::render_pdf(&g.snapshot).unwrap();
    assert!(pdf.len() > 4000);
}

#[test]
fn reports_and_dashboard() {
    let db = DbContext::open_in_memory().unwrap();
    let orders = OrderService::new(db.conn());
    let reports = ReportService::new(db.conn());
    let a = customer(&db, "Alpha");
    let b = customer(&db, "Beta");
    let o1 = orders.create(&order_input(a, "2026-02-01")).unwrap();
    let o2 = orders.create(&order_input(b, "2026-03-05")).unwrap();
    let _draft = orders.create(&order_input(b, "2026-03-06")).unwrap();
    orders.set_status(o1, OrderStatus::Paid).unwrap();
    orders.set_status(o2, OrderStatus::Confirmed).unwrap();

    let all = reports.run(&OrderFilter::default()).unwrap();
    assert_eq!(all.summary.order_count, 3);
    assert_eq!(all.summary.sales_cents, 11000);
    assert_eq!(all.summary.paid_cents, 5500);
    assert_eq!(all.summary.outstanding_cents, 5500);
    assert_eq!(all.summary.draft_count, 1);
    assert_eq!(all.by_month.len(), 2);

    let march = reports
        .run(&OrderFilter {
            from: Some("2026-03-01".into()),
            to: Some("2026-03-31".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(march.summary.order_count, 2);
    assert_eq!(march.to_csv().lines().count(), 3);

    let today = chrono::NaiveDate::from_ymd_opt(2026, 3, 20).unwrap();
    let d = reports.dashboard_at(today).unwrap();
    assert_eq!(d.sales_this_month_cents, 5500);
    assert_eq!(d.sales_last_month_cents, 5500);
    assert_eq!(d.overdue_count, 1);
    assert_eq!(d.monthly_sales.len(), 6);
}

#[test]
fn backup_and_restore_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = DbContext::open(&dir.path().join("data")).unwrap();
    AuthService::new(db.conn())
        .setup("205813", "205813")
        .unwrap();
    let cust = customer(&db, "Keep");
    OrderService::new(db.conn())
        .create(&order_input(cust, "2026-03-10"))
        .unwrap();

    let file = dir.path().join("b.obbackup");
    let manifest = BackupService::new(db.conn()).create_backup(&file).unwrap();
    assert_eq!(manifest.orders, 1);
    assert_eq!(BackupService::inspect_backup(&file).unwrap().customers, 1);

    customer(&db, "Later");
    AuthService::new(db.conn())
        .change_pin("205813", "730194", "730194")
        .unwrap();
    BackupService::restore(&mut db, &file).unwrap();

    assert_eq!(CustomerService::new(db.conn()).list("").unwrap().len(), 1);
    AuthService::new(db.conn()).verify_pin("205813").unwrap();

    let junk = dir.path().join("junk.obbackup");
    std::fs::write(&junk, b"nope").unwrap();
    assert!(BackupService::restore(&mut db, &junk).is_err());
    assert_eq!(CustomerService::new(db.conn()).list("").unwrap().len(), 1);
}

#[test]
fn logo_is_embedded_in_pdf_and_snapshot() {
    use image::{DynamicImage, Rgba, RgbaImage};
    let db = DbContext::open_in_memory().unwrap();
    let templates = TemplateService::new(db.conn());
    let mut png = Vec::new();
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(300, 120, Rgba([20, 90, 200, 255])))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();

    let mut t = templates.get_default().unwrap().template;
    t.business.logo = LogoImage::from_file_bytes(&png).unwrap();
    let id = templates.default_id().unwrap();
    templates.update(id, &t.to_xml().unwrap()).unwrap();

    let cust = customer(&db, "Logo");
    let oid = OrderService::new(db.conn())
        .create(&order_input(cust, "2026-03-10"))
        .unwrap();
    let g = InvoiceService::new(db.conn()).generate(oid, "").unwrap();
    assert!(!g.snapshot.template.business.logo.is_empty());

    let with_logo = InvoiceService::render_pdf(&g.snapshot).unwrap();
    let mut plain = g.snapshot.clone();
    plain.template.business.logo.clear();
    let without = InvoiceService::render_pdf(&plain).unwrap();
    assert!(with_logo.len() > without.len() + 10_000);
}

#[test]
fn customer_form_reports_every_field() {
    let db = DbContext::open_in_memory().unwrap();
    let bad = CustomerInput {
        name: " ".into(),
        email: "not an email".into(),
        ..Default::default()
    };
    assert_eq!(
        field_keys(CustomerService::new(db.conn()).create(&bad)),
        ["name", "email"]
    );
}

#[test]
fn order_form_reports_every_field() {
    let db = DbContext::open_in_memory().unwrap();
    let orders = OrderService::new(db.conn());
    let c = customer(&db, "Asha");
    let mut input = order_input(c, "2026-03-10");
    input.due_date = "2026-03-01".into();
    input.items[1].description = " ".into();
    input.items[1].quantity = 0.0;
    input.tax_rate = 120.0;
    input.discount_cents = 1_000_000;
    assert_eq!(
        field_keys(orders.create(&input)),
        [
            "due-date",
            "item-1-description",
            "item-1-quantity",
            "tax-rate",
            "discount"
        ]
    );

    let mut input = order_input(c, "2026-03-10");
    input.order_date = "10/03/2026".into();
    assert_eq!(field_keys(orders.create(&input)), ["order-date"]);
}

#[test]
fn template_form_reports_every_field() {
    let mut t = InvoiceTemplate::default();
    t.validate().unwrap();
    t.name = String::new();
    t.business.name = String::new();
    t.settings.invoice_prefix = "INV #".into();
    t.settings.accent_color = "blue".into();
    assert_eq!(
        field_keys(t.validate()),
        ["name", "business-name", "prefix", "accent"]
    );
}

#[test]
fn customers_are_found_by_phone_however_it_was_written() {
    let db = DbContext::open_in_memory().unwrap();
    let customers = CustomerService::new(db.conn());
    customers
        .create(&CustomerInput {
            name: "Nimal Perera".into(),
            phone: "+94 77 123-4567".into(),
            ..Default::default()
        })
        .unwrap();
    customer(&db, "Zara");
    for search in ["nimal", "0771234567", "77 1234", "+94771234567", "123-4567"] {
        let found = customers.list(search).unwrap();
        assert_eq!(found.len(), 1, "search {search:?}");
        assert_eq!(found[0].name, "Nimal Perera");
    }
    assert_eq!(customers.list("999").unwrap().len(), 0);
}

mod items {
    use super::*;

    fn item(db: &DbContext, name: &str) -> i64 {
        ItemService::new(db.conn())
            .create(&ItemInput {
                name: name.into(),
                price_cents: 500,
                ..Default::default()
            })
            .unwrap()
    }

    fn batch(
        db: &DbContext,
        item_id: i64,
        no: &str,
        received: &str,
        expiry: &str,
        qty: f64,
    ) -> i64 {
        BatchService::new(db.conn())
            .add(
                item_id,
                &BatchInput {
                    batch_no: no.into(),
                    received_date: received.into(),
                    expiry_date: expiry.into(),
                    cost_cents: 300,
                    price_cents: 550,
                    quantity: qty,
                },
            )
            .unwrap()
    }

    fn order_with(
        db: &DbContext,
        item_id: i64,
        batch_id: i64,
        qty: f64,
        status: OrderStatus,
    ) -> Result<i64> {
        let cust = customer(db, "Asha");
        let mut input = order_input(cust, "2026-03-10");
        input.status = status;
        input.items = vec![OrderItem {
            description: "Flour".into(),
            quantity: qty,
            unit_price_cents: 550,
            item_id: Some(item_id),
            batch_id: Some(batch_id),
        }];
        OrderService::new(db.conn()).create(&input)
    }

    #[test]
    fn item_crud_with_optional_picture_and_unique_code() {
        let db = DbContext::open_in_memory().unwrap();
        let items = ItemService::new(db.conn());
        assert_eq!(field_keys(items.create(&ItemInput::default())), ["name"]);
        let png = {
            let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]));
            let mut out = Vec::new();
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
                .unwrap();
            out
        };
        let picture = LogoImage::from_file_bytes(&png).unwrap();
        let with = items
            .create(&ItemInput {
                name: "Flour".into(),
                sku: "FL-1".into(),
                image: picture.clone(),
                ..Default::default()
            })
            .unwrap();
        let without = item(&db, "Sugar");
        assert_eq!(items.get(with).unwrap().image, picture);
        assert!(items.get(without).unwrap().image.is_empty());

        let dup = ItemInput {
            name: "Other".into(),
            sku: "fl-1".into(),
            ..Default::default()
        };
        assert_eq!(field_keys(items.create(&dup)), ["sku"]);
        assert_eq!(items.list("fl-").unwrap().len(), 1);
        assert_eq!(items.list("").unwrap().len(), 2);
        items.delete(without).unwrap();
        assert_eq!(items.list("").unwrap().len(), 1);
    }

    #[test]
    fn batches_sell_earliest_expiry_first() {
        let db = DbContext::open_in_memory().unwrap();
        let id = item(&db, "Flour");
        let none = batch(&db, id, "", "2026-01-01", "", 5.0);
        let late = batch(&db, id, "L", "2026-01-01", "2026-09-01", 5.0);
        let early = batch(&db, id, "E", "2026-02-01", "2026-06-01", 5.0);
        let list = BatchService::new(db.conn()).batches(id, None).unwrap();
        assert_eq!(
            list.iter().map(|b| b.id).collect::<Vec<_>>(),
            [early, late, none]
        );
        assert_eq!(list[2].batch_no, "B-0001", "blank numbers are assigned");
        assert_eq!(
            BatchService::default_batch(&list, "2026-03-01").unwrap().id,
            early
        );
        assert_eq!(
            BatchService::default_batch(&list, "2026-07-01").unwrap().id,
            late
        );
        assert_eq!(ItemService::new(db.conn()).get(id).unwrap().stock, 15.0);
    }

    #[test]
    fn confirmed_orders_take_stock_and_give_it_back() {
        let db = DbContext::open_in_memory().unwrap();
        let items = ItemService::new(db.conn());
        let batches = BatchService::new(db.conn());
        let orders = OrderService::new(db.conn());
        let id = item(&db, "Flour");
        let b = batch(&db, id, "A", "2026-01-01", "", 10.0);

        let draft = order_with(&db, id, b, 50.0, OrderStatus::Draft).unwrap();
        assert_eq!(items.get(id).unwrap().stock, 10.0);
        let err = orders
            .set_status(draft, OrderStatus::Confirmed)
            .unwrap_err();
        assert!(err.to_string().contains("Only 10 left in batch A"), "{err}");

        let sold = order_with(&db, id, b, 4.0, OrderStatus::Confirmed).unwrap();
        assert_eq!(items.get(id).unwrap().stock, 6.0);
        assert_eq!(
            field_keys(order_with(&db, id, b, 7.0, OrderStatus::Paid)),
            ["item-0-quantity"]
        );

        let mut input = orders.get(sold).unwrap().to_input();
        input.items[0].quantity = 10.0;
        orders.update(sold, &input).unwrap();
        assert_eq!(items.get(id).unwrap().stock, 0.0);

        let mut shrink = BatchInput {
            received_date: "2026-01-01".into(),
            quantity: 9.0,
            ..Default::default()
        };
        assert_eq!(field_keys(batches.update(b, &shrink)), ["quantity"]);
        shrink.quantity = 12.0;
        batches.update(b, &shrink).unwrap();
        assert!(batches.delete(b).is_err());
        assert!(items.delete(id).is_err());

        orders.set_status(sold, OrderStatus::Cancelled).unwrap();
        assert_eq!(items.get(id).unwrap().stock, 12.0);
    }

    #[test]
    fn confirmed_lines_of_batched_items_need_a_batch() {
        let db = DbContext::open_in_memory().unwrap();
        let id = item(&db, "Flour");
        let other = item(&db, "Sugar");
        let b = batch(&db, id, "A", "2026-01-01", "", 10.0);
        let cust = customer(&db, "Asha");
        let mut input = order_input(cust, "2026-03-10");
        input.status = OrderStatus::Confirmed;
        input.items = vec![
            OrderItem {
                description: "Flour".into(),
                quantity: 1.0,
                item_id: Some(id),
                ..Default::default()
            },
            OrderItem {
                description: "Sugar".into(),
                quantity: 1.0,
                item_id: Some(other),
                batch_id: Some(b),
                ..Default::default()
            },
        ];
        assert_eq!(
            field_keys(OrderService::new(db.conn()).create(&input)),
            ["item-0-batch", "item-1-batch"]
        );
    }

    #[test]
    fn old_invoice_snapshots_still_load() {
        let item: OrderItem =
            serde_json::from_str(r#"{"description":"A","quantity":1.0,"unit_price_cents":5}"#)
                .unwrap();
        assert_eq!(item.item_id, None);
        let json = serde_json::to_string(&item).unwrap();
        assert!(
            !json.contains("item_id"),
            "unlinked lines serialise as before"
        );
    }
}
