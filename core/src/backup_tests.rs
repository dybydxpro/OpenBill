//! Backup, encryption and schedule tests.

use crate::customer_service::{self, CustomerInput};
use crate::db::{get_setting, set_setting};
use crate::item_service::{self, BatchInput, ItemInput};
use crate::order_service::{self, OrderInput, OrderItem, OrderStatus};
use crate::*;

fn sample_png() -> Vec<u8> {
    use image::{DynamicImage, Rgba, RgbaImage};
    let mut png = Vec::new();
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(40, 20, Rgba([20, 90, 200, 255])))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png
}

/// Fills every kind of data the app stores: customer, item with picture and
/// batch, an order using the batch, its invoice, and a template with a logo.
fn populate(app: &App) {
    let c = app.conn();
    auth_service::setup(c, "205813", "205813").unwrap();
    let picture = logo_service::from_file_bytes(&sample_png()).unwrap();

    let mut t = template_service::get_default(c).unwrap().template;
    t.business.logo = picture.clone();
    let tid = template_service::default_id(c).unwrap();
    template_service::update(c, tid, &t.to_xml().unwrap()).unwrap();

    let cust = customer_service::create(
        c,
        &CustomerInput {
            name: "Keep".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let item = item_service::create(
        c,
        &ItemInput {
            name: "Rice".into(),
            unit: "kg".into(),
            price_cents: 250,
            image: picture,
            ..Default::default()
        },
    )
    .unwrap();
    let batch = item_service::add_batch(
        c,
        item,
        &BatchInput {
            received_date: "2026-03-01".into(),
            price_cents: 250,
            quantity: 100.0,
            ..Default::default()
        },
    )
    .unwrap();
    let order = order_service::create(
        c,
        &OrderInput {
            customer_id: cust,
            template_id: None,
            status: OrderStatus::Draft,
            order_date: "2026-03-10".into(),
            due_date: "2026-03-10".into(),
            notes: String::new(),
            discount_cents: 0,
            tax_rate: 0.0,
            items: vec![OrderItem {
                description: "Rice".into(),
                quantity: 2.0,
                unit_price_cents: 250,
                item_id: Some(item),
                batch_id: Some(batch),
            }],
        },
    )
    .unwrap();
    invoice_service::generate(c, order, "").unwrap();
}

fn table_counts(app: &App) -> Vec<(String, i64)> {
    [
        "customers",
        "templates",
        "orders",
        "order_items",
        "invoices",
        "invoice_versions",
        "items",
        "item_batches",
    ]
    .iter()
    .map(|t| {
        let n: i64 = app
            .conn()
            .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
            .unwrap();
        (t.to_string(), n)
    })
    .collect()
}

#[test]
fn backup_restores_every_table_including_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(&dir.path().join("data")).unwrap();
    populate(&app);
    let before = table_counts(&app);
    let picture: String = app
        .conn()
        .query_row("SELECT image FROM items", [], |r| r.get(0))
        .unwrap();

    let file = dir.path().join("b.obbackup");
    let m = backup_service::create_backup(app.conn(), &file).unwrap();
    assert_eq!((m.items, m.item_batches), (1, 1));

    // Wipe the data the backup should bring back.
    app.conn()
        .execute_batch(
            "DELETE FROM invoices; DELETE FROM order_items; DELETE FROM orders;
             DELETE FROM item_batches; DELETE FROM items; DELETE FROM customers;",
        )
        .unwrap();
    app.restore_backup(&file).unwrap();

    assert_eq!(table_counts(&app), before);
    let restored: String = app
        .conn()
        .query_row("SELECT image FROM items", [], |r| r.get(0))
        .unwrap();
    assert_eq!(restored, picture);
    assert!(
        !template_service::get_default(app.conn())
            .unwrap()
            .template
            .business
            .logo
            .is_empty()
    );
}

#[test]
fn device_settings_stay_out_of_backups_and_survive_restore() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(&dir.path().join("data")).unwrap();
    set_setting(app.conn(), "device.gdrive.refresh_token", "secret-1").unwrap();
    set_setting(app.conn(), "folder.pdf", "C:/Invoices").unwrap();
    set_setting(app.conn(), "ui.theme", "dark").unwrap();

    let file = dir.path().join("b.obbackup");
    backup_service::create_backup(app.conn(), &file).unwrap();

    // A fresh device restoring the backup gets the shared settings only.
    let mut other = App::open(&dir.path().join("other")).unwrap();
    other.restore_backup(&file).unwrap();
    let c = other.conn();
    assert_eq!(get_setting(c, "ui.theme").unwrap().as_deref(), Some("dark"));
    assert_eq!(get_setting(c, "device.gdrive.refresh_token").unwrap(), None);
    assert_eq!(get_setting(c, "folder.pdf").unwrap(), None);

    // The secret isn't left anywhere in the file either.
    let raw = std::fs::read(&file).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(raw)).unwrap();
    let mut db = Vec::new();
    std::io::Read::read_to_end(&mut zip.by_name("OpenBill.db").unwrap(), &mut db).unwrap();
    assert!(!db.windows(8).any(|w| w == b"secret-1"));

    // Restoring on this device keeps this device's own settings.
    set_setting(app.conn(), "device.gdrive.refresh_token", "secret-2").unwrap();
    app.restore_backup(&file).unwrap();
    assert_eq!(
        get_setting(app.conn(), "device.gdrive.refresh_token")
            .unwrap()
            .as_deref(),
        Some("secret-2")
    );
    assert_eq!(
        get_setting(app.conn(), "folder.pdf").unwrap().as_deref(),
        Some("C:/Invoices")
    );
}

