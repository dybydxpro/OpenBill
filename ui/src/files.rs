//! Platform-specific file handling.
//!
//! * **Desktop** (`desktop` feature): native save/open dialogs, which reopen
//!   the folder last used for each kind of file (invoices, logos, backups,
//!   ...), and previews open in the system's default app.
//! * **Mobile**: on Android, pictures come from the system file picker and
//!   invoices are saved through the system "Save as" screen ([`SystemFiles`]).
//!   Other new files go to the shared Download folder on Android (once "All
//!   files access" is granted) or to the app's export folder. Picking other
//!   files opens an in-app browser: on Android it covers the whole internal
//!   storage, elsewhere the export folder.

#[cfg(feature = "desktop")]
use app_core::db::{get_setting, set_setting};
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::convert::model;
use crate::ctx::Ctx;
use crate::{AppState, FilePicker, FileRow};

/// Where and how the app stores and exchanges files on this platform.
pub struct Platform {
    /// Private folder for the database.
    pub data_dir: PathBuf,
    pub files: FileAccess,
    /// Phone/tablet build: touch-first UI tweaks.
    pub mobile: bool,
    /// Initial window size in logical pixels (used by the phone-sized preview).
    pub window_size: Option<(f32, f32)>,
    /// Android: the shared Download folder (needs "All files access").
    pub public_downloads: Option<PublicDownloads>,
    /// Phones: fingerprint / face unlock through the OS.
    pub biometrics: Option<Biometrics>,
    /// Android: the system file picker and "Save as" screen.
    pub system_files: Option<SystemFiles>,
    /// Android: Google Drive access through the system (Google Play
    /// services). Desktop builds sign in through the browser instead.
    pub google: Option<GoogleAccess>,
}

/// Outcome of asking the system for a Google access token: the token, or a
/// message (empty when the user cancelled).
pub type GoogleTokenDone = Box<dyn FnOnce(Result<String, String>) + Send>;

/// Google Drive access granted through the OS.
pub struct GoogleAccess {
    /// Gets an access token for the Drive "files this app created"
    /// permission, then calls `done` once (on any thread). With
    /// `interactive`, the system may show its account chooser and consent
    /// screen; without, it fails instead of asking.
    pub authorize: fn(interactive: bool, done: GoogleTokenDone),
    /// Drops the system's cached token once the app's access was revoked,
    /// so connecting again asks Google for a new grant.
    pub forget: fn(),
}

/// Outcome of a system file dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemFileResult {
    /// Open: the path of the app's copy of the chosen file.
    /// Save: the name the file was saved under.
    Done(String),
    Cancelled,
    /// The text comes from the OS and may be empty.
    Error(String),
}

/// Callback that receives a system dialog's outcome. May run on any thread.
pub type SystemFileDone = Box<dyn FnOnce(SystemFileResult) + Send>;

/// The OS file dialogs on phones (Android's Storage Access Framework). They
/// need no storage permission.
pub struct SystemFiles {
    /// Lets the user choose a file of one of `mime_types` and copies it into
    /// the app, then calls `done` once.
    pub open: fn(mime_types: &[&str], done: SystemFileDone),
    /// Lets the user choose the folder and name for `file_name`, writes
    /// `bytes` there, then calls `done` once.
    pub save: fn(file_name: &str, mime_type: &str, bytes: &[u8], done: SystemFileDone),
}

/// What to do on the UI thread when a system dialog closes.
type SystemAction = Box<dyn FnOnce(&Rc<Ctx>, SystemFileResult)>;

thread_local! {
    /// The system dialog that is open now, as (number, app, action). Opening
    /// another one replaces it, and a late answer from the old one is ignored.
    static SYSTEM_DIALOG: RefCell<Option<(u64, Rc<Ctx>, SystemAction)>> =
        const { RefCell::new(None) };
    static DIALOG_COUNT: Cell<u64> = const { Cell::new(0) };
}

