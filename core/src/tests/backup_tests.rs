use crate::DbContext;
use crate::dto::{BatchInput, CustomerInput, ItemInput, OrderInput};
use crate::libraries::{BackupCipher, BackupRotation, LogoImage};
use crate::models::{BackupKind, BackupTarget, Frequency, OrderItem, OrderStatus, Schedule};
use crate::services::{
    AuthService, BackupKeyService, BackupScheduleService, BackupService, BatchService,
    CustomerService, InvoiceService, ItemService, OrderService, SettingService, TemplateService,
};

fn sample_png() -> Vec<u8> {
    use image::{DynamicImage, Rgba, RgbaImage};
    let mut png = Vec::new();
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(40, 20, Rgba([20, 90, 200, 255])))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png
}

fn populate(db: &DbContext) {
    let c = db.conn();
    AuthService::new(c).setup("205813", "205813").unwrap();
    let picture = LogoImage::from_file_bytes(&sample_png()).unwrap();

    let templates = TemplateService::new(c);
    let mut t = templates.get_default().unwrap().template;
    t.business.logo = picture.clone();
    let tid = templates.default_id().unwrap();
    templates.update(tid, &t.to_xml().unwrap()).unwrap();

    let cust = CustomerService::new(c)
        .create(&CustomerInput {
            name: "Keep".into(),
            ..Default::default()
        })
        .unwrap();
    let item = ItemService::new(c)
        .create(&ItemInput {
            name: "Rice".into(),
            unit: "kg".into(),
            price_cents: 250,
            image: picture,
            ..Default::default()
        })
        .unwrap();
    let batch = BatchService::new(c)
        .add(
            item,
            &BatchInput {
                received_date: "2026-03-01".into(),
                price_cents: 250,
                quantity: 100.0,
                ..Default::default()
            },
        )
        .unwrap();
    let order = OrderService::new(c)
        .create(&OrderInput {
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
        })
        .unwrap();
    InvoiceService::new(c).generate(order, "").unwrap();
}

fn table_counts(db: &DbContext) -> Vec<(String, i64)> {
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
        let n: i64 = db
            .conn()
            .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
            .unwrap();
        (t.to_string(), n)
    })
    .collect()
}

fn setting(db: &DbContext, key: &str) -> Option<String> {
    SettingService::new(db.conn()).get(key).unwrap()
}

fn set_setting(db: &DbContext, key: &str, value: &str) {
    SettingService::new(db.conn()).set(key, value).unwrap();
}

#[test]
fn backup_restores_every_table_including_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = DbContext::open(&dir.path().join("data")).unwrap();
    populate(&db);
    let before = table_counts(&db);
    let picture: String = db
        .conn()
        .query_row("SELECT image FROM items", [], |r| r.get(0))
        .unwrap();

    let file = dir.path().join("b.obbackup");
    let m = BackupService::new(db.conn()).create_backup(&file).unwrap();
    assert_eq!((m.items, m.item_batches), (1, 1));

    db.conn()
        .execute_batch(
            "DELETE FROM invoices; DELETE FROM order_items; DELETE FROM orders;
             DELETE FROM item_batches; DELETE FROM items; DELETE FROM customers;",
        )
        .unwrap();
    BackupService::restore(&mut db, &file).unwrap();

    assert_eq!(table_counts(&db), before);
    let restored: String = db
        .conn()
        .query_row("SELECT image FROM items", [], |r| r.get(0))
        .unwrap();
    assert_eq!(restored, picture);
    assert!(
        !TemplateService::new(db.conn())
            .get_default()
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
    let mut db = DbContext::open(&dir.path().join("data")).unwrap();
    set_setting(&db, "device.gdrive.refresh_token", "secret-1");
    set_setting(&db, "folder.pdf", "C:/Invoices");
    set_setting(&db, "ui.theme", "dark");

    let file = dir.path().join("b.obbackup");
    BackupService::new(db.conn()).create_backup(&file).unwrap();

    let mut other = DbContext::open(&dir.path().join("other")).unwrap();
    BackupService::restore(&mut other, &file).unwrap();
    assert_eq!(setting(&other, "ui.theme").as_deref(), Some("dark"));
    assert_eq!(setting(&other, "device.gdrive.refresh_token"), None);
    assert_eq!(setting(&other, "folder.pdf"), None);

    let raw = std::fs::read(&file).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(raw)).unwrap();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut zip.by_name(DbContext::DB_FILE).unwrap(), &mut bytes).unwrap();
    assert!(!bytes.windows(8).any(|w| w == b"secret-1"));

    set_setting(&db, "device.gdrive.refresh_token", "secret-2");
    BackupService::restore(&mut db, &file).unwrap();
    assert_eq!(
        setting(&db, "device.gdrive.refresh_token").as_deref(),
        Some("secret-2")
    );
    assert_eq!(setting(&db, "folder.pdf").as_deref(), Some("C:/Invoices"));
}

