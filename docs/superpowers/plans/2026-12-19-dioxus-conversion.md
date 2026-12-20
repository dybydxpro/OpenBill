# Slint to Dioxus Conversion Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the Slint UI with Dioxus so OpenBill runs on Windows, Android and iOS from one component set, with the smallest possible release size.

**Architecture:** Build the new UI in a new crate `dxui` (package `app-dxui`) beside the Slint `ui` crate, so the workspace keeps building until parity. Each screen splits into (a) a pure, unit-tested *model* layer (the reusable `ViewMapper` logic and the view-model actions, working on plain Rust structs and `app_core` services, no UI types) and (b) a thin Dioxus component that binds signals to it. `desktop` switches to `dxui` once Windows is at parity, then mobile; finally `ui` is deleted and `dxui` renamed to `ui`. `core` is never modified.

**Tech Stack:** Rust 2024, Dioxus 0.7.x (WebView renderer: WebView2, Android System WebView, WKWebView), `dx` CLI for Android/iOS packaging, plain CSS, inline Lucide SVGs, `futures-channel` for background work, `rfd` on desktop.

**Spec:** `docs/superpowers/specs/2026-12-19-dioxus-conversion-design.md`

## Global Constraints

- Dioxus 0.7.x stable only (0.8 is alpha). Renderer is the WebView one; no Dioxus Native/Blitz, no fullstack/web target.
- `dioxus` with `default-features = false`; enable only `desktop` (Windows) / `mobile` (Android, iOS), plus `macro`, `hooks`, `signals` as needed. No `dioxus-router` (page is an enum signal).
- No font files and no raster assets in the UI: system fonts only, one CSS file embedded with `include_str!`, icons are the existing Lucide SVGs embedded inline.
- `core` is unchanged (no edits under `core/`).
- Release profile stays as in the workspace `Cargo.toml` (`opt-level="z"`, `lto`, `codegen-units=1`, `strip`, `panic="abort"`). Android is `aarch64-linux-android` only. No UPX.
- Size is a goal: record release size at baseline and after Tasks 1, 11, 12 in `docs/size-log.md`; if any task grows the release artifact by more than 10% over the previous entry, stop and ask the user before continuing.
- Full parity: every screen and flow in `ui/ui/screens/*.slint` and `ui/ui/windows/MainWindow.slint` (auth, dashboard, orders + editor, invoices, invoice preview, customers, items + batches, templates, reports, settings/backup, toast, confirm dialog, in-app file picker, mobile bottom tabs + More sheet).
- Mobile layout (bottom tab bar: Home, Orders, Invoices, Clients, More) applies when `Platform.mobile` is true; UI keeps clear of safe-area insets and shrinks when the on-screen keyboard is open.
- iOS cannot be built here: its configuration is written and reported as untested.
- Commit after each task. Commit messages end with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.

## Review Focus

- Wrong PIN repeated until lockout, then correct PIN during lockout: stays locked with the countdown (existing `LockoutGuard` behaviour), never crashes.
- Money, quantity and date fields given empty, non-numeric, negative or very long input: show the field error from `FieldErrors`, never panic or save garbage.
- Backup/restore started and the app locked or backgrounded mid-run: result toast still appears once; no double run.
- Database held across async work: no `RefCell` double-borrow panic when a background task finishes while a dialog is open.
- Window resized across the mobile/desktop breakpoint, and Android Back pressed with a modal open: modal closes first, then page back, only Home/login exits.

---

### Task 0: Baseline size of the Slint app

**Files:**
- Create: `docs/size-log.md`

**Interfaces:**
- Produces: a table `| stage | windows exe bytes | android apk bytes |` that later tasks append to.

- [ ] **Step 1:** Run `cargo build --release -p open-billing` and record the size of `target/release/open-billing.exe` in `docs/size-log.md` as stage `slint-baseline`.
- [ ] **Step 2:** If the Android toolchain works (`cargo apk build --release -p app-mobile`), record the APK size; otherwise write `n/a (not built)` and note why.
- [ ] **Step 3:** Commit `docs/size-log.md`.

### Task 1: Scaffold `dxui` and a Dioxus desktop window

**Files:**
- Create: `dxui/Cargo.toml`, `dxui/src/lib.rs`, `dxui/assets/app.css`
- Modify: `Cargo.toml` (add `"dxui"` to workspace members), `desktop/Cargo.toml`, `desktop/src/main.rs`

**Interfaces:**
- Produces: `pub fn app_dxui::run(platform: Platform, db: DbContext)` (same shape as `app_ui::run`, but returns `()`; errors are shown in a dialog by the caller), `#[component] fn App() -> Element`.

