# Slint to Dioxus conversion: design

## Intent
Replace the Slint UI with Dioxus so one codebase runs on Windows, Android and iOS.
Goal: one component set and one view-model layer for all three; a very small app.

## Goals
- Full feature parity of every screen (auth, dashboard, orders, invoices, invoice preview, customers, items, templates, reports, settings/backup) on Windows, Android and iOS.
- Release size is an explicit goal: measure the Slint release build first, measure after each stage, and stop to ask if a step grows the app.
- `core` is untouched.

## Non-goals
- No new features, no visual redesign beyond porting theme/palette.
- No Dioxus Native (Blitz), no fullstack/web target.

## Constraints
- Dioxus 0.7.x stable (0.8 is alpha). WebView renderer: WebView2 / Android System WebView / WKWebView.
- Android currently uses a NativeActivity with JNI Java bridges (biometric, file picker, Google Drive); these must be re-hosted on Dioxus's Android activity.
- iOS cannot be built or tested on this machine: config is written but flagged untested.
- Packaging moves from cargo-apk to the Dioxus CLI (`dx`), not yet installed.

## Approaches considered
- **A. Dioxus WebView renderer on all platforms** (chosen): mature, small, one codebase; cost is re-hosting Android bridges.
- B. Dioxus Native (Blitz): no WebView, but alpha-quality text input/mobile support; rejected for a billing app.
- C. Staged delivery (Windows, then Android, then iOS): adopted as the way to run A.

## Design
- `core`: unchanged.
- `ui`: Slint screens become Dioxus components (RSX + one small CSS file ported from theme/palette; inline SVG Lucide icons; system fonts only). View-models become signal/handler based, keeping the views / view-models / core split. `Ctx` becomes shared context.
- `desktop`, `mobile`: thin entry points; mobile keeps `Platform` abstractions for biometrics, system files and Google sign-in.
- Slint is removed entirely once parity is reached.

## Size plan
Dioxus default features off (only `desktop`/`mobile`); no font or image assets; audit `core` feature flags (image codecs, rustls/ureq options); arm64-only Android; keep current release profile. Optional later: nightly build-std. No UPX (antivirus false positives).

## Order
1. Baseline release size of current Slint build.
2. Windows port, screen by screen, verifying parity.
3. Android (re-host Java bridges).
4. iOS config (untested here).
5. Remove Slint; final size report.

## Left to the builder
Exact component breakdown, state-management structure, and CSS layout details.