/// Outcome of a system biometric prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BiometricResult {
    Success,
    /// The user dismissed the prompt or chose "Use PIN".
    Cancelled,
    /// The system closed the prompt, e.g. because it opened before the app
    /// was in front. Worth trying again.
    Interrupted,
    /// Too many attempts, hardware error, etc. The text comes from the OS.
    Error(String),
}

/// Callback that receives the prompt's outcome. May run on any thread.
pub type BiometricDone = Box<dyn FnOnce(BiometricResult) + Send>;

/// The device's biometric unlock (Android BiometricPrompt).
pub struct Biometrics {
    /// True when biometrics are set up on the device and usable now.
    pub available: fn() -> bool,
    /// Shows the system prompt with `title`, `subtitle` and a cancel button
    /// labelled `cancel`, then calls `done` once.
    pub authenticate: fn(title: &str, subtitle: &str, cancel: &str, done: BiometricDone),
}

/// The shared Download folder on Android. Writing there needs the user to
/// grant "All files access" once; until then files go to the app folder.
pub struct PublicDownloads {
    pub dir: PathBuf,
    pub has_access: fn() -> bool,
    /// Opens the system screen where the user grants access.
    pub request_access: fn(),
}

impl PublicDownloads {
    /// The folder to use right now: Download when allowed, otherwise `None`.
    fn usable(&self) -> Option<&Path> {
        (self.has_access)().then_some(self.dir.as_path())
    }
}

pub enum FileAccess {
    /// OS file dialogs.
    #[cfg(feature = "desktop")]
    Native,
    /// Everything goes through this folder.
    Folder(PathBuf),
}

/// `("PDF document", &["pdf"])`
pub type Filter<'a> = (&'a str, &'a [&'a str]);

type PickAction = Box<dyn FnOnce(&Rc<Ctx>, PathBuf)>;

/// The in-app file browser while it is open.
pub struct PendingPick {
    /// Folder shown now.
    dir: PathBuf,
    /// Shortcuts as (label, folder). The browser never goes above them.
    places: Vec<(String, PathBuf)>,
    /// File extensions that can be picked, without the dot.
    extensions: Vec<String>,
    /// What the rows on screen point at: (path, is a folder).
    entries: Vec<(PathBuf, bool)>,
    /// Choosing a folder to save in ("Save here") rather than a file.
    folder_mode: bool,
    /// Gets the chosen file, or in folder mode the chosen folder.
    action: PickAction,
}

impl Platform {
    /// Desktop defaults: OS data folder (or `OpenBill_DATA_DIR`) and native dialogs.
    #[cfg(feature = "desktop")]
    pub fn desktop() -> Self {
        let data_dir = std::env::var("OpenBill_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                directories::ProjectDirs::from("com", "OpenBill", "OpenBill")
                    .map(|d| d.data_dir().to_path_buf())
                    .unwrap_or_else(|| PathBuf::from("OpenBill-data"))
            });
        Self {
            data_dir,
            files: FileAccess::Native,
            mobile: false,
            window_size: None,
            public_downloads: None,
            biometrics: None,
            system_files: None,
            google: None,
        }
    }

    pub fn export_folder(&self) -> Option<&Path> {
        match &self.files {
            FileAccess::Folder(dir) => Some(dir),
            #[cfg(feature = "desktop")]
            FileAccess::Native => None,
        }
    }
}

