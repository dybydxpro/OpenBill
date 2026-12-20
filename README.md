# OpenBill

Order management and invoicing for small businesses that don't have an ERP.
Built with Rust, [Dioxus](https://dioxuslabs.com) and SQLite. All data stays on the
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
  the device). All colours come from one set of theme variables
  ([ui/tailwind.css](ui/tailwind.css)).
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
- **Backup and restore.** One `.obbackup` file holds everything: a
  consistent SQLite snapshot (customers, items and batches with their
  pictures, templates, orders, every invoice version, settings) and a
  manifest with counts. Settings that belong to one device (backup folder,
  schedule, Google Drive connection) are left out of backups and kept on
  restore. Restoring replaces all data, keeps the previous database as
  `OpenBill.db.before-restore`, and locks the app.
- **Encrypted backups.** With a backup password set, every backup is
  encrypted (X25519 + XChaCha20-Poly1305; the key comes from the password
  through Argon2id). The app keeps only the public half of the key, so it can
  make backups unattended, but opening one needs the password. Nobody,
  including the project, can recover a lost backup password.
- **Automatic backups.** Hourly, every 6 hours, daily, weekly or monthly, to a
  folder, to Google Drive, or both. They run while the app is open (checked
  every minute), skip a run when nothing changed, retry after a failure, and
  keep the newest 5, 10, 30 or 90 automatic backups. Backups saved by hand are
  never deleted.