#[test]
fn old_backup_settings_become_device_settings() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    {
        let app = App::open(&data).unwrap();
        let c = app.conn();
        set_setting(c, "backup.last", "2026-01-01 10:00:00").unwrap();
        set_setting(c, "backup.folder", "D:/Backups").unwrap();
        c.execute_batch("PRAGMA user_version = 2").unwrap();
    }
    let app = App::open(&data).unwrap();
    let c = app.conn();
    assert_eq!(get_setting(c, "backup.last").unwrap(), None);
    assert_eq!(
        get_setting(c, "device.backup.last").unwrap().as_deref(),
        Some("2026-01-01 10:00:00")
    );
    assert_eq!(
        get_setting(c, "device.backup.folder").unwrap().as_deref(),
        Some("D:/Backups")
    );
}

#[test]
fn backup_password_must_be_long_and_confirmed() {
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    assert!(backup_crypto::set_password(c, "short", "short").is_err());
    assert!(backup_crypto::set_password(c, "long enough pass", "different pass").is_err());
    assert!(backup_crypto::get_key(c).unwrap().is_none());
    let key = backup_crypto::set_password(c, "long enough pass", "long enough pass").unwrap();
    assert_eq!(backup_crypto::get_key(c).unwrap(), Some(key));
}

#[test]
fn stored_backup_key_cannot_open_backups_without_the_password() {
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    backup_crypto::set_password(c, "long enough pass", "long enough pass").unwrap();
    // Only the public half and the salt are kept on the device.
    let stored = get_setting(c, backup_crypto::KEY_SETTING).unwrap().unwrap();
    assert!(!stored.contains("long enough pass"));
    let key = backup_crypto::get_key(c).unwrap().unwrap();
    let sealed = backup_crypto::encrypt(b"hello", &key, "2026-12-07 10:00:00").unwrap();
    assert!(backup_crypto::decrypt(&sealed, "wrong password!").is_err());
    assert_eq!(backup_crypto::decrypt(&sealed, "long enough pass").unwrap(), b"hello");
}