pub fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// `name.pdf` -> `name (2).pdf` until the name is free.
fn unique_path(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(file_name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .expect("some name is free")
}

/// Destination for a new file: a save dialog on desktop (opened in `start`,
/// else in the folder last used for this kind of file), a free name in the
/// export folder on mobile. `None` if the user cancelled.
fn choose_save_path(
    ctx: &Ctx,
    title: &str,
    file_name: &str,
    filter: Filter,
    start: Option<&Path>,
) -> Option<PathBuf> {
    Some(match &ctx.platform.files {
        #[cfg(feature = "desktop")]
        FileAccess::Native => {
            let path = native_dialog(ctx, title, filter, start)
                .set_file_name(file_name)
                .save_file()?;
            remember_folder(ctx, filter, &path);
            path
        }
        FileAccess::Folder(dir) => {
            let _ = (title, filter, start);
            let dir = save_dir(ctx, dir);
            if let Err(e) = std::fs::create_dir_all(&dir) {
                ctx.toast("error", format!("Couldn't create the export folder: {e}"));
                return None;
            }
            unique_path(&dir, file_name)
        }
    })
}

/// Settings key of the folder last used in a desktop dialog for this kind of
/// file, e.g. `folder.pdf` for invoices. Each kind remembers its own folder.
#[cfg(feature = "desktop")]
fn folder_key(filter: Filter) -> Option<String> {
    filter.1.first().map(|ext| format!("folder.{ext}"))
}

/// A desktop open/save dialog. It opens in `start` when given, else in the
/// folder last used for this kind of file, else in Documents (skipping
/// folders that no longer exist).
#[cfg(feature = "desktop")]
fn native_dialog(ctx: &Ctx, title: &str, filter: Filter, start: Option<&Path>) -> rfd::FileDialog {
    let remembered = folder_key(filter)
        .and_then(|key| ctx.with_conn(|c| get_setting(c, &key)).ok().flatten())
        .map(PathBuf::from);
    let documents =
        directories::UserDirs::new().and_then(|u| u.document_dir().map(Path::to_path_buf));
    let mut dialog = rfd::FileDialog::new()
        .set_title(title)
        .add_filter(filter.0, filter.1);
    if let Some(dir) = start
        .map(Path::to_path_buf)
        .into_iter()
        .chain(remembered)
        .chain(documents)
        .find(|d| d.is_dir())
    {
        dialog = dialog.set_directory(dir);
    }
    dialog
}

/// Remembers the folder of a file chosen in a desktop dialog, for next time.
#[cfg(feature = "desktop")]
fn remember_folder(ctx: &Ctx, filter: Filter, file: &Path) {
    if let (Some(key), Some(dir)) = (folder_key(filter), file.parent()) {
        let _ = ctx.with_conn(|c| set_setting(c, &key, &dir.display().to_string()));
    }
}

/// Where a new file goes on a phone: the shared Download folder when we may
/// write there, otherwise the app's own export folder.
fn save_dir(ctx: &Ctx, app_folder: &Path) -> PathBuf {
    if let Some(public) = &ctx.platform.public_downloads {
        if let Some(dir) = public.usable() {
            return dir.to_path_buf();
        }
        (public.request_access)();
        ctx.toast(
            "info",
            "Allow “All files access” for OpenBill so files can be saved to Download. Saved in the app folder for now.",
        );
    }
    app_folder.to_path_buf()
}

/// Shortcuts of the in-app file browser. On Android with "All files access"
/// that is the whole internal storage plus its usual folders; otherwise only
/// the app's own folder (and the system screen to grant access is opened).
fn pick_places(ctx: &Ctx, app_folder: &Path) -> Vec<(String, PathBuf)> {
    let mut places = Vec::new();
    if let Some(public) = &ctx.platform.public_downloads {
        match public.dir.parent().filter(|_| (public.has_access)()) {
            Some(storage) => {
                places.push(("Internal storage".to_string(), storage.to_path_buf()));
                for (label, name) in [
                    ("Download", "Download"),
                    ("Pictures", "Pictures"),
                    ("Camera", "DCIM"),
                    ("Documents", "Documents"),
                ] {
                    let dir = storage.join(name);
                    if dir.is_dir() {
                        places.push((label.to_string(), dir));
                    }
                }
            }
            None => {
                (public.request_access)();
                ctx.toast(
                    "info",
                    "Allow “All files access” for OpenBill to browse your phone's storage. Showing the OpenBill folder for now.",
                );
            }
        }
    }
    places.push(("OpenBill".to_string(), app_folder.to_path_buf()));
    places
}

/// Short description of where a file went, for toasts.
pub fn saved_label(ctx: &Ctx, path: &Path) -> String {
    match &ctx.platform.files {
        FileAccess::Folder(app_folder) => {
            // Relative to internal storage when it's there (e.g.
            // "Documents/Backups/x.obbackup"); the app folder reads "OpenBill".
            if let Ok(rest) = path.strip_prefix(app_folder) {
                return format!("OpenBill/{}", rest.display()).replace('\\', "/");
            }
            let storage = ctx
                .platform
                .public_downloads
                .as_ref()
                .and_then(|p| p.dir.parent());
            match storage.and_then(|s| path.strip_prefix(s).ok()) {
                Some(rest) => rest.display().to_string().replace('\\', "/"),
                None => path.display().to_string(),
            }
        }
        #[cfg(feature = "desktop")]
        FileAccess::Native => display_name(path),
    }
}

/// Saves `bytes` to a user-chosen place and shows a toast. Returns the path,
/// or `None` if cancelled or failed.
pub fn save(
    ctx: &Ctx,
    title: &str,
    file_name: &str,
    filter: Filter,
    bytes: &[u8],
) -> Option<PathBuf> {
    let path = choose_save_path(ctx, title, file_name, filter, None)?;
    match std::fs::write(&path, bytes) {
        Ok(()) => {
            ctx.success(format!("Saved {}", saved_label(ctx, &path)));
            Some(path)
        }
        Err(e) => {
            ctx.toast("error", format!("Couldn't save the file: {e}"));
            None
        }
    }
}

/// Saves `bytes` in a folder the user chooses each time and shows a toast.
/// Android: the system "Save as" screen, where the name can be changed too.
/// Elsewhere the same as [`save`]: the save dialog on desktop.
pub fn save_as(
    ctx: &Rc<Ctx>,
    title: &str,
    file_name: &str,
    filter: Filter,
    mime_type: &str,
    bytes: &[u8],
) {
    let Some(system) = &ctx.platform.system_files else {
        save(ctx, title, file_name, filter, bytes);
        return;
    };
    let save_in_system = system.save;
    system_dialog(
        ctx,
        Box::new(|ctx: &Rc<Ctx>, result: SystemFileResult| match result {
            SystemFileResult::Done(name) => ctx.success(format!("Saved {name}")),
            SystemFileResult::Cancelled => {}
            SystemFileResult::Error(e) => ctx.toast("error", failure("Couldn't save the file", &e)),
        }),
        |done| save_in_system(file_name, mime_type, bytes, done),
    );
}

/// Lets the user choose a PNG or JPEG picture, then runs `action` with it.
/// Android: the system picker (photos, Downloads, Drive, ...). Elsewhere the
/// same as [`pick`].
pub fn pick_image(
    ctx: &Rc<Ctx>,
    title: &str,
    action: impl FnOnce(&Rc<Ctx>, PathBuf) + 'static,
) {
    let Some(system) = &ctx.platform.system_files else {
        pick(ctx, title, ("Picture", &["png", "jpg", "jpeg"]), action);
        return;
    };
    let open = system.open;
    system_dialog(
        ctx,
        Box::new(move |ctx: &Rc<Ctx>, result: SystemFileResult| match result {
            SystemFileResult::Done(path) => action(ctx, PathBuf::from(path)),
            SystemFileResult::Cancelled => {}
            SystemFileResult::Error(e) => {
                ctx.toast("error", failure("Couldn't open the picture", &e))
            }
        }),
        |done| open(&["image/png", "image/jpeg"], done),
    );
}

/// Opens a system dialog with `show`; `action` gets its outcome on the UI thread.
fn system_dialog(ctx: &Rc<Ctx>, action: SystemAction, show: impl FnOnce(SystemFileDone)) {
    let id = DIALOG_COUNT.with(|n| {
        n.set(n.get() + 1);
        n.get()
    });
    SYSTEM_DIALOG.with(|d| *d.borrow_mut() = Some((id, ctx.clone(), action)));
    show(Box::new(move |result: SystemFileResult| {
        // The OS answers on its own thread; hop to the UI thread.
        let _ = slint::invoke_from_event_loop(move || {
            let dialog = SYSTEM_DIALOG.with(|d| d.borrow_mut().take_if(|(open, ..)| *open == id));
            if let Some((_, ctx, action)) = dialog {
                action(&ctx, result);
            }
        });
    }));
}

/// "Couldn't save the file: <reason>", or without the reason when the OS gave none.
fn failure(what: &str, reason: &str) -> String {
    if reason.trim().is_empty() {
        format!("{what}.")
    } else {
        format!("{what}: {reason}")
    }
}

/// Lets the user choose an existing file, then runs `action` with it.
pub fn pick(
    ctx: &Rc<Ctx>,
    title: &str,
    filter: Filter,
    action: impl FnOnce(&Rc<Ctx>, PathBuf) + 'static,
) {
    match &ctx.platform.files {
        #[cfg(feature = "desktop")]
        FileAccess::Native => {
            if let Some(path) = native_dialog(ctx, title, filter, None).pick_file() {
                remember_folder(ctx, filter, &path);
                action(ctx, path);
            }
        }
        FileAccess::Folder(dir) => {
            open_browser(ctx, dir, title, filter, false, None, Box::new(action));
        }
    }
}

/// Lets the user choose where to save `file_name`, then runs `action` with
/// the full path (a free name in the chosen folder). Desktop: the system save
/// dialog, opened in `start` when that folder still exists. Phones: the in-app
/// browser in folder mode ("Save here"), opened in `start` when that folder
/// still exists, else in Download.
pub fn choose_save(
    ctx: &Rc<Ctx>,
    title: &str,
    file_name: &str,
    filter: Filter,
    start: Option<&Path>,
    action: impl FnOnce(&Rc<Ctx>, PathBuf) + 'static,
) {
    match &ctx.platform.files {
        #[cfg(feature = "desktop")]
        FileAccess::Native => {
            if let Some(path) = choose_save_path(ctx, title, file_name, filter, start) {
                action(ctx, path);
            }
        }
        FileAccess::Folder(dir) => {
            let file_name = file_name.to_string();
            let save_in = move |ctx: &Rc<Ctx>, folder: PathBuf| {
                action(ctx, unique_path(&folder, &file_name));
            };
            open_browser(ctx, dir, title, filter, true, start, Box::new(save_in));
        }
    }
}

/// Lets the user choose a folder, then runs `action` with it. Desktop: the
/// system folder dialog. Phones: the in-app browser in folder mode.
pub fn choose_folder(
    ctx: &Rc<Ctx>,
    title: &str,
    start: Option<&Path>,
    action: impl FnOnce(&Rc<Ctx>, PathBuf) + 'static,
) {
    match &ctx.platform.files {
        #[cfg(feature = "desktop")]
        FileAccess::Native => {
            let mut dialog = rfd::FileDialog::new().set_title(title);
            if let Some(dir) = start.filter(|d| d.is_dir()) {
                dialog = dialog.set_directory(dir);
            }
            if let Some(dir) = dialog.pick_folder() {
                action(ctx, dir);
            }
        }
        FileAccess::Folder(dir) => {
            open_browser(ctx, dir, title, ("", &[]), true, start, Box::new(action));
        }
    }
}

/// Opens a web page in the default browser (desktop).
pub fn open_url(url: &str) -> Result<(), String> {
    #[cfg(feature = "desktop")]
    return open::that_detached(url).map_err(|e| e.to_string());
    #[cfg(not(feature = "desktop"))]
    {
        let _ = url;
        Err("Opening web pages isn't supported here.".into())
    }
}

/// Opens the in-app browser (phones). It starts in `start` when given and
/// reachable, else in Download, else in the app folder.
fn open_browser(
    ctx: &Rc<Ctx>,
    app_folder: &Path,
    title: &str,
    filter: Filter,
    folder_mode: bool,
    start: Option<&Path>,
    action: PickAction,
) {
    let _ = std::fs::create_dir_all(app_folder);
    let places = pick_places(ctx, app_folder);
    let reachable =
        |d: &Path| d.is_dir() && places.iter().any(|(_, place)| d.starts_with(place));
    let start = start
        .filter(|d| reachable(d))
        .map(Path::to_path_buf)
        .unwrap_or_else(|| {
            places
                .iter()
                .find(|(label, _)| label == "Download")
                .unwrap_or(&places[0])
                .1
                .clone()
        });
    *ctx.pending_pick.borrow_mut() = Some(PendingPick {
        dir: start,
        places,
        extensions: filter.1.iter().map(|e| e.to_string()).collect(),
        entries: Vec::new(),
        folder_mode,
        action,
    });
    let ui = ctx.ui();
    let fp = ui.global::<FilePicker>();
    fp.set_title(title.into());
    fp.set_choose_folder(folder_mode);
    fp.set_visible(true);
    show_folder(ctx);
}

/// "Save here": the browser is choosing a folder, and the user chose the one
/// shown.
pub fn pick_here(ctx: &Rc<Ctx>) {
    let pending = ctx.pending_pick.borrow_mut().take_if(|p| p.folder_mode);
    if let Some(PendingPick { dir, action, .. }) = pending {
        ctx.ui().global::<FilePicker>().set_visible(false);
        action(ctx, dir);
    }
}

/// Fills the browser with the current folder: subfolders (A to Z), then the
/// files that can be picked (newest first). Hidden entries are left out.
fn show_folder(ctx: &Ctx) {
    let mut pending = ctx.pending_pick.borrow_mut();
    let Some(p) = pending.as_mut() else {
        return;
    };

    let mut folders = Vec::new();
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&p.dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if display_name(&path).starts_with('.') {
            continue;
        }
        // fs::metadata follows symbolic links (the storage root has some).
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            folders.push(path);
        } else if !p.folder_mode
            && meta.is_file()
            && path.extension().is_some_and(|ext| {
                p.extensions.iter().any(|e| ext.eq_ignore_ascii_case(e))
            })
        {
            files.push((path, meta));
        }
    }
    folders.sort_by_key(|f| display_name(f).to_lowercase());
    files.sort_by_key(|(_, m)| std::cmp::Reverse(m.modified().ok()));

    let mut rows: Vec<FileRow> = folders
        .iter()
        .map(|f| FileRow {
            name: display_name(f).into(),
            detail: "Folder".into(),
            folder: true,
        })
        .collect();
    rows.extend(files.iter().map(|(f, m)| FileRow {
        name: display_name(f).into(),
        detail: format!(
            "{} · {}",
            m.modified()
                .ok()
                .map(|t| chrono::DateTime::<chrono::Local>::from(t)
                    .format("%Y-%m-%d %H:%M")
                    .to_string())
                .unwrap_or_default(),
            human_size(m.len())
        )
        .into(),
        folder: false,
    }));
    p.entries = folders
        .into_iter()
        .map(|f| (f, true))
        .chain(files.into_iter().map(|(f, _)| (f, false)))
        .collect();

    // The most specific shortcut containing this folder names the location.
    let place = p
        .places
        .iter()
        .enumerate()
        .filter(|(_, (_, dir))| p.dir.starts_with(dir))
        .max_by_key(|(_, (_, dir))| dir.components().count());
    let location = match place {
        Some((_, (label, dir))) => std::iter::once(label.clone())
            .chain(
                p.dir
                    .strip_prefix(dir)
                    .unwrap_or(Path::new(""))
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().to_string()),
            )
            .collect::<Vec<_>>()
            .join(" › "),
        None => p.dir.display().to_string(),
    };
    let extensions = p
        .extensions
        .iter()
        .map(|e| format!(".{e}"))
        .collect::<Vec<_>>()
        .join(" / ");

    let ui = ctx.ui();
    let fp = ui.global::<FilePicker>();
    fp.set_files(model(rows));
    fp.set_location(location.into());
    fp.set_can_up(can_go_up(p));
    fp.set_places(model(
        p.places.iter().map(|(label, _)| label.into()).collect(),
    ));
    fp.set_place(place.map_or(-1, |(i, _)| i as i32));
    fp.set_empty_text(
        if p.folder_mode {
            "No folders in here. Tap “Save here” to use this folder.".to_string()
        } else {
            format!("No folders or {extensions} files here.")
        }
        .into(),
    );
}

