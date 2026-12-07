#[cfg(feature = "desktop")]
use app_core::services::SettingService;
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::libraries::ViewMapper;
use crate::models::{Ctx, FileAccess, PendingPick, PickAction, SystemFileDone, SystemFileResult};
use crate::{AppState, FilePicker, FileRow};

type SystemAction = Box<dyn FnOnce(&Rc<Ctx>, SystemFileResult)>;

thread_local! {
    static SYSTEM_DIALOG: RefCell<Option<(u64, Rc<Ctx>, SystemAction)>> =
        const { RefCell::new(None) };
    static DIALOG_COUNT: Cell<u64> = const { Cell::new(0) };
}

pub(crate) type Filter<'a> = (&'a str, &'a [&'a str]);

pub(crate) struct FileService;

impl FileService {
    pub(crate) fn display_name(path: &Path) -> String {
        path.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default()
    }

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
                let path = Self::native_dialog(ctx, title, filter, start)
                    .set_file_name(file_name)
                    .save_file()?;
                Self::remember_folder(ctx, filter, &path);
                path
            }
            FileAccess::Folder(dir) => {
                let _ = (title, filter, start);
                let dir = Self::save_dir(ctx, dir);
                if let Err(e) = std::fs::create_dir_all(&dir) {
                    ctx.toast("error", format!("Couldn't create the export folder: {e}"));
                    return None;
                }
                Self::unique_path(&dir, file_name)
            }
        })
    }

    #[cfg(feature = "desktop")]
    fn folder_key(filter: Filter) -> Option<String> {
        filter.1.first().map(|ext| format!("folder.{ext}"))
    }

    #[cfg(feature = "desktop")]
    fn native_dialog(
        ctx: &Ctx,
        title: &str,
        filter: Filter,
        start: Option<&Path>,
    ) -> rfd::FileDialog {
        let remembered = Self::folder_key(filter)
            .and_then(|key| {
                ctx.with_conn(|c| SettingService::new(c).get(&key))
                    .ok()
                    .flatten()
            })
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

    #[cfg(feature = "desktop")]
    fn remember_folder(ctx: &Ctx, filter: Filter, file: &Path) {
        if let (Some(key), Some(dir)) = (Self::folder_key(filter), file.parent()) {
            let _ = ctx.with_conn(|c| SettingService::new(c).set(&key, &dir.display().to_string()));
        }
    }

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

    pub(crate) fn saved_label(ctx: &Ctx, path: &Path) -> String {
        match &ctx.platform.files {
            FileAccess::Folder(app_folder) => {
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
            FileAccess::Native => Self::display_name(path),
        }
    }

    pub(crate) fn save(
        ctx: &Ctx,
        title: &str,
        file_name: &str,
        filter: Filter,
        bytes: &[u8],
    ) -> Option<PathBuf> {
        let path = Self::choose_save_path(ctx, title, file_name, filter, None)?;
        match std::fs::write(&path, bytes) {
            Ok(()) => {
                ctx.success(format!("Saved {}", Self::saved_label(ctx, &path)));
                Some(path)
            }
            Err(e) => {
                ctx.toast("error", format!("Couldn't save the file: {e}"));
                None
            }
        }
    }

    pub(crate) fn save_as(
        ctx: &Rc<Ctx>,
        title: &str,
        file_name: &str,
        filter: Filter,
        mime_type: &str,
        bytes: &[u8],
    ) {
        let Some(system) = &ctx.platform.system_files else {
            Self::save(ctx, title, file_name, filter, bytes);
            return;
        };
        let save_in_system = system.save;
        Self::system_dialog(
            ctx,
            Box::new(|ctx: &Rc<Ctx>, result: SystemFileResult| match result {
                SystemFileResult::Done(name) => ctx.success(format!("Saved {name}")),
                SystemFileResult::Cancelled => {}
                SystemFileResult::Error(e) => {
                    ctx.toast("error", Self::failure("Couldn't save the file", &e))
                }
            }),
            |done| save_in_system(file_name, mime_type, bytes, done),
        );
    }

    pub(crate) fn pick_image(
        ctx: &Rc<Ctx>,
        title: &str,
        action: impl FnOnce(&Rc<Ctx>, PathBuf) + 'static,
    ) {
        let Some(system) = &ctx.platform.system_files else {
            Self::pick(ctx, title, ("Picture", &["png", "jpg", "jpeg"]), action);
            return;
        };
        let open = system.open;
        Self::system_dialog(
            ctx,
            Box::new(
                move |ctx: &Rc<Ctx>, result: SystemFileResult| match result {
                    SystemFileResult::Done(path) => action(ctx, PathBuf::from(path)),
                    SystemFileResult::Cancelled => {}
                    SystemFileResult::Error(e) => {
                        ctx.toast("error", Self::failure("Couldn't open the picture", &e))
                    }
                },
            ),
            |done| open(&["image/png", "image/jpeg"], done),
        );
    }

    fn system_dialog(ctx: &Rc<Ctx>, action: SystemAction, show: impl FnOnce(SystemFileDone)) {
        let id = DIALOG_COUNT.with(|n| {
            n.set(n.get() + 1);
            n.get()
        });
        SYSTEM_DIALOG.with(|d| *d.borrow_mut() = Some((id, ctx.clone(), action)));
        show(Box::new(move |result: SystemFileResult| {
            let _ = slint::invoke_from_event_loop(move || {
                let dialog =
                    SYSTEM_DIALOG.with(|d| d.borrow_mut().take_if(|(open, ..)| *open == id));
                if let Some((_, ctx, action)) = dialog {
                    action(&ctx, result);
                }
            });
        }));
    }

    fn failure(what: &str, reason: &str) -> String {
        if reason.trim().is_empty() {
            format!("{what}.")
        } else {
            format!("{what}: {reason}")
        }
    }

    pub(crate) fn pick(
        ctx: &Rc<Ctx>,
        title: &str,
        filter: Filter,
        action: impl FnOnce(&Rc<Ctx>, PathBuf) + 'static,
    ) {
        match &ctx.platform.files {
            #[cfg(feature = "desktop")]
            FileAccess::Native => {
                if let Some(path) = Self::native_dialog(ctx, title, filter, None).pick_file() {
                    Self::remember_folder(ctx, filter, &path);
                    action(ctx, path);
                }
            }
            FileAccess::Folder(dir) => {
                Self::open_browser(ctx, dir, title, filter, false, None, Box::new(action));
            }
        }
    }

    pub(crate) fn choose_save(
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
                if let Some(path) = Self::choose_save_path(ctx, title, file_name, filter, start) {
                    action(ctx, path);
                }
            }
            FileAccess::Folder(dir) => {
                let file_name = file_name.to_string();
                let save_in = move |ctx: &Rc<Ctx>, folder: PathBuf| {
                    action(ctx, Self::unique_path(&folder, &file_name));
                };
                Self::open_browser(ctx, dir, title, filter, true, start, Box::new(save_in));
            }
        }
    }

    pub(crate) fn choose_folder(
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
                Self::open_browser(ctx, dir, title, ("", &[]), true, start, Box::new(action));
            }
        }
    }

    pub(crate) fn open_url(url: &str) -> Result<(), String> {
        #[cfg(feature = "desktop")]
        return open::that_detached(url).map_err(|e| e.to_string());
        #[cfg(not(feature = "desktop"))]
        {
            let _ = url;
            Err("Opening web pages isn't supported here.".into())
        }
    }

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
        let places = Self::pick_places(ctx, app_folder);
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
        Self::show_folder(ctx);
    }

    pub(crate) fn pick_here(ctx: &Rc<Ctx>) {
        let pending = ctx.pending_pick.borrow_mut().take_if(|p| p.folder_mode);
        if let Some(PendingPick { dir, action, .. }) = pending {
            ctx.ui().global::<FilePicker>().set_visible(false);
            action(ctx, dir);
        }
    }

    fn show_folder(ctx: &Ctx) {
        let mut pending = ctx.pending_pick.borrow_mut();
        let Some(p) = pending.as_mut() else {
            return;
        };

        let mut folders = Vec::new();
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&p.dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if Self::display_name(&path).starts_with('.') {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                folders.push(path);
            } else if !p.folder_mode
                && meta.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| p.extensions.iter().any(|e| ext.eq_ignore_ascii_case(e)))
            {
                files.push((path, meta));
            }
        }
        folders.sort_by_key(|f| Self::display_name(f).to_lowercase());
        files.sort_by_key(|(_, m)| std::cmp::Reverse(m.modified().ok()));

        let mut rows: Vec<FileRow> = folders
            .iter()
            .map(|f| FileRow {
                name: Self::display_name(f).into(),
                detail: "Folder".into(),
                folder: true,
            })
            .collect();
        rows.extend(files.iter().map(|(f, m)| {
            FileRow {
                name: Self::display_name(f).into(),
                detail: format!(
                    "{} · {}",
                    m.modified()
                        .ok()
                        .map(|t| chrono::DateTime::<chrono::Local>::from(t)
                            .format("%Y-%m-%d %H:%M")
                            .to_string())
                        .unwrap_or_default(),
                    ViewMapper::human_size(m.len())
                )
                .into(),
                folder: false,
            }
        }));
        p.entries = folders
            .into_iter()
            .map(|f| (f, true))
            .chain(files.into_iter().map(|(f, _)| (f, false)))
            .collect();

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
        fp.set_files(ViewMapper::model(rows));
        fp.set_location(location.into());
        fp.set_can_up(Self::can_go_up(p));
        fp.set_places(ViewMapper::model(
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

    fn can_go_up(p: &PendingPick) -> bool {
        p.places
            .iter()
            .any(|(_, dir)| p.dir != *dir && p.dir.starts_with(dir))
    }

    pub(crate) fn picked(ctx: &Rc<Ctx>, index: i32) {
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
                Self::show_folder(ctx);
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

    pub(crate) fn pick_up(ctx: &Ctx) -> bool {
        let moved = match ctx.pending_pick.borrow_mut().as_mut() {
            Some(p) if Self::can_go_up(p) => p.dir.pop(),
            _ => false,
        };
        if moved {
            Self::show_folder(ctx);
        }
        moved
    }

    pub(crate) fn pick_place(ctx: &Ctx, index: i32) {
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
            Self::show_folder(ctx);
        }
    }

    pub(crate) fn cancel_pick(ctx: &Ctx) {
        ctx.ui().global::<FilePicker>().set_visible(false);
        ctx.pending_pick.borrow_mut().take();
    }

    pub(crate) fn preview(ctx: &Ctx, file_name: &str, bytes: &[u8]) {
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
                Self::save(ctx, "", file_name, ("", &[]), bytes);
            }
        }
    }

    pub(crate) fn open_folder(ctx: &Ctx, path: &Path) {
        #[cfg(feature = "desktop")]
        if let FileAccess::Native = ctx.platform.files {
            if let Err(e) = open::that_detached(path) {
                ctx.toast("error", format!("Couldn't open the folder: {e}"));
            }
            return;
        }
        ctx.toast("info", path.display().to_string());
    }

    pub(crate) fn init_ui_state(ctx: &Ctx) {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_names() {
        let dir = std::env::temp_dir().join(format!("ob-unique-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.pdf"), b"x").unwrap();
        assert_eq!(
            FileService::unique_path(&dir, "a.pdf"),
            dir.join("a (2).pdf")
        );
        assert_eq!(FileService::unique_path(&dir, "b.pdf"), dir.join("b.pdf"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sizes() {
        assert_eq!(ViewMapper::human_size(512), "512 B");
        assert_eq!(ViewMapper::human_size(2048), "2 KB");
        assert_eq!(ViewMapper::human_size(3 << 20), "3.0 MB");
    }
}
