# OpenBill UI (shared)

Slint front-end shared by the desktop (`../desktop`) and mobile (`../mobile`) apps. See the [project README](../README.md).

- `ui/palette.slint` – **every UI colour**, as a light and a dark set (names
  match the design spec's `--color-*` variables). Edit hex values here to
  re-colour the app. It also holds the invoice paper colours, which stay fixed.
- The look is glass, built only from the palette's colours (theme.slint adds
  the opacities): `Backdrop` (in `components/widgets.slint`) paints the page
  background once behind the window, with three soft lights in the primary,
  secondary and accent pastels; cards, lists and the sidebar are translucent
  `GlassPanel`s of the card colour with a bright rim. Slint can't blur what is
  behind a panel, so the softness comes from the backdrop itself. Dialogs,
  sheets and toasts use a nearly solid layer (`Theme.dialog`) so forms stay
  readable. Buttons, chips and the search box are pills.
- `ui/theme.slint` – maps the palette to the names screens use (`Theme.glass`,
  `Theme.primary`, `Theme.text-muted`, …), picks light or dark from
  `Theme.mode` (`system` / `light` / `dark`, saved in the database), and
  `Theme.text-on(fill)` picks dark or white text for any filled background by
  contrast. Screens never use hex values directly. It also lists the icons.
- `assets/icons/` – [Lucide](https://lucide.dev) icons (ISC licence, see
  `LICENSE-lucide.txt`), saved under the app's own names (`orders.svg` is
  Lucide's `clipboard-list`, and so on). To swap one, download another Lucide
  SVG over the file.
- `ui/` – Slint markup: `theme.slint` (design tokens and icons), `globals.slint`
  (data structs, state and the `Api` callbacks), `components/`, `screens/`, and
  `windows/MainWindow.slint` (shell, navigation and dialogs).
- `assets/app-icon.png` – the app icon (`Icons.app`), used for the window
  icon and the brand marks. The Windows, Android and iOS icons are made from
  the same picture.
- `src/` – the ViewModel side of MVVM. `viewmodels/` has one class per screen
  (`AuthViewModel`, `OrdersViewModel`, `TemplatesViewModel`, …); each registers
  its `Api` callbacks and calls `app-core` services only. `services/`,
  `middlewares/`, `libraries/` and `models/` hold what they share, one class
  per file.
- `src/services/FileService.rs` – the only platform-specific part: native dialogs (`desktop` feature; each kind of file reopens the folder used last) or an export folder plus an in-app file picker (mobile). On Android, logos and invoice PDFs go through the system file picker instead (`SystemFiles`).