/// True when the current folder is inside a shortcut, not one itself.
fn can_go_up(p: &PendingPick) -> bool {
    p.places
        .iter()
        .any(|(_, dir)| p.dir != *dir && p.dir.starts_with(dir))
}

/// Called by the in-app browser: opens a folder or picks a file.
pub fn picked(ctx: &Rc<Ctx>, index: i32) {
    let entry = ctx.pending_pick.borrow().as_ref().and_then(|p| {
        usize::try_from(index)
            .ok()
            .and_then(|i| p.entries.get(i).cloned())
    });
    match entry {
        Some((dir, true)) => {
            if let Some(p) = ctx.pending_pick.borrow_mut().as_mut() {
                p.dir = dir;
            }
            show_folder(ctx);
        }
        Some((file, false)) => {
            ctx.ui().global::<FilePicker>().set_visible(false);
            let pending = ctx.pending_pick.borrow_mut().take();
            if let Some(PendingPick { action, .. }) = pending {
                action(ctx, file);
            }
        }
        None => {}
    }
}

/// Goes to the parent folder. Returns false when already at a shortcut.
pub fn pick_up(ctx: &Ctx) -> bool {
    let moved = match ctx.pending_pick.borrow_mut().as_mut() {
        Some(p) if can_go_up(p) => p.dir.pop(),
        _ => false,
    };
    if moved {
        show_folder(ctx);
    }
    moved
}