- [ ] **Step 1:** Install the CLI: `cargo install dioxus-cli --version ^0.7` (Task fails if it can't; report to user). Confirm with `dx --version`.
- [ ] **Step 2:** Create `dxui` (`app-dxui`, deps: `app-core`, `dioxus` 0.7 `default-features=false, features=["desktop","macro","hooks","signals"]` on non-mobile targets, `futures-channel`, `chrono`). Copy `Platform`, `FileAccess`, `Biometrics`, `SystemFiles`, `GoogleAccess`, `PublicDownloads` and their result types verbatim from `ui/src/models` (same public names).
- [ ] **Step 3:** `run` launches the desktop WebView with `Config::new().with_data_directory(<platform.data_dir>/webview)` (keeps WebView2 profile out of the exe folder), `with_custom_head` containing a `<style>` of `app.css` via `include_str!`, window title "OpenBill", icon from `desktop/assets/app.ico`. `App` renders text "OpenBill".
- [ ] **Step 4:** Point `desktop/Cargo.toml` at `app-dxui` (feature `desktop` stays for `rfd/open/directories`) and keep the DB-open error dialog in `desktop/src/main.rs`.
- [ ] **Step 5:** Run `cargo run -p open-billing`; Expected: a window titled OpenBill showing the text. Record release size as stage `dioxus-scaffold` in `docs/size-log.md`; compare to baseline.
- [ ] **Step 6:** Commit.

### Task 2: App context, background work, toast and confirm (tested model layer)

**Files:**
- Create: `dxui/src/context.rs`, `dxui/src/background.rs`, `dxui/src/models/` (order draft, item draft, pending pick: ported from `ui/src/models`), `dxui/src/mapper/` (ported `ViewMapper`)
- Test: `dxui/src/tests/mapper_tests.rs`

**Interfaces:**
- Produces:
  - `pub struct AppCtx { pub db: Rc<RefCell<DbContext>>, pub platform: Rc<Platform>, pub page: Signal<Page>, pub screen: Signal<Screen>, pub toast: Signal<Option<Toast>>, pub confirm: Signal<Option<Confirm>> }`, provided with `use_context_provider`, read with `use_context::<AppCtx>()`.
  - `enum Page { Dashboard, Orders, OrderEditor, Invoices, InvoicePreview, Customers, Items, Templates, Reports, Settings }`, `enum Screen { Auth, Main }`.
  - `impl AppCtx { fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> T) -> T; fn symbol(&self) -> String; fn success(&self, text: impl Into<String>); fn fail(&self, e: &CoreError); fn confirm(&self, title, message, action_label, danger: bool, action: impl FnOnce(&AppCtx) + 'static) }`. Toast auto-dismisses after 4 s (7 s for errors).
  - `pub async fn background::run<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T` (std thread + `futures_channel::oneshot`).
  - Row structs mirroring `ui/ui/globals.slint` (`OrderRow`, `CustomerRow`, `TemplateRow`, `InvoiceRow`, `VersionRow`, `ItemRow`, `CatalogRow`, `BatchRow`, `Kpi`, `Bar`, …) as plain `#[derive(Clone, PartialEq)]` Rust structs, and the `ViewMapper` functions producing them from `app_core` models.

- [ ] **Step 1:** Write failing tests in `mapper_tests.rs` porting the cases implied by `ViewMapper`: `customer_row` initials and billed formatting (`"$1,234.50"` style via `Money`), `order_row` status label and `overdue` flag, and `status_pill` mapping for draft/confirmed/paid/cancelled.
- [ ] **Step 2:** Run `cargo test -p app-dxui mapper`; Expected: FAIL (not defined).
- [ ] **Step 3:** Port `ViewMapper` to return the plain row structs (colours and images become CSS class names / data URIs, not Slint types).
- [ ] **Step 4:** Run the tests; Expected: PASS.
- [ ] **Step 5:** Implement `AppCtx`, `background::run`, toast and confirm; confirm action is stored in a `RefCell<Option<Box<dyn FnOnce>>>` on `AppCtx`.
- [ ] **Step 6:** Commit.

### Task 3: Design system (CSS + components)

**Files:**
- Create: `dxui/assets/app.css` (replaces stub), `dxui/src/components/` one file per component group, `dxui/assets/icons/*.svg` (copied from `ui/assets/icons`)

**Interfaces:**
- Produces components (props in parentheses): `Icon(name: &'static str, size: u32)`, `Btn(kind: BtnKind, onclick, disabled: bool, children)`, `Card`, `SectionTitle`, `Field(label, value: Signal<String>, error: Option<String>, note: Option<String>, input_type)`, `AreaField`, `SelectField(options: Vec<String>, selected: Signal<usize>)`, `FormRow`, `StatusPill(tone, text)`, `Avatar(initials)`, `KpiCard(Kpi)`, `PageHeader(title, children)`, `EmptyState`, `SearchBox(value, oninput)`, `Chip`, `Toggle(checked, onchange)`, `Modal(open, onclose, children)`, `ErrorBanner`, `InfoBanner`, `RatioBar`, `Divider`, `Toast`, `ConfirmDialog`.
- Consumes: `Kpi`, tone enums from Task 2.

- [ ] **Step 1:** Port `ui/ui/palette.slint` and `ui/ui/theme.slint` to CSS custom properties on `:root`, with a `.mobile` root class mapping to the Slint mobile metrics; port the glass/backdrop look from `widgets.slint` (`Backdrop`, `GlassPanel`, `Orb`).
- [ ] **Step 2:** Implement the components above; icons embedded with `include_str!` and rendered inline (no `<img>` requests).
- [ ] **Step 3:** Add a temporary `Gallery` page (behind `OPENBILL_GALLERY=1`) rendering every component in each state; run `cargo run -p open-billing` and compare against the Slint app side by side for spacing, colours and focus/error states.
- [ ] **Step 4:** Commit.

### Task 4: Shell, navigation and Back handling

**Files:**
- Create: `dxui/src/shell/` (sidebar, top bar, bottom tabs, More sheet), `dxui/src/nav.rs`
- Test: `dxui/src/tests/nav_tests.rs`

**Interfaces:**
- Produces: `fn nav::back(page: Page, modal_open: bool, locked_on_login: bool) -> BackAction` with `enum BackAction { CloseModal, GoTo(Page), Exit, Ignore }`; `AppCtx::navigate(&self, page: Page)` refreshing that page's data before switching (port of `NavigationService::navigate`).
- Consumes: `Page`, `AppCtx` (Task 2).

- [ ] **Step 1:** Write failing tests for `nav::back`: modal open returns `CloseModal`; `OrderEditor` returns `GoTo(Orders)`; other pages return `GoTo(Dashboard)`; `Dashboard` and login screen return `Exit`.
- [ ] **Step 2:** Run `cargo test -p app-dxui nav`; Expected: FAIL. Implement; Expected: PASS.
- [ ] **Step 3:** Build the shell: sidebar + top bar on desktop, bottom tab bar + More sheet (Templates, Reports, Backup & settings, Lock) when `platform.mobile`; render Toast and ConfirmDialog at the root; business name shown from the default template.
- [ ] **Step 4:** Run the app and check both layouts (resize the window below the mobile breakpoint for a preview). Commit.

### Task 5: Auth (PIN setup, login, reset key, lockout, biometrics)

**Files:**
- Create: `dxui/src/auth/` (model + screen + keypad component)
- Test: `dxui/src/tests/auth_tests.rs`

**Interfaces:**
- Produces: `AuthModel` (pure) with `enter_digit`, `backspace`, `submit(&Connection) -> AuthOutcome` where `enum AuthOutcome { NeedMore, Mismatch, SetupDone{reset_key: String}, LoggedIn, Wrong{attempts_left: u32}, LockedOut{seconds: u64} }`, ported from `AuthViewModel`.
- Consumes: `app_core::services::AuthService`, `LockoutGuard`, `Biometrics` from `Platform`.

- [ ] **Step 1:** Write failing tests against a temp DB: setup with matching PINs yields `SetupDone` with a reset key; mismatched confirmation yields `Mismatch`; wrong PIN decrements attempts; repeated wrong PINs yield `LockedOut` and a correct PIN during lockout stays `LockedOut`.
- [ ] **Step 2:** Run `cargo test -p app-dxui auth`; Expected: FAIL. Implement `AuthModel`; Expected: PASS.
- [ ] **Step 3:** Build the screens (setup, confirm, reset-key display with copy, login, forgot-PIN reset, keypad, PIN dots) and port `BiometricViewModel` (auto prompt at start and after lock, retry up to 3 times, "Skip" during setup, biometric success clears lockout).
- [ ] **Step 4:** Run the app with an empty data dir: complete setup, lock, log in, trigger a lockout. Commit.

### Task 6: Dashboard and Reports

**Files:**
- Create: `dxui/src/dashboard/`, `dxui/src/reports/` (model + screen each)
- Test: `dxui/src/tests/dashboard_tests.rs`, `reports_tests.rs`

**Interfaces:**
- Produces: `DashboardModel::load(&Connection, symbol: &str) -> DashboardData { kpis: Vec<Kpi>, bars: Vec<Bar>, recent: Vec<OrderRow> }`; `ReportsModel::run(&Connection, filter) -> ReportData` and `to_csv(&ReportData) -> String`.

- [ ] **Step 1:** Write failing tests with seeded data (use `core/examples/seed_demo.rs` logic or `Seeder`): KPI values equal `ReportService` totals; CSV has a header row and one row per order; an empty database yields empty-state data, not an error.
- [ ] **Step 2:** Run; Expected FAIL. Port `DashboardViewModel` and `ReportsViewModel` logic; Expected PASS.
- [ ] **Step 3:** Build both screens (KPI cards, bars, filters by date/customer/status, export CSV through `FileService`, Task 10 owns the file service; until then export writes to `platform.export_folder()` or shows the desktop save dialog via `rfd`).
- [ ] **Step 4:** Commit.

### Task 7: Customers and Items (with batches and images)

**Files:**
- Create: `dxui/src/customers/`, `dxui/src/items/`
- Test: `dxui/src/tests/customers_tests.rs`, `items_tests.rs`

**Interfaces:**
- Produces: `CustomersModel::{list(search), save(CustomerInput) -> Result<i64, FieldErrors>, delete(id)}`, `ItemsModel::{list, save(ItemInput), delete, batches(item_id), save_batch(BatchInput), delete_batch}`; image picked from disk becomes a data URI for display (`LogoImage` from core handles resizing).

- [ ] **Step 1:** Write failing tests: saving a customer with an empty name returns a `name` field error; delete of a customer with orders is refused with the core error text; stock tone is `out`/`low`/`ok`/`none` per `ItemsViewModel`; an expired batch is flagged.
- [ ] **Step 2:** Run; Expected FAIL. Port logic; Expected PASS.
- [ ] **Step 3:** Build list + dialog screens for both, including search, "view orders" link from a customer (navigates to Orders filtered), item image pick, and batch dialog.
- [ ] **Step 4:** Commit.

### Task 8: Templates and Settings

**Files:**
- Create: `dxui/src/templates/`, `dxui/src/settings/`
- Test: `dxui/src/tests/templates_tests.rs`

**Interfaces:**
- Produces: `TemplatesModel::{list, save, delete, set_default, export, import}` (export/import via `TemplateService` XML), settings model for PIN change, biometric toggle, currency/format preferences present in `SettingsViewModel`.

- [ ] **Step 1:** Write failing tests: a hex accent colour `#12ab` is rejected with a `accent` field error (`HexColor`); deleting the default template is refused; export then import round-trips name, prefix and tax.
- [ ] **Step 2:** Run; Expected FAIL. Port; Expected PASS.
- [ ] **Step 3:** Build screens (template list, editor with live accent preview and logo pick, settings page). Commit.

### Task 9: Orders, order editor, invoices and invoice preview

**Files:**
- Create: `dxui/src/orders/`, `dxui/src/invoices/`, `dxui/src/invoice_preview/`
- Test: `dxui/src/tests/orders_tests.rs`, `invoices_tests.rs`

**Interfaces:**
- Produces: `OrderDraftModel` (lines add/remove/edit, catalogue pick fills description and price, batch pick, totals via `core` `Totals`), `OrdersModel::{list(filter), save(draft) -> Result<i64, FieldErrors>, set_status, delete}`, `InvoicesModel::{list, versions(order_id), generate(order_id) -> GeneratedInvoice, save_pdf}`; preview renders the invoice as HTML from `InvoiceSnapshot` using the template accent and logo.

- [ ] **Step 1:** Write failing tests: a draft with quantity `"abc"` or `"-1"` returns a line error; total equals `Totals` for tax and discount; confirming an order with an out-of-stock batch line is refused with the core error; generating an invoice twice creates version 2 and keeps version 1.
- [ ] **Step 2:** Run; Expected FAIL. Port `OrdersViewModel`, `InvoicesViewModel`, `InvoicePreviewViewModel`; Expected PASS.
- [ ] **Step 3:** Build the screens: orders list with filter chips and search, editor (customer select with "new customer" shortcut, line table with catalogue/batch selects, due date, notes), invoices list with version history, preview with PDF save, share, and open actions.
- [ ] **Step 4:** Commit.

### Task 10: Files, in-app picker, Backup and Google Drive

**Files:**
- Create: `dxui/src/files/` (port of `FileService`), `dxui/src/backup/` (port of `BackupViewModel`, `BackupJob`, `DriveService`)
- Test: `dxui/src/tests/backup_tests.rs`

**Interfaces:**
- Produces: `FileService::{save_bytes(name, mime, bytes) -> Future<SaveResult>, pick_file(mime_types) -> Future<Option<PathBuf>>}` choosing between `rfd` (`FileAccess::Native`), `SystemFiles` (Android), and the in-app browser dialog (`FileAccess::Folder`); `BackupJob::run` unchanged (copy); `BackupModel` for key setup, targets (Folder, Drive), rotation, restore, scheduled backup.

- [ ] **Step 1:** Write failing tests: a job with Folder target writes a sealed archive and prunes to `keep`; restore with a wrong key reports an error and leaves the DB untouched; a failed Drive target does not fail the Folder target (per-target results).
- [ ] **Step 2:** Run; Expected FAIL. Port; Expected PASS.
- [ ] **Step 3:** Build the Backup & settings screens, recovery-key display and the in-app file picker dialog (shortcuts, up, place, choose-here); run backups and restores through `background::run`, guarding against a second run while one is active.
- [ ] **Step 4:** Commit.

### Task 11: Windows parity, switch-over and size check

**Files:**
- Modify: `docs/size-log.md`, `desktop/`

- [ ] **Step 1:** Walk every screen on Windows against the Slint app (`git stash`-free: build the old UI from `ui` crate on `master`, or use `ui/src/tests/screenshots.rs` output) and fix differences in layout, validation messages and flows.
- [ ] **Step 2:** Run `cargo test --workspace` and `cargo build --release -p open-billing`; record exe size as `dioxus-windows` in `docs/size-log.md`. Apply feature trimming (audit `cargo tree -e features -p app-dxui` and `core` features such as `image` codecs, `ureq`) if the size is above baseline, remeasure, and report the numbers to the user.
- [ ] **Step 3:** Commit.

### Task 12: Android

**Files:**
- Modify: `mobile/` (Cargo.toml, `src/lib.rs`, `src/android/*`, packaging via `dx`), `dxui` (mobile feature)
- Keep: `mobile/java/**` (re-hosted)

- [ ] **Step 1 (spike, report findings before proceeding):** With `dx` and a trivial Dioxus app, determine how to (a) set package `com.OpenBill.app`, min SDK 26, permissions from `mobile/Cargo.toml`, launcher icons from `mobile/android/res`, (b) include the three Java bridges and obtain a `JavaVM`/`Context` for JNI, and (c) receive the Android Back button. Write the answers into `mobile/README.md`. If (b) or (c) are not possible with `dx` 0.7, stop and tell the user the options.
- [ ] **Step 2:** Port `android/biometric.rs`, `picker.rs`, `google.rs`, `dex.rs` to the Dioxus host (keep the `Biometrics`, `SystemFiles`, `GoogleAccess`, `PublicDownloads` fn-pointer interfaces so `dxui` code is unchanged); wire Back to `nav::back`.
- [ ] **Step 3:** Safe-area (`env(safe-area-inset-*)`, `viewport-fit=cover`) and keyboard resize (`interactive-widget=resizes-content`) in `app.css`; verify on a device or emulator via `adb` (use the rea adb tools if installed).
- [ ] **Step 4:** `dx build --release --platform android --target aarch64-linux-android`; record APK size as `dioxus-android`; commit.

### Task 13: iOS configuration

**Files:**
- Modify: `mobile/ios/*`, `mobile/launcher/*`

- [ ] **Step 1:** Update `mobile/ios/project.yml`, `Info.plist` and the launcher to the Dioxus iOS build (`dx build --platform ios`), keep icon assets; the phone-sized desktop preview in the launcher becomes `OpenBill-mobile` running `dxui` with `platform.mobile = true` at 390x844.
- [ ] **Step 2:** `cargo check -p OpenBill-mobile` on Windows for the preview target. State clearly in `mobile/README.md` and to the user that the iOS build is untested here. Commit.

### Task 14: Remove Slint and finish

**Files:**
- Delete: `ui/` (Slint crate); rename `dxui/` to `ui/` (package `app-ui`); modify root `Cargo.toml`, READMEs, `.gitignore`

- [ ] **Step 1:** `git rm -r ui`, `git mv dxui ui`, rename the package to `app-ui`, update all path dependencies and `README.md` / `desktop/README.md` / `mobile/README.md` / `ui/README.md`; confirm `grep -ri slint --include=*.toml --include=*.rs --include=*.md .` finds nothing.
- [ ] **Step 2:** Run `cargo test --workspace`, `cargo clippy --workspace`, and release builds for desktop (and Android if available). Append final sizes to `docs/size-log.md`.
- [ ] **Step 3:** Commit and report the before/after size table to the user.
