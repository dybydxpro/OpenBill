# OpenBilling UI (shared)

Slint front-end shared by the desktop (`../desktop`) and mobile (`../mobile`) apps. See the [project README](../README.md).

- `ui/palette.slint` – **every UI colour**, as a light and a dark set (names
  match the design spec's `--color-*` variables). Edit hex values here to
  re-colour the app. It also holds the invoice paper colours, which stay fixed.
- `ui/theme.slint` – maps the palette to the names screens use (`Theme.surface`,
  `Theme.primary`, `Theme.text-muted`, …), picks light or dark from
  `Theme.mode` (`system` / `light` / `dark`, saved in the database), and
  `Theme.text-on(fill)` picks dark or white text for any filled background by
  contrast. Screens never use hex values directly.
- `ui/` – Slint markup: `theme.slint` (design tokens and icons), `globals.slint`
  (data structs, state and the `Api` callbacks), `components/`, `screens/`, and
  `windows/MainWindow.slint` (shell, navigation and dialogs).
- `src/` – one controller per area (`auth_ui`, `orders_ui`, `templates_ui`, …).
  Each registers its `Api` callbacks and calls into `app-core`.
- `src/files.rs` – the only platform-specific part: native dialogs (`desktop` feature; each kind of file reopens the folder used last) or an export folder plus an in-app file picker (mobile). On Android, logos and invoice PDFs go through the system file picker instead (`SystemFiles`).