/// Jumps to one of the shortcuts.
pub fn pick_place(ctx: &Ctx, index: i32) {
    let jumped = match ctx.pending_pick.borrow_mut().as_mut() {
        Some(p) => match usize::try_from(index).ok().and_then(|i| p.places.get(i)) {
            Some((_, dir)) => {
                p.dir = dir.clone();
                true
            }
            None => false,
        },
        None => false,
    };
    if jumped {
        show_folder(ctx);
    }
}

pub fn cancel_pick(ctx: &Ctx) {
    ctx.ui().global::<FilePicker>().set_visible(false);
    ctx.pending_pick.borrow_mut().take();
}

/// Shows a generated file: opens it on desktop, saves it on mobile.
pub fn preview(ctx: &Ctx, file_name: &str, bytes: &[u8]) {
    match &ctx.platform.files {
        #[cfg(feature = "desktop")]
        FileAccess::Native => {
            let result = (|| {
                let dir = std::env::temp_dir().join("OpenBill");
                std::fs::create_dir_all(&dir)?;
                let path = dir.join(file_name);
                std::fs::write(&path, bytes)?;
                open::that_detached(&path)
            })();
            if let Err(e) = result {
                ctx.toast("error", format!("Couldn't open the file: {e}"));
            }
        }
        FileAccess::Folder(_) => {
            save(ctx, "", file_name, ("", &[]), bytes);
        }
    }
}

