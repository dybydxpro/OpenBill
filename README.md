# OpenBill

Order management and invoicing for small businesses that don't have an ERP.
Built with Rust, [Slint](https://slint.dev) and SQLite. All data stays on the
device.

## Features

- **PIN sign-in with a recovery key.** On first launch you create a 6-digit
  PIN and get a recovery key (`XXXXX-XXXXX-XXXXX-XXXXX-XXXXX`) to keep
  somewhere safe. The key resets a forgotten PIN and is replaced with a new
  one each time it is used. The PIN and key are stored only as Argon2id
  hashes. Repeated wrong attempts trigger an escalating lockout.
- **Biometric unlock (Android).** After the PIN is set up, the app offers to
  unlock with fingerprint or face. The sign-in screen then opens the system
  prompt, and the PIN always works as well. It can be turned on or off in
  Settings.
- **Light, dark or system appearance.** Chosen in Settings (default: follow
  the device). All colours come from one palette file
  ([ui/ui/palette.slint](ui/ui/palette.slint)).
- **XML invoice templates.** Business details, currency, tax, invoice prefix,
  accent colour and footer text. You can edit a template in a form or as raw
  XML, export it to a `.xml` file, and import it back.
- **Orders → PDF invoices with versions.** Generating an invoice stores an
  immutable snapshot of the order, customer and template. Editing the order
  and generating again creates v2, v3 and so on. Every version can be
  re-downloaded and produces an identical PDF.
- **Items and batch stock.** A catalogue of the items you sell, each with an
  optional picture, code, unit and default price. Stock is recorded as
  batches (one per delivery: batch number, received and expiry dates, cost
  and selling price, quantity). An order line can be picked from the
  catalogue; it sells from the batch that expires first unless you choose
  another. Confirmed and paid orders use stock, and an order can't take more
  than a batch has left. Drafts and cancelled orders don't use stock, so
  cancelling an order gives its stock back.
- **Find clients by name or phone.** On the Customers page and in the order
  form. Phone numbers match however they were typed (`0771234567` finds
  `+94 77 123-4567`).
- **Dashboard, listings and reports.** Sales, outstanding and overdue totals,
  a 6-month sales chart, and searchable order, invoice and customer lists.
  Reports can be filtered by date range, status and customer, and exported
  to CSV.
- **Backup and restore.** One `.obbackup` file (a zip with a consistent
  SQLite snapshot and a manifest). Restoring replaces everything, keeps the
  previous database as `OpenBill.db.before-restore`, and locks the app.
- **Responsive UI.** A sidebar on wide windows. Below 880px wide (phones)
  there is a five-tab bottom bar (Home, Orders, Invoices, Clients, More), and
  the Android Back button navigates inside the app.

## Project layout

| Crate      | Purpose |
|------------|---------|
| `core/`    | All business logic, with no UI code: `auth`, `templates`, `customers`, `items`, `orders`, `invoices`, `pdf`, `reports`, `backup`. Front-ends hold an `app_core::App` and call these modules. |
| `ui/`      | The Slint UI (`ui/ui/`) and the Rust controllers that connect it to `core` (`ui/src/*_ui.rs`), shared by every platform. `files.rs` holds the platform differences: native dialogs on desktop, an export folder plus an in-app picker on mobile (Android uses its system picker for logos and invoice PDFs). |
| `desktop/` | Windows, macOS and Linux launcher (`cargo run -p open-billing`). |
| `mobile/`  | Android and iOS entry points and packaging. See [mobile/README.md](mobile/README.md). |

Money is stored as integer cents. Order totals are computed as follows:
subtotal − discount, then tax on the remainder.

## Running

```sh
cargo run -p open-billing            # desktop app
cargo test --workspace               # core + desktop tests
```

To try the app with sample data in a separate folder (the demo PIN is `205813`):

```sh
cargo run -p app-core --example seed_demo -- ./demo-data
OpenBill_DATA_DIR=./demo-data cargo run -p open-billing
```

`cargo run -p app-core --example sample_invoice -- out.pdf` renders a sample
invoice PDF.

For Android builds, install the Android SDK and NDK and set `ANDROID_HOME` and
`ANDROID_NDK_ROOT`; the steps are in [mobile/README.md](mobile/README.md#android).

Data location (override with `OpenBill_DATA_DIR`):

- Windows: `%APPDATA%\OpenBill\OpenBill\data`
- macOS: `~/Library/Application Support/com.OpenBill.OpenBill`
- Linux: `~/.local/share/OpenBill`

## Template XML

```xml
<invoice-template version="1">
  <name>Standard</name>
  <business>
    <name>My Business</name>
    <address>123 Main Street
Your City</address>
    <phone/><email/><website/><tax-id/>
  </business>
  <settings>
    <title>INVOICE</title>
    <currency-code>USD</currency-code>
    <currency-symbol>$</currency-symbol>
    <invoice-prefix>INV-</invoice-prefix>
    <tax-label>Tax</tax-label>
    <default-tax-rate>0</default-tax-rate>
    <payment-terms-days>14</payment-terms-days>
    <accent-color>#4F46E5</accent-color>
  </settings>
  <footer>
    <notes>Thank you for your business!</notes>
    <terms>Payment is due within 14 days.</terms>
    <payment-instructions/>
  </footer>
</invoice-template>
```

Only `<name>` and `<business><name>` are required. Missing elements use the
defaults shown above, and unknown elements are ignored.

## Platforms and known limitations

- **Windows, macOS, Linux:** supported by the desktop crate (Slint winit
  backend, native file dialogs through `rfd`). Only Windows has been run and
  checked so far.
- **Android:** built with `cargo apk` and run on the Android emulator. See
  [mobile/README.md](mobile/README.md). Files go through an OpenBill folder
  instead of a system share sheet.
- **iOS:** an XcodeGen project is included in `mobile/ios`, but it hasn't been
  built yet because that needs a Mac with Xcode.
- PDFs use the built-in PDF fonts, which cover Latin-1 only. Other scripts
  (for example Sinhala, Tamil or the ₹ sign) print as `?` until a TTF font is
  embedded.
- Backup files are not encrypted.