#[test]
fn encrypted_backup_restores_only_with_its_password() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(&dir.path().join("data")).unwrap();
    populate(&app);
    backup_crypto::set_password(app.conn(), "correct horse", "correct horse").unwrap();

    let file = dir.path().join("b.obbackup");
    backup_service::create_backup(app.conn(), &file).unwrap();
    let raw = std::fs::read(&file).unwrap();
    assert!(zip::ZipArchive::new(std::io::Cursor::new(&raw)).is_err(), "not a readable zip");
    assert!(!raw.windows(4).any(|w| w == b"Keep"), "customer names are not readable");

    match backup_service::read_kind(&file).unwrap() {
        backup_service::BackupKind::Encrypted { created_at } => assert!(!created_at.is_empty()),
        other => panic!("expected an encrypted backup, got {other:?}"),
    }
    // Restoring needs the decrypted copy.
    assert!(app.restore_backup(&file).is_err());

    let plain = dir.path().join("plain.obbackup");
    let err = backup_service::decrypt_backup(&file, "wrong horse", &plain).unwrap_err();
    assert!(err.to_string().contains("password"), "{err}");
    assert!(!plain.exists());

    let m = backup_service::decrypt_backup(&file, "correct horse", &plain).unwrap();
    assert_eq!((m.customers, m.items), (1, 1));
    app.conn().execute_batch("DELETE FROM invoices; DELETE FROM order_items; DELETE FROM orders; DELETE FROM customers;").unwrap();
    app.restore_backup(&plain).unwrap();
    assert_eq!(customer_service::list(app.conn(), "").unwrap().len(), 1);
    // The password travels with the data, so new backups keep using it.
    assert!(backup_crypto::get_key(app.conn()).unwrap().is_some());
}

#[test]
fn damaged_encrypted_backup_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(&dir.path().join("data")).unwrap();
    backup_crypto::set_password(app.conn(), "correct horse", "correct horse").unwrap();
    let file = dir.path().join("b.obbackup");
    backup_service::create_backup(app.conn(), &file).unwrap();
    let mut raw = std::fs::read(&file).unwrap();
    let last = raw.len() - 20;
    raw[last] ^= 0x55;
    std::fs::write(&file, raw).unwrap();
    let err = backup_service::decrypt_backup(&file, "correct horse", &dir.path().join("p"))
        .unwrap_err();
    assert!(err.to_string().contains("damaged"), "{err}");
}

fn at(s: &str) -> chrono::NaiveDateTime {
    chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
}

#[test]
fn each_frequency_waits_its_interval() {
    use backup_schedule::{Frequency, is_due};
    let last = at("2026-03-10 09:00:00");
    for (freq, not_yet, due) in [
        (Frequency::Hourly, "2026-03-10 09:59:59", "2026-03-10 10:00:00"),
        (Frequency::Every6Hours, "2026-03-10 14:59:00", "2026-03-10 15:00:00"),
        (Frequency::Daily, "2026-03-11 08:59:00", "2026-03-11 09:00:00"),
        (Frequency::Weekly, "2026-03-17 08:00:00", "2026-03-17 09:00:00"),
        (Frequency::Monthly, "2026-04-10 08:00:00", "2026-04-10 09:00:00"),
    ] {
        assert!(!is_due(freq, Some(last), at(not_yet)), "{freq:?} too early");
        assert!(is_due(freq, Some(last), at(due)), "{freq:?} on time");
    }
    assert!(is_due(Frequency::Daily, None, last), "never backed up");
    assert!(!is_due(Frequency::Off, None, last), "off never runs");
    // Month ends clamp instead of skipping a month.
    assert!(is_due(Frequency::Monthly, Some(at("2026-01-31 09:00:00")), at("2026-02-28 09:00:00")));
    // A clock moved back doesn't stall the schedule.
    assert!(is_due(Frequency::Daily, Some(at("2030-01-01 00:00:00")), last));
}

#[test]
fn frequency_keys_round_trip() {
    use backup_schedule::Frequency;
    for f in Frequency::ALL {
        assert_eq!(Frequency::from_key(f.key()), f);
    }
    assert_eq!(Frequency::from_key("nonsense"), Frequency::Off);
}