#[test]
fn old_backup_settings_become_device_settings() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    {
        let db = DbContext::open(&data).unwrap();
        set_setting(&db, "backup.last", "2026-01-01 10:00:00");
        set_setting(&db, "backup.folder", "D:/Backups");
        db.conn().execute_batch("PRAGMA user_version = 2").unwrap();
    }
    let db = DbContext::open(&data).unwrap();
    assert_eq!(setting(&db, "backup.last"), None);
    assert_eq!(
        setting(&db, "device.backup.last").as_deref(),
        Some("2026-01-01 10:00:00")
    );
    assert_eq!(
        setting(&db, "device.backup.folder").as_deref(),
        Some("D:/Backups")
    );
}

#[test]
fn backup_password_must_be_long_and_confirmed() {
    let db = DbContext::open_in_memory().unwrap();
    let keys = BackupKeyService::new(db.conn());
    assert!(keys.set_password("short", "short").is_err());
    assert!(
        keys.set_password("long enough pass", "different pass")
            .is_err()
    );
    assert!(keys.get_key().unwrap().is_none());
    let key = keys
        .set_password("long enough pass", "long enough pass")
        .unwrap();
    assert_eq!(keys.get_key().unwrap(), Some(key));
}

#[test]
fn stored_backup_key_cannot_open_backups_without_the_password() {
    let db = DbContext::open_in_memory().unwrap();
    let keys = BackupKeyService::new(db.conn());
    keys.set_password("long enough pass", "long enough pass")
        .unwrap();
    let stored = setting(&db, BackupKeyService::KEY_SETTING).unwrap();
    assert!(!stored.contains("long enough pass"));
    let key = keys.get_key().unwrap().unwrap();
    let sealed = BackupCipher::encrypt(b"hello", &key, "2026-12-07 10:00:00").unwrap();
    assert!(BackupCipher::decrypt(&sealed, "wrong password!").is_err());
    assert_eq!(
        BackupCipher::decrypt(&sealed, "long enough pass").unwrap(),
        b"hello"
    );
}

