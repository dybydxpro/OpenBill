use rusqlite::Connection;

use crate::libraries::Result;

pub struct Migrations;

const STEPS: &[&str] = &[
    r#"
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );

    CREATE TABLE customers (
        id         INTEGER PRIMARY KEY,
        name       TEXT NOT NULL,
        email      TEXT NOT NULL DEFAULT '',
        phone      TEXT NOT NULL DEFAULT '',
        address    TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL
    );
    CREATE INDEX idx_customers_name ON customers(name COLLATE NOCASE);

    CREATE TABLE templates (
        id         INTEGER PRIMARY KEY,
        name       TEXT NOT NULL,
        xml        TEXT NOT NULL,
        is_default INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );

    CREATE TABLE orders (
        id             INTEGER PRIMARY KEY,
        order_no       TEXT NOT NULL UNIQUE,
        customer_id    INTEGER NOT NULL REFERENCES customers(id),
        template_id    INTEGER REFERENCES templates(id) ON DELETE SET NULL,
        status         TEXT NOT NULL,
        order_date     TEXT NOT NULL,
        due_date       TEXT NOT NULL,
        notes          TEXT NOT NULL DEFAULT '',
        discount_cents INTEGER NOT NULL DEFAULT 0,
        tax_rate       REAL NOT NULL DEFAULT 0,
        subtotal_cents INTEGER NOT NULL DEFAULT 0,
        tax_cents      INTEGER NOT NULL DEFAULT 0,
        total_cents    INTEGER NOT NULL DEFAULT 0,
        created_at     TEXT NOT NULL,
        updated_at     TEXT NOT NULL
    );
    CREATE INDEX idx_orders_date ON orders(order_date);
    CREATE INDEX idx_orders_customer ON orders(customer_id);

    CREATE TABLE order_items (
        id               INTEGER PRIMARY KEY,
        order_id         INTEGER NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
        position         INTEGER NOT NULL,
        description      TEXT NOT NULL,
        quantity         REAL NOT NULL,
        unit_price_cents INTEGER NOT NULL
    );
    CREATE INDEX idx_items_order ON order_items(order_id);

    CREATE TABLE invoices (
        id         INTEGER PRIMARY KEY,
        order_id   INTEGER NOT NULL UNIQUE REFERENCES orders(id) ON DELETE CASCADE,
        invoice_no TEXT NOT NULL UNIQUE,
        created_at TEXT NOT NULL
    );

    CREATE TABLE invoice_versions (
        id            INTEGER PRIMARY KEY,
        invoice_id    INTEGER NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
        version       INTEGER NOT NULL,
        snapshot_json TEXT NOT NULL,
        total_cents   INTEGER NOT NULL,
        note          TEXT NOT NULL DEFAULT '',
        created_at    TEXT NOT NULL,
        UNIQUE (invoice_id, version)
    );
    "#,
    r#"
    CREATE TABLE items (
        id          INTEGER PRIMARY KEY,
        name        TEXT NOT NULL,
        sku         TEXT NOT NULL DEFAULT '',
        unit        TEXT NOT NULL DEFAULT '',
        price_cents INTEGER NOT NULL DEFAULT 0,
        image       TEXT NOT NULL DEFAULT '',
        notes       TEXT NOT NULL DEFAULT '',
        created_at  TEXT NOT NULL,
        updated_at  TEXT NOT NULL
    );
    CREATE INDEX idx_items_name ON items(name COLLATE NOCASE);

    CREATE TABLE item_batches (
        id            INTEGER PRIMARY KEY,
        item_id       INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
        batch_no      TEXT NOT NULL,
        received_date TEXT NOT NULL,
        expiry_date   TEXT NOT NULL DEFAULT '',
        cost_cents    INTEGER NOT NULL DEFAULT 0,
        price_cents   INTEGER NOT NULL DEFAULT 0,
        quantity      REAL NOT NULL,
        created_at    TEXT NOT NULL
    );
    CREATE INDEX idx_batches_item ON item_batches(item_id);

    ALTER TABLE order_items ADD COLUMN item_id INTEGER REFERENCES items(id);
    ALTER TABLE order_items ADD COLUMN batch_id INTEGER REFERENCES item_batches(id);
    CREATE INDEX idx_order_items_item ON order_items(item_id);
    CREATE INDEX idx_order_items_batch ON order_items(batch_id);
    "#,
    r#"
    UPDATE OR REPLACE settings SET key = 'device.' || key WHERE key IN ('backup.last', 'backup.folder');
    "#,
];

impl Migrations {
    pub const SCHEMA_VERSION: i64 = 3;

    pub fn schema_version(conn: &Connection) -> Result<i64> {
        Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    pub(crate) fn run(conn: &Connection) -> Result<()> {
        let current = Self::schema_version(conn)?;
        for (i, sql) in STEPS.iter().enumerate() {
            let version = i as i64 + 1;
            if version > current {
                let tx = conn.unchecked_transaction()?;
                tx.execute_batch(sql)?;
                tx.execute_batch(&format!("PRAGMA user_version = {version}"))?;
                tx.commit()?;
            }
        }
        Ok(())
    }
}