#[test]
fn schedule_is_saved_per_device() {
    use backup_schedule::{Frequency, Schedule};
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(&dir.path().join("data")).unwrap();
    let c = app.conn();
    assert_eq!(backup_schedule::load(c).unwrap(), Schedule::default());
    let s = Schedule {
        frequency: Frequency::Weekly,
        to_folder: true,
        folder: "D:/Backups".into(),
        to_drive: true,
        keep: 30,
    };
    backup_schedule::save(c, &s).unwrap();
    assert_eq!(backup_schedule::load(c).unwrap(), s);
    let keys: Vec<String> = c
        .prepare("SELECT key FROM settings WHERE key LIKE '%schedule%'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|k| k.unwrap())
        .collect();
    assert!(!keys.is_empty() && keys.iter().all(|k| db::is_device_setting(k)), "{keys:?}");
}

#[test]
fn pruning_keeps_the_newest_automatic_backups_only() {
    use backup_schedule::{auto_file_name, to_prune};
    let names: Vec<String> = [
        "2026-03-01 10:00:00",
        "2026-03-03 10:00:00",
        "2026-03-02 10:00:00",
        "2026-03-04 10:00:00",
    ]
    .iter()
    .map(|t| auto_file_name(at(t)))
    .chain(["OpenBill-backup-2026-01-01.obbackup".to_string(), "notes.txt".to_string()])
    .collect();
    let gone = to_prune(&names, 2);
    assert_eq!(
        gone,
        vec![auto_file_name(at("2026-03-02 10:00:00")), auto_file_name(at("2026-03-01 10:00:00"))]
    );

    let dir = tempfile::tempdir().unwrap();
    for n in &names {
        std::fs::write(dir.path().join(n), b"x").unwrap();
    }
    assert_eq!(backup_schedule::prune_folder(dir.path(), 2).unwrap(), 2);
    let mut left: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    left.sort();
    assert_eq!(left.len(), 4, "manual backups and other files stay: {left:?}");
}

#[test]
fn snapshot_hash_changes_only_when_data_changes() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(&dir.path().join("data")).unwrap();
    let scratch = dir.path().join("scratch");
    let first = backup_service::Snapshot::take(app.conn(), &scratch).unwrap();
    // Device settings (like the time of the last backup) don't count.
    set_setting(app.conn(), "device.schedule.folder.last", "now").unwrap();
    let same = backup_service::Snapshot::take(app.conn(), &scratch).unwrap();
    assert_eq!(first.content_hash, same.content_hash);
    customer_service::create(
        app.conn(),
        &CustomerInput {
            name: "New".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let changed = backup_service::Snapshot::take(app.conn(), &scratch).unwrap();
    assert_ne!(first.content_hash, changed.content_hash);
    drop((first, same, changed));
    assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0, "copies are cleaned up");
}

#[test]
fn due_targets_follow_schedule_and_history() {
    use backup_schedule::{Frequency, Schedule, Target};
    let app = App::open_in_memory().unwrap();
    let c = app.conn();
    let now = at("2026-03-10 09:00:00");
    assert!(backup_schedule::due_targets(c, now).unwrap().is_empty(), "off by default");
    backup_schedule::save(
        c,
        &Schedule {
            frequency: Frequency::Daily,
            to_folder: true,
            folder: "D:/B".into(),
            to_drive: true,
            keep: 5,
        },
    )
    .unwrap();
    assert_eq!(backup_schedule::due_targets(c, now).unwrap(), vec![Target::Folder, Target::Drive]);
    backup_schedule::record_success(c, Target::Folder, "2026-03-10 08:00:00", "abc").unwrap();
    assert_eq!(backup_schedule::due_targets(c, now).unwrap(), vec![Target::Drive]);
    let st = backup_schedule::target_state(c, Target::Folder).unwrap();
    assert_eq!(st.last_hash.as_deref(), Some("abc"));
    backup_schedule::record_failure(c, Target::Drive, "offline").unwrap();
    assert_eq!(
        backup_schedule::target_state(c, Target::Drive).unwrap().last_error.as_deref(),
        Some("offline")
    );
}
