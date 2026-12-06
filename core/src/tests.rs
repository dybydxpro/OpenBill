//! End-to-end tests of the core workflows.

use crate::customer_service::{self, CustomerInput};
use crate::order_service::{self, OrderFilter, OrderInput, OrderItem, OrderStatus};
use crate::template_service::{self, InvoiceTemplate};
use crate::*;

fn customer(app: &App, name: &str) -> i64 {
    customer_service::create(
        app.conn(),
        &CustomerInput {
            name: name.into(),
            email: format!("{}@example.com", name.to_lowercase()),
            ..Default::default()
        },
    )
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

#[test]
fn pin_setup_login_and_recovery() {
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    assert!(!auth_service::is_initialized(c).unwrap());
    assert!(
        auth_service::setup(c, "111111", "111111").is_err(),
        "repeated digits rejected"
    );
    assert!(
        auth_service::setup(c, "123456", "123456").is_err(),
        "sequence rejected"
    );
    assert!(
        auth_service::setup(c, "205813", "205814").is_err(),
        "mismatch rejected"
    );

    let key = auth_service::setup(c, "205813", "205813").unwrap();
    assert_eq!(key.len(), 29);
    assert!(auth_service::is_initialized(c).unwrap());
    auth_service::verify_pin(c, "205813").unwrap();
    assert!(matches!(
        auth_service::verify_pin(c, "000001"),
        Err(CoreError::Auth(_))
    ));

    // Lowercase, missing dashes and look-alike letters are all accepted.
    let typed = key.to_lowercase().replace('-', " ");
    let new_key = auth_service::reset_with_recovery_key(c, &typed, "730194", "730194").unwrap();
    assert_ne!(new_key, key);
    auth_service::verify_pin(c, "730194").unwrap();
    // The used key is now dead.
    assert!(auth_service::reset_with_recovery_key(c, &key, "482017", "482017").is_err());
}

#[test]
fn lockout_after_repeated_failures() {
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    auth_service::setup(c, "205813", "205813").unwrap();
    for _ in 0..4 {
        assert!(matches!(
            auth_service::verify_pin(c, "999990"),
            Err(CoreError::Auth(_))
        ));
    }
    assert!(matches!(
        auth_service::verify_pin(c, "999990"),
        Err(CoreError::LockedOut(_))
    ));
    // Even the right PIN is refused while locked.
    assert!(matches!(
        auth_service::verify_pin(c, "205813"),
        Err(CoreError::LockedOut(_))
    ));
    assert!(auth_service::lockout_remaining(c).unwrap() > 0);
}

#[test]
fn biometric_unlock_toggle() {
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    // Needs a PIN first: the PIN is always the fallback.
    assert!(auth_service::set_biometric_enabled(c, true).is_err());
    assert!(!auth_service::biometric_enabled(c).unwrap());
    auth_service::setup(c, "205813", "205813").unwrap();

    // On by default once a PIN exists (used when the device has biometrics)...
    assert!(auth_service::biometric_enabled(c).unwrap());
    // ...until the user turns it off.
    auth_service::set_biometric_enabled(c, false).unwrap();
    assert!(!auth_service::biometric_enabled(c).unwrap());
    assert!(auth_service::biometric_signed_in(c).is_err());

    auth_service::set_biometric_enabled(c, true).unwrap();
    assert!(auth_service::biometric_enabled(c).unwrap());

    // A biometric sign-in clears a PIN lockout.
    for _ in 0..5 {
        let _ = auth_service::verify_pin(c, "999990");
    }
    assert!(auth_service::lockout_remaining(c).unwrap() > 0);
    auth_service::biometric_signed_in(c).unwrap();
    assert_eq!(auth_service::lockout_remaining(c).unwrap(), 0);
    auth_service::verify_pin(c, "205813").unwrap();

    auth_service::set_biometric_enabled(c, false).unwrap();
    assert!(!auth_service::biometric_enabled(c).unwrap());
}

#[test]
fn template_crud_and_default() {
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    let list = template_service::list(c).unwrap();
    assert_eq!(list.len(), 1, "starter template is created");
    let first = list[0].id;

    let mut t = InvoiceTemplate {
        name: "Retail".into(),
        ..Default::default()
    };
    t.settings.invoice_prefix = "RT-".into();
    let id = template_service::create(c, &t.to_xml().unwrap()).unwrap();
    template_service::set_default(c, id).unwrap();
    assert_eq!(template_service::default_id(c).unwrap(), id);
    assert!(template_service::update(c, id, "<invoice-template><name/></invoice-template>").is_err());

    template_service::delete(c, id).unwrap();
    assert_eq!(
        template_service::default_id(c).unwrap(),
        first,
        "default falls back"
    );
    assert!(
        template_service::delete(c, first).is_err(),
        "last template is kept"
    );
}

#[test]
fn order_invoice_versions_and_pdf() {
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    let cust = customer(&app, "Acme");
    let id = order_service::create(c, &order_input(cust, "2026-03-10")).unwrap();
    let order = order_service::get(c, id).unwrap();
    assert_eq!(order.order_no, "ORD-0001");
    assert_eq!(order.totals.total_cents, 5500);

    let g1 = invoice_service::generate(c, id, "").unwrap();
    assert_eq!(g1.snapshot.invoice_no, "INV-0001");
    assert_eq!(g1.snapshot.version, 1);
    assert_eq!(
        order_service::get(c, id).unwrap().status,
        OrderStatus::Confirmed,
        "draft gets confirmed"
    );

    assert!(
        invoice_service::generate(c, id, "").is_err(),
        "no-op regeneration refused"
    );

    let mut input = order_service::get(c, id).unwrap().to_input();
    input.items[0].quantity = 3.0;
    order_service::update(c, id, &input).unwrap();
    let g2 = invoice_service::generate(c, id, "Added a widget").unwrap();
    assert_eq!(g2.snapshot.version, 2);
    assert_eq!(
        g2.snapshot.invoice_no, "INV-0001",
        "number is stable across versions"
    );

    let versions = invoice_service::versions(c, g1.invoice_id).unwrap();
    assert_eq!(versions.len(), 2);
    let v1 = invoice_service::load_version(c, versions[1].id).unwrap();
    assert_eq!(v1.totals.total_cents, 5500, "old version is frozen");

    let pdf = pdf_service::render_invoice(&g2.snapshot).unwrap();
    assert!(pdf.starts_with(b"%PDF"));

    assert!(
        order_service::delete(c, id).is_err(),
        "invoiced orders can't be deleted"
    );
    assert!(
        customer_service::delete(c, cust).is_err(),
        "customers with orders can't be deleted"
    );
}

#[test]
fn many_items_paginate() {
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    let cust = customer(&app, "Bulk");
    let mut input = order_input(cust, "2026-03-10");
    input.items = (0..80)
        .map(|i| OrderItem {
            description: format!("Item number {i} with a fairly long description that needs wrapping onto a second line"),
            quantity: 1.0,
            unit_price_cents: 100,
            ..Default::default()
        })
        .collect();
    let id = order_service::create(c, &input).unwrap();
    let g = invoice_service::generate(c, id, "").unwrap();
    let pdf = pdf_service::render_invoice(&g.snapshot).unwrap();
    assert!(pdf.len() > 4000);
}

#[test]
fn reports_and_dashboard() {
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    let a = customer(&app, "Alpha");
    let b = customer(&app, "Beta");
    let o1 = order_service::create(c, &order_input(a, "2026-02-01")).unwrap();
    let o2 = order_service::create(c, &order_input(b, "2026-03-05")).unwrap();
    let _draft = order_service::create(c, &order_input(b, "2026-03-06")).unwrap();
    order_service::set_status(c, o1, OrderStatus::Paid).unwrap();
    order_service::set_status(c, o2, OrderStatus::Confirmed).unwrap();

    let all = report_service::run(c, &OrderFilter::default()).unwrap();
    assert_eq!(all.summary.order_count, 3);
    assert_eq!(all.summary.sales_cents, 11000);
    assert_eq!(all.summary.paid_cents, 5500);
    assert_eq!(all.summary.outstanding_cents, 5500);
    assert_eq!(all.summary.draft_count, 1);
    assert_eq!(all.by_month.len(), 2);

    let march = report_service::run(
        c,
        &OrderFilter {
            from: Some("2026-03-01".into()),
            to: Some("2026-03-31".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(march.summary.order_count, 2);
    let csv = report_service::to_csv(&march);
    assert_eq!(csv.lines().count(), 3);

    let today = chrono::NaiveDate::from_ymd_opt(2026, 3, 20).unwrap();
    let d = report_service::dashboard_at(c, today).unwrap();
    assert_eq!(d.sales_this_month_cents, 5500);
    assert_eq!(d.sales_last_month_cents, 5500);
    assert_eq!(d.overdue_count, 1);
    assert_eq!(d.monthly_sales.len(), 6);
}

#[test]
fn backup_and_restore_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(&dir.path().join("data")).unwrap();
    auth_service::setup(app.conn(), "205813", "205813").unwrap();
    let cust = customer(&app, "Keep");
    order_service::create(app.conn(), &order_input(cust, "2026-03-10")).unwrap();

    let file = dir.path().join("b.obbackup");
    let manifest = backup_service::create_backup(app.conn(), &file).unwrap();
    assert_eq!(manifest.orders, 1);
    assert_eq!(backup_service::inspect_backup(&file).unwrap().customers, 1);

    // Diverge after the backup, then restore.
    customer(&app, "Later");
    auth_service::change_pin(app.conn(), "205813", "730194", "730194").unwrap();
    app.restore_backup(&file).unwrap();

    assert_eq!(customer_service::list(app.conn(), "").unwrap().len(), 1);
    auth_service::verify_pin(app.conn(), "205813").unwrap();

    // Garbage files are rejected without touching data.
    let junk = dir.path().join("junk.obbackup");
    std::fs::write(&junk, b"nope").unwrap();
    assert!(app.restore_backup(&junk).is_err());
    assert_eq!(customer_service::list(app.conn(), "").unwrap().len(), 1);
}

#[test]
fn logo_is_embedded_in_pdf_and_snapshot() {
    use image::{DynamicImage, Rgba, RgbaImage};
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    let mut png = Vec::new();
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(300, 120, Rgba([20, 90, 200, 255])))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();

    let mut t = template_service::get_default(c).unwrap().template;
    t.business.logo = crate::logo_service::from_file_bytes(&png).unwrap();
    let id = template_service::default_id(c).unwrap();
    template_service::update(c, id, &t.to_xml().unwrap()).unwrap();

    let cust = customer(&app, "Logo");
    let oid = order_service::create(c, &order_input(cust, "2026-03-10")).unwrap();
    let g = invoice_service::generate(c, oid, "").unwrap();
    assert!(!g.snapshot.template.business.logo.is_empty());

    let with_logo = pdf_service::render_invoice(&g.snapshot).unwrap();
    let mut plain = g.snapshot.clone();
    plain.template.business.logo.clear();
    let without = pdf_service::render_invoice(&plain).unwrap();
    assert!(with_logo.len() > without.len() + 10_000);
}


/// The field keys of a failed form check, in order.
fn field_keys<T: std::fmt::Debug>(result: Result<T>) -> Vec<String> {
    match result {
        Err(CoreError::Fields(list)) => list.into_iter().map(|e| e.field).collect(),
        other => panic!("expected field errors, got {other:?}"),
    }
}

#[test]
fn customer_form_reports_every_field() {
    let app = App::open_in_memory().unwrap();
    let bad = CustomerInput {
        name: " ".into(),
        email: "not an email".into(),
        ..Default::default()
    };
    assert_eq!(
        field_keys(customer_service::create(app.conn(), &bad)),
        ["name", "email"]
    );
}

#[test]
fn order_form_reports_every_field() {
    let app = App::open_in_memory().unwrap();
    let c = customer(&app, "Asha");
    let mut input = order_input(c, "2026-03-10");
    input.due_date = "2026-03-01".into();
    input.items[1].description = " ".into();
    input.items[1].quantity = 0.0;
    input.tax_rate = 120.0;
    input.discount_cents = 1_000_000;
    assert_eq!(
        field_keys(order_service::create(app.conn(), &input)),
        [
            "due-date",
            "item-1-description",
            "item-1-quantity",
            "tax-rate",
            "discount"
        ]
    );

    // A date that isn't a date is reported on its own field.
    let mut input = order_input(c, "2026-03-10");
    input.order_date = "10/03/2026".into();
    assert_eq!(
        field_keys(order_service::create(app.conn(), &input)),
        ["order-date"]
    );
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
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    customer_service::create(
        c,
        &CustomerInput {
            name: "Nimal Perera".into(),
            phone: "+94 77 123-4567".into(),
            ..Default::default()
        },
    )
    .unwrap();
    customer(&app, "Zara");
    for search in ["nimal", "0771234567", "77 1234", "+94771234567", "123-4567"] {
        let found = customer_service::list(c, search).unwrap();
        assert_eq!(found.len(), 1, "search {search:?}");
        assert_eq!(found[0].name, "Nimal Perera");
    }
    assert_eq!(customer_service::list(c, "999").unwrap().len(), 0);
}

mod items {
    use super::*;
    use crate::item_service::{self, BatchInput, ItemInput};

    fn item(app: &App, name: &str) -> i64 {
        item_service::create(
            app.conn(),
            &ItemInput {
                name: name.into(),
                price_cents: 500,
                ..Default::default()
            },
        )
        .unwrap()
    }

    fn batch(app: &App, item_id: i64, no: &str, received: &str, expiry: &str, qty: f64) -> i64 {
        item_service::add_batch(
            app.conn(),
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

    fn order_with(app: &App, item_id: i64, batch_id: i64, qty: f64, status: OrderStatus) -> Result<i64> {
        let cust = customer(app, "Asha");
        let mut input = order_input(cust, "2026-03-10");
        input.status = status;
        input.items = vec![OrderItem {
            description: "Flour".into(),
            quantity: qty,
            unit_price_cents: 550,
            item_id: Some(item_id),
            batch_id: Some(batch_id),
        }];
        order_service::create(app.conn(), &input)
    }

    #[test]
    fn item_crud_with_optional_picture_and_unique_code() {
        let app = App::open_in_memory().unwrap();
        let c = app.conn();
        assert_eq!(
            field_keys(item_service::create(c, &ItemInput::default())),
            ["name"]
        );
        let png = {
            let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]));
            let mut out = Vec::new();
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
                .unwrap();
            out
        };
        let picture = logo_service::from_file_bytes(&png).unwrap();
        let with = item_service::create(
            c,
            &ItemInput {
                name: "Flour".into(),
                sku: "FL-1".into(),
                image: picture.clone(),
                ..Default::default()
            },
        )
        .unwrap();
        let without = item(&app, "Sugar");
        assert_eq!(item_service::get(c, with).unwrap().image, picture);
        assert!(item_service::get(c, without).unwrap().image.is_empty());

        let dup = ItemInput {
            name: "Other".into(),
            sku: "fl-1".into(),
            ..Default::default()
        };
        assert_eq!(field_keys(item_service::create(c, &dup)), ["sku"]);
        assert_eq!(item_service::list(c, "fl-").unwrap().len(), 1);
        assert_eq!(item_service::list(c, "").unwrap().len(), 2);
        item_service::delete(c, without).unwrap();
        assert_eq!(item_service::list(c, "").unwrap().len(), 1);
    }

    #[test]
    fn batches_sell_earliest_expiry_first() {
        let app = App::open_in_memory().unwrap();
        let c = app.conn();
        let id = item(&app, "Flour");
        let none = batch(&app, id, "", "2026-01-01", "", 5.0);
        let late = batch(&app, id, "L", "2026-01-01", "2026-09-01", 5.0);
        let early = batch(&app, id, "E", "2026-02-01", "2026-06-01", 5.0);
        let list = item_service::batches(c, id, None).unwrap();
        assert_eq!(
            list.iter().map(|b| b.id).collect::<Vec<_>>(),
            [early, late, none]
        );
        assert_eq!(list[2].batch_no, "B-0001", "blank numbers are assigned");
        assert_eq!(
            item_service::default_batch(&list, "2026-03-01").unwrap().id,
            early
        );
        // Once the early batch has expired, the next one is offered.
        assert_eq!(
            item_service::default_batch(&list, "2026-07-01").unwrap().id,
            late
        );
        assert_eq!(item_service::get(c, id).unwrap().stock, 15.0);
    }

    #[test]
    fn confirmed_orders_take_stock_and_give_it_back() {
        let app = App::open_in_memory().unwrap();
        let c = app.conn();
        let id = item(&app, "Flour");
        let b = batch(&app, id, "A", "2026-01-01", "", 10.0);

        // Drafts don't use stock, even beyond what's there.
        let draft = order_with(&app, id, b, 50.0, OrderStatus::Draft).unwrap();
        assert_eq!(item_service::get(c, id).unwrap().stock, 10.0);
        let err = order_service::set_status(c, draft, OrderStatus::Confirmed).unwrap_err();
        assert!(err.to_string().contains("Only 10 left in batch A"), "{err}");

        let sold = order_with(&app, id, b, 4.0, OrderStatus::Confirmed).unwrap();
        assert_eq!(item_service::get(c, id).unwrap().stock, 6.0);
        assert_eq!(
            field_keys(order_with(&app, id, b, 7.0, OrderStatus::Paid)),
            ["item-0-quantity"]
        );

        // Editing the order doesn't count its own lines twice.
        let mut input = order_service::get(c, sold).unwrap().to_input();
        input.items[0].quantity = 10.0;
        order_service::update(c, sold, &input).unwrap();
        assert_eq!(item_service::get(c, id).unwrap().stock, 0.0);

        // The batch can't shrink below what orders use, nor be deleted.
        let mut shrink = BatchInput {
            received_date: "2026-01-01".into(),
            quantity: 9.0,
            ..Default::default()
        };
        assert_eq!(
            field_keys(item_service::update_batch(c, b, &shrink)),
            ["quantity"]
        );
        shrink.quantity = 12.0;
        item_service::update_batch(c, b, &shrink).unwrap();
        assert!(item_service::delete_batch(c, b).is_err());
        assert!(item_service::delete(c, id).is_err());

        // Cancelling gives the stock back.
        order_service::set_status(c, sold, OrderStatus::Cancelled).unwrap();
        assert_eq!(item_service::get(c, id).unwrap().stock, 12.0);
    }

    #[test]
    fn confirmed_lines_of_batched_items_need_a_batch() {
        let app = App::open_in_memory().unwrap();
        let id = item(&app, "Flour");
        let other = item(&app, "Sugar");
        let b = batch(&app, id, "A", "2026-01-01", "", 10.0);
        let cust = customer(&app, "Asha");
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
            field_keys(order_service::create(app.conn(), &input)),
            ["item-0-batch", "item-1-batch"]
        );
    }

    #[test]
    fn old_invoice_snapshots_still_load() {
        let item: OrderItem = serde_json::from_str(
            r#"{"description":"A","quantity":1.0,"unit_price_cents":5}"#,
        )
        .unwrap();
        assert_eq!(item.item_id, None);
        let json = serde_json::to_string(&item).unwrap();
        assert!(!json.contains("item_id"), "unlinked lines serialise as before");
    }
}