#[test]
fn encrypted_backup_restores_only_with_its_password() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = DbContext::open(&dir.path().join("data")).unwrap();
    populate(&db);
    BackupKeyService::new(db.conn())
        .set_password("correct horse", "correct horse")
        .unwrap();

    let file = dir.path().join("b.obbackup");
    BackupService::new(db.conn()).create_backup(&file).unwrap();
    let raw = std::fs::read(&file).unwrap();
    assert!(
        zip::ZipArchive::new(std::io::Cursor::new(&raw)).is_err(),
        "not a readable zip"
    );
    assert!(
        !raw.windows(4).any(|w| w == b"Keep"),
        "customer names are not readable"
    );

    match BackupService::read_kind(&file).unwrap() {
        BackupKind::Encrypted { created_at } => assert!(!created_at.is_empty()),
        other => panic!("expected an encrypted backup, got {other:?}"),
    }
    assert!(BackupService::restore(&mut db, &file).is_err());

    let plain = dir.path().join("plain.obbackup");
    let err = BackupService::decrypt_backup(&file, "wrong horse", &plain).unwrap_err();
    assert!(err.to_string().contains("password"), "{err}");
    assert!(!plain.exists());

    let m = BackupService::decrypt_backup(&file, "correct horse", &plain).unwrap();
    assert_eq!((m.customers, m.items), (1, 1));
    db.conn()
        .execute_batch(
            "DELETE FROM invoices; DELETE FROM order_items; DELETE FROM orders; DELETE FROM customers;",
        )
        .unwrap();
    BackupService::restore(&mut db, &plain).unwrap();
    assert_eq!(CustomerService::new(db.conn()).list("").unwrap().len(), 1);
    assert!(
        BackupKeyService::new(db.conn())
            .get_key()
            .unwrap()
            .is_some()
    );
}

#[test]
fn damaged_encrypted_backup_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let db = DbContext::open(&dir.path().join("data")).unwrap();
    BackupKeyService::new(db.conn())
        .set_password("correct horse", "correct horse")
        .unwrap();
    let file = dir.path().join("b.obbackup");
    BackupService::new(db.conn()).create_backup(&file).unwrap();
    let mut raw = std::fs::read(&file).unwrap();
    let last = raw.len() - 20;
    raw[last] ^= 0x55;
    std::fs::write(&file, raw).unwrap();
    let err =
        BackupService::decrypt_backup(&file, "correct horse", &dir.path().join("p")).unwrap_err();
    assert!(err.to_string().contains("damaged"), "{err}");
}

fn at(s: &str) -> chrono::NaiveDateTime {
    chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
}

#[test]
fn each_frequency_waits_its_interval() {
    let last = at("2026-03-10 09:00:00");
    for (freq, not_yet, due) in [
        (
            Frequency::Hourly,
            "2026-03-10 09:59:59",
            "2026-03-10 10:00:00",
        ),
        (
            Frequency::Every6Hours,
            "2026-03-10 14:59:00",
            "2026-03-10 15:00:00",
        ),
        (
            Frequency::Daily,
            "2026-03-11 08:59:00",
            "2026-03-11 09:00:00",
        ),
        (
            Frequency::Weekly,
            "2026-03-17 08:00:00",
            "2026-03-17 09:00:00",
        ),
        (
            Frequency::Monthly,
            "2026-04-10 08:00:00",
            "2026-04-10 09:00:00",
        ),
    ] {
        assert!(!freq.is_due(Some(last), at(not_yet)), "{freq:?} too early");
        assert!(freq.is_due(Some(last), at(due)), "{freq:?} on time");
    }
    assert!(Frequency::Daily.is_due(None, last), "never backed up");
    assert!(!Frequency::Off.is_due(None, last), "off never runs");
    assert!(Frequency::Monthly.is_due(Some(at("2026-01-31 09:00:00")), at("2026-02-28 09:00:00")));
    assert!(Frequency::Daily.is_due(Some(at("2030-01-01 00:00:00")), last));
}

#[test]
fn frequency_keys_round_trip() {
    for f in Frequency::ALL {
        assert_eq!(Frequency::from_key(f.key()), f);
    }
    assert_eq!(Frequency::from_key("nonsense"), Frequency::Off);
}