/// Opens a folder in the OS file manager (desktop only).
pub fn open_folder(ctx: &Ctx, path: &Path) {
    #[cfg(feature = "desktop")]
    if let FileAccess::Native = ctx.platform.files {
        if let Err(e) = open::that_detached(path) {
            ctx.toast("error", format!("Couldn't open the folder: {e}"));
        }
        return;
    }
    ctx.toast("info", path.display().to_string());
}

pub(crate) fn human_size(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / (1 << 20) as f64),
        b if b >= 1 << 10 => format!("{:.0} KB", b as f64 / (1 << 10) as f64),
        b => format!("{b} B"),
    }
}

pub fn init_ui_state(ctx: &Ctx) {
    let ui = ctx.ui();
    let s = ui.global::<AppState>();
    s.set_mobile(ctx.platform.mobile);
    s.set_export_folder(
        ctx.platform
            .export_folder()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
            .into(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_names() {
        let dir = std::env::temp_dir().join(format!("ob-unique-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.pdf"), b"x").unwrap();
        assert_eq!(unique_path(&dir, "a.pdf"), dir.join("a (2).pdf"));
        assert_eq!(unique_path(&dir, "b.pdf"), dir.join("b.pdf"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sizes() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(2048), "2 KB");
        assert_eq!(human_size(3 << 20), "3.0 MB");
    }
}