- **Google Drive.** Backups can be uploaded to and restored from a folder
  named "OpenBill Backups" in the user's own Drive. The app asks only for
  access to files it created itself (`drive.file`), so it can't see anything
  else in the Drive, and it uploads only encrypted backups. Desktop signs in
  through the browser; Android uses the system's Google account (Google Play
  services). See [Google Drive setup](#google-drive-setup).
- **Responsive UI.** A sidebar on wide windows. Below 880px wide (phones)
  there is a five-tab bottom bar (Home, Orders, Invoices, Clients, More), and
  the Android Back button navigates inside the app.

## Project layout

| Crate      | Purpose |
|------------|---------|
| `core/`    | All business logic, with no UI code, in layers under `core/src/`: `data/` (`DbContext`, migrations, seeding), `models/` (stored entities such as `Customer`, `Order`, `InvoiceTemplate`), `dto/` (form inputs, filters, summaries and reports), `repositories/` (all SQL, crate-private), `middlewares/` (PIN guard and lockout, crate-private), `services/` (`CustomerService`, `OrderService`, `BackupService`, … — the public API) and `libraries/` (money, dates, PDF rendering, backup encryption, Google Drive). Front-ends open a `DbContext` and call the services. |
| `ui/`      | The Dioxus UI, shared by every platform. It renders in the system WebView (WebView2, Android System WebView, WKWebView) and is laid out as MVVM under `ui/src/`: `views/` (the Dioxus components: shell, widgets, icons and one file per screen in `screens/`), `viewmodels/` (one per screen; they call only `core` services), `bridge/` (shared state, row types and background-task plumbing between views and view-models), `services/` (navigation, files, Google Drive, backup jobs), `middlewares/` (Back-key handling, session checks), `libraries/` (mapping core data to view rows, background work) and `models/` (shared state and the `Platform` description). `services/FileService.rs` holds the platform differences: native dialogs on desktop, an export folder plus an in-app picker on mobile (Android uses its system picker for logos and invoice PDFs). |
| `desktop/` | Windows, macOS and Linux launcher (`cargo run -p open-billing`). |
| `mobile/`  | Android and iOS entry points and packaging (built with the Dioxus CLI, `dx`). See [mobile/README.md](mobile/README.md). |

Money is stored as integer cents. Order totals are computed as follows:
subtotal − discount, then tax on the remainder.

## Running

```sh
cargo run -p open-billing            # desktop app
cargo test --workspace               # core + desktop tests
```

The UI's styles are written in Tailwind (`ui/tailwind.css`) and compiled into
`ui/assets/tailwind.out.css`, which is committed and embedded into the app at
build time. After changing classes in `ui/src` or editing `ui/tailwind.css`,
rebuild it (needs Node.js):

```sh
cd ui && npm install && npm run css   # or `npm run css:watch` while working
```

To try the app with sample data in a separate folder (the demo PIN is `205813`):

```sh
cargo run -p app-core --example seed_demo -- ./demo-data
OpenBill_DATA_DIR=./demo-data cargo run -p open-billing
```

`cargo run -p app-core --example sample_invoice -- out.pdf` renders a sample
invoice PDF.

Android builds use the Dioxus CLI (`dx`) and need the Android SDK, NDK and a
JDK; the steps are in [mobile/README.md](mobile/README.md#android).

Data location (override with `OpenBill_DATA_DIR`):

- Windows: `%APPDATA%\OpenBill\OpenBill\data`
- macOS: `~/Library/Application Support/com.OpenBill.OpenBill`
- Linux: `~/.local/share/OpenBill`

## Google Drive setup

Google only lets registered apps use Drive, and an open-source project can't
ship one shared client secret. So whoever builds OpenBill registers it once in
their own Google Cloud project. Without this, the app works as before and the
Google Drive card says Drive isn't set up.

1. In the [Google Cloud console](https://console.cloud.google.com/), create a
   project and enable the **Google Drive API** (APIs & Services > Library).
2. Configure the **OAuth consent screen** (Google Auth Platform > Branding and
   Audience): app name, support email, and the scope
   `https://www.googleapis.com/auth/drive.file`. `drive.file` is a
   non-sensitive scope, so publishing the app to production needs no Google
   verification. While the app is in "Testing", only the test users you add
   can sign in, and their access expires after 7 days.
3. For Windows, macOS and Linux, create a client of type **Desktop app**
   (Google Auth Platform > Clients > Create client). Pass its client ID and
   secret at build time or at run time:

   ```sh
   OPENBILL_GOOGLE_CLIENT_ID=1234-abc.apps.googleusercontent.com \
   OPENBILL_GOOGLE_CLIENT_SECRET=GOCSPX-... \
   cargo build --release -p open-billing
   ```

   Google treats a desktop client's secret as not secret (anyone can extract
   it from the program); the sign-in is protected by PKCE and a loopback
   redirect on `127.0.0.1` instead. Keep it out of git anyway. The refresh
   token is stored in the local database only and is never put in backups.

4. For Android, create a client of type **Android** with package name
   `com.OpenBill.app` and the SHA-1 fingerprint of the key that signs the
   APK: one client for the debug key and one for your release key.

   ```sh
   keytool -list -v -keystore ~/.android/debug.keystore -alias androiddebugkey -storepass android
   keytool -list -v -keystore ~/.android/OpenBill-release.keystore -alias OpenBill
   ```

   Nothing goes into the app: the phone's Google account service recognises
   the app by its package name and signature. A build signed with a key that
   has no client gets "This build of OpenBill isn't registered with Google for
   Drive access". The phone needs Google Play services and a Google account.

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

- **Windows, macOS, Linux:** supported by the desktop crate (Dioxus
  desktop in the system WebView, native file dialogs through `rfd`). Only Windows has been run and
  checked so far.
- **Android:** built with the Dioxus CLI and run on the Android emulator. See
  [mobile/README.md](mobile/README.md). Files go through an OpenBill folder
  instead of a system share sheet.
- **iOS:** an XcodeGen project is included in `mobile/ios`, but it hasn't been
  built yet because that needs a Mac with Xcode.
- PDFs use the built-in PDF fonts, which cover Latin-1 only. Other scripts
  (for example Sinhala, Tamil or the ₹ sign) print as `?` until a TTF font is
  embedded.
- Automatic backups run only while the app is open. There is no background
  service, so a phone that keeps the app closed makes no automatic backups;
  the next one runs soon after the app is opened again.
- Backups made without a backup password are not encrypted. They stay on this
  device or in the folder you chose; they are never uploaded to Google Drive.