#[test]
fn schedule_is_saved_per_device() {
    let dir = tempfile::tempdir().unwrap();
    let db = DbContext::open(&dir.path().join("data")).unwrap();
    let c = db.conn();
    let schedules = BackupScheduleService::new(c);
    assert_eq!(schedules.load().unwrap(), Schedule::default());
    let s = Schedule {
        frequency: Frequency::Weekly,
        to_folder: true,
        folder: "D:/Backups".into(),
        to_drive: true,
        keep: 30,
    };
    schedules.save(&s).unwrap();
    assert_eq!(schedules.load().unwrap(), s);
    let keys: Vec<String> = c
        .prepare("SELECT key FROM settings WHERE key LIKE '%schedule%'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|k| k.unwrap())
        .collect();
    assert!(
        !keys.is_empty() && keys.iter().all(|k| SettingService::is_device_setting(k)),
        "{keys:?}"
    );
}

#[test]
fn pruning_keeps_the_newest_automatic_backups_only() {
    let names: Vec<String> = [
        "2026-03-01 10:00:00",
        "2026-03-03 10:00:00",
        "2026-03-02 10:00:00",
        "2026-03-04 10:00:00",
    ]
    .iter()
    .map(|t| BackupRotation::auto_file_name(at(t)))
    .chain([
        "OpenBill-backup-2026-01-01.obbackup".to_string(),
        "notes.txt".to_string(),
    ])
    .collect();
    let gone = BackupRotation::to_prune(&names, 2);
    assert_eq!(
        gone,
        vec![
            BackupRotation::auto_file_name(at("2026-03-02 10:00:00")),
            BackupRotation::auto_file_name(at("2026-03-01 10:00:00"))
        ]
    );

    let dir = tempfile::tempdir().unwrap();
    for n in &names {
        std::fs::write(dir.path().join(n), b"x").unwrap();
    }
    assert_eq!(BackupRotation::prune_folder(dir.path(), 2).unwrap(), 2);
    let mut left: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    left.sort();
    assert_eq!(
        left.len(),
        4,
        "manual backups and other files stay: {left:?}"
    );
}

#[test]
fn snapshot_hash_changes_only_when_data_changes() {
    let dir = tempfile::tempdir().unwrap();
    let db = DbContext::open(&dir.path().join("data")).unwrap();
    let scratch = dir.path().join("scratch");
    let backups = BackupService::new(db.conn());
    let first = backups.snapshot(&scratch).unwrap();
    set_setting(&db, "device.schedule.folder.last", "now");
    let same = backups.snapshot(&scratch).unwrap();
    assert_eq!(first.content_hash, same.content_hash);
    CustomerService::new(db.conn())
        .create(&CustomerInput {
            name: "New".into(),
            ..Default::default()
        })
        .unwrap();
    let changed = backups.snapshot(&scratch).unwrap();
    assert_ne!(first.content_hash, changed.content_hash);
    drop((first, same, changed));
    assert_eq!(
        std::fs::read_dir(&scratch).unwrap().count(),
        0,
        "copies are cleaned up"
    );
}

#[test]
fn due_targets_follow_schedule_and_history() {
    let db = DbContext::open_in_memory().unwrap();
    let schedules = BackupScheduleService::new(db.conn());
    let now = at("2026-03-10 09:00:00");
    assert!(
        schedules.due_targets(now).unwrap().is_empty(),
        "off by default"
    );
    schedules
        .save(&Schedule {
            frequency: Frequency::Daily,
            to_folder: true,
            folder: "D:/B".into(),
            to_drive: true,
            keep: 5,
        })
        .unwrap();
    assert_eq!(
        schedules.due_targets(now).unwrap(),
        vec![BackupTarget::Folder, BackupTarget::Drive]
    );
    schedules
        .record_success(BackupTarget::Folder, "2026-03-10 08:00:00", "abc")
        .unwrap();
    assert_eq!(
        schedules.due_targets(now).unwrap(),
        vec![BackupTarget::Drive]
    );
    let st = schedules.target_state(BackupTarget::Folder).unwrap();
    assert_eq!(st.last_hash.as_deref(), Some("abc"));
    schedules
        .record_failure(BackupTarget::Drive, "offline")
        .unwrap();
    assert_eq!(
        schedules
            .target_state(BackupTarget::Drive)
            .unwrap()
            .last_error
            .as_deref(),
        Some("offline")
    );
}
