//! Backups: saving and restoring by hand, the backup password, automatic
//! backups and Google Drive.
//!
//! Slow work (encrypting, uploading, downloading, deriving keys) runs on a
//! worker thread; the result comes back to the UI thread through
//! [`on_ui`]. Only the database snapshot itself is taken on the UI thread,
//! because the connection lives there.

use app_core::backup_crypto::{self, BackupKey};
use app_core::backup_schedule::{self, Frequency, Schedule, Target, TargetState};
use app_core::backup_service::{self, BackupKind, BackupManifest, FILE_EXTENSION, Snapshot};
use app_core::db::{get_setting, now_string, set_setting};
use app_core::google_auth::{self, OAuthClient, SignIn};
use app_core::google_drive::{Drive, DriveFile};
use app_core::{CoreError, auth_service};
use chrono::{Local, NaiveDateTime};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::ctx::Ctx;
use crate::files::GoogleTokenDone;
use crate::{Api, BackupState, DriveBackupRow, auth_ui, files, settings_ui};

/// When this device last made a backup of any kind.
pub const LAST_BACKUP_KEY: &str = "device.backup.last";
/// Folder the last manual backup was saved in (offered first next time).
const BACKUP_FOLDER_KEY: &str = "device.backup.folder";
const DRIVE_EMAIL: &str = "device.gdrive.email";
/// Desktop only: the refresh token from the browser sign-in.
const DRIVE_REFRESH: &str = "device.gdrive.refresh_token";
/// Scratch folder in the data folder: snapshots, downloads, decrypted copies.
const WORK_DIR: &str = ".backup-work";
const CHECK_EVERY: Duration = Duration::from_secs(60);
const FIRST_CHECK: Duration = Duration::from_secs(8);
/// After a failed automatic backup, wait this long before trying again.
const RETRY_AFTER: Duration = Duration::from_secs(15 * 60);
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const TIME_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

thread_local! {
    /// The app, for results arriving from worker threads.
    static CTX: RefCell<Option<Rc<Ctx>>> = const { RefCell::new(None) };
    static TIMER: Timer = Timer::default();
    static RETRY_AT: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Set to stop the sign-in that is waiting for the browser.
    static CONNECT_CANCEL: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
    /// Backups shown in the "Restore from Google Drive" list, in order.
    static DRIVE_LIST: RefCell<Vec<DriveFile>> = const { RefCell::new(Vec::new()) };
    /// The encrypted backup waiting for its password.
    static PENDING_UNLOCK: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

pub fn init(ctx: &Rc<Ctx>) {
    CTX.with(|c| *c.borrow_mut() = Some(ctx.clone()));
    // Decrypted or downloaded copies left by an earlier session.
    let _ = std::fs::remove_dir_all(work_dir(ctx));

    let ui = ctx.ui();
    let api = ui.global::<Api>();
    let c = ctx.clone();
    api.on_create_backup(move || create_backup(&c));
    let c = ctx.clone();
    api.on_restore_backup(move || restore_from_file(&c));
    let c = ctx.clone();
    api.on_backup_password_edit(move |open| edit_password(&c, open));
    let c = ctx.clone();
    api.on_backup_password_save(move || save_password(&c));
    let c = ctx.clone();
    api.on_schedule_frequency(move |key| {
        update_schedule(&c, |s| s.frequency = Frequency::from_key(&key));
        check_soon(&c);
    });
    let c = ctx.clone();
    api.on_schedule_to_folder(move |on| schedule_to_folder(&c, on));
    let c = ctx.clone();
    api.on_schedule_choose_folder(move || choose_schedule_folder(&c));
    let c = ctx.clone();
    api.on_schedule_to_drive(move |on| schedule_to_drive(&c, on));
    let c = ctx.clone();
    api.on_schedule_keep(move |n| update_schedule(&c, |s| s.keep = n.max(1) as u32));
    let c = ctx.clone();
    api.on_schedule_run_now(move || run_backups(&c, Run::Now));
    let c = ctx.clone();
    api.on_drive_connect(move || connect(&c));
    let c = ctx.clone();
    api.on_drive_cancel_connect(move || cancel_connect(&c));
    let c = ctx.clone();
    api.on_drive_disconnect(move || disconnect(&c));
    let c = ctx.clone();
    api.on_drive_backup_now(move || drive_backup_now(&c));
    let c = ctx.clone();
    api.on_drive_restore(move || drive_restore(&c));
    let c = ctx.clone();
    api.on_drive_restore_pick(move |i| drive_restore_pick(&c, i));
    let c = ctx.clone();
    api.on_drive_list_close(move || close_drive_list(&c));
    let c = ctx.clone();
    api.on_backup_unlock(move || unlock(&c));
    let c = ctx.clone();
    api.on_backup_unlock_cancel(move || cancel_unlock(&c));

    refresh(ctx);
    start_schedule(ctx);
}

// ---------------------------------------------------------------- helpers --

/// Runs `f` with the app on the UI thread. Callable from any thread.
fn on_ui(f: impl FnOnce(&Rc<Ctx>) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ctx) = CTX.with(|c| c.borrow().clone()) {
            f(&ctx);
        }
    });
}

/// Runs `work` on a worker thread, then `done` with its result on the UI thread.
fn background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(&Rc<Ctx>, T) + Send + 'static,
) {
    std::thread::spawn(move || {
        let result = work();
        on_ui(move |ctx| done(ctx, result));
    });
}

fn work_dir(ctx: &Ctx) -> PathBuf {
    ctx.platform.data_dir.join(WORK_DIR)
}

fn set_busy(ctx: &Ctx, text: &str) {
    let ui = ctx.ui();
    let s = ui.global::<BackupState>();
    s.set_busy(!text.is_empty());
    s.set_busy_text(text.into());
}

fn is_busy(ctx: &Ctx) -> bool {
    ctx.ui().global::<BackupState>().get_busy()
}

/// `2026-12-07 15:30:12` (or Drive's RFC 3339) as `7 Dec 2026, 15:30`.
pub(crate) fn nice_time(s: &str) -> String {
    if let Ok(t) = NaiveDateTime::parse_from_str(s, TIME_FORMAT) {
        return t.format("%-d %b %Y, %H:%M").to_string();
    }
    if let Ok(t) = chrono::DateTime::parse_from_rfc3339(s) {
        return t.with_timezone(&Local).format("%-d %b %Y, %H:%M").to_string();
    }
    s.to_string()
}

/// One line about a destination of automatic backups, and whether it failed.
pub(crate) fn status_text(
    frequency: Frequency,
    state: &TargetState,
    now: NaiveDateTime,
) -> (String, bool) {
    if let Some(error) = &state.last_error {
        return (format!("Last attempt failed: {error}"), true);
    }
    let Some(last) = &state.last_run else {
        return ("No automatic backup yet. The first one runs shortly.".into(), false);
    };
    let next = NaiveDateTime::parse_from_str(last, TIME_FORMAT)
        .ok()
        .and_then(|t| frequency.next_after(t));
    let next = match next {
        Some(t) if t > now => nice_time(&t.format(TIME_FORMAT).to_string()),
        _ => "soon".into(),
    };
    (format!("Last backup {}. Next: {next}.", nice_time(last)), false)
}

pub(crate) fn drive_detail(f: &DriveFile) -> String {
    let kind = if f.name.starts_with(backup_schedule::AUTO_PREFIX) {
        "automatic"
    } else {
        "saved by hand"
    };
    format!(
        "{} · {} · {kind}",
        nice_time(&f.created_time),
        files::human_size(f.size)
    )
}

// ---------------------------------------------------------------- refresh --

/// Fills the backup cards on the settings page.
pub fn refresh(ctx: &Ctx) {
    let ui = ctx.ui();
    let s = ui.global::<BackupState>();
    let key = ctx.with_conn(backup_crypto::get_key).ok().flatten();
    s.set_has_password(key.is_some());
    s.set_password_info(
        key.map(|k| {
            format!(
                "Set on {}. Every backup is encrypted with it.",
                nice_time(&k.created_at)
            )
        })
        .unwrap_or_default()
        .into(),
    );

    let sched = ctx.with_conn(backup_schedule::load).unwrap_or_default();
    s.set_frequency(sched.frequency.key().into());
    s.set_to_folder(sched.to_folder);
    s.set_folder(sched.folder.clone().into());
    s.set_to_drive(sched.to_drive);
    s.set_keep(sched.keep as i32);
    let now = Local::now().naive_local();
    let line = |target, on: bool| -> (String, bool) {
        if !on {
            return (String::new(), false);
        }
        let st = ctx
            .with_conn(|c| backup_schedule::target_state(c, target))
            .unwrap_or_default();
        status_text(sched.frequency, &st, now)
    };
    let (folder_line, folder_failed) = if sched.to_folder && sched.folder.trim().is_empty() {
        ("Choose a folder first.".to_string(), true)
    } else {
        line(Target::Folder, sched.to_folder)
    };
    s.set_folder_status(folder_line.into());
    s.set_folder_failed(folder_failed);
    let (drive_line, drive_failed) = line(Target::Drive, sched.to_drive);
    s.set_drive_status(drive_line.into());
    s.set_drive_failed(drive_failed);

    let google = google(ctx);
    s.set_drive_available(google.is_some());
    s.set_drive_unavailable_reason(
        if ctx.platform.mobile {
            "Google Drive isn't available on this device."
        } else {
            "Google Drive isn't set up in this build of OpenBill. Whoever builds the app sets \
             OPENBILL_GOOGLE_CLIENT_ID (see the README)."
        }
        .into(),
    );
    s.set_drive_connected(google.is_some() && drive_connected(ctx));
    s.set_drive_account(
        ctx.with_conn(|c| get_setting(c, DRIVE_EMAIL))
            .ok()
            .flatten()
            .unwrap_or_default()
            .into(),
    );
}

// ------------------------------------------------------ manual backup/restore --

/// Saves a backup where the user chooses, starting in the folder used last time.
fn create_backup(ctx: &Rc<Ctx>) {
    let name = format!(
        "OpenBill-backup-{}.{FILE_EXTENSION}",
        Local::now().format("%Y-%m-%d")
    );
    let last_folder = ctx
        .with_conn(|c| get_setting(c, BACKUP_FOLDER_KEY))
        .ok()
        .flatten()
        .map(PathBuf::from);
    files::choose_save(
        ctx,
        "Save backup",
        &name,
        ("OpenBill backup", &[FILE_EXTENSION]),
        last_folder.as_deref(),
        write_backup,
    );
}

fn write_backup(ctx: &Rc<Ctx>, path: PathBuf) {
    if let Some(folder) = path.parent() {
        let _ = ctx.with_conn(|c| set_setting(c, BACKUP_FOLDER_KEY, &folder.display().to_string()));
    }
    let encrypted = ctx
        .with_conn(backup_crypto::get_key)
        .is_ok_and(|k| k.is_some());
    match ctx.with_conn(|c| backup_service::create_backup(c, &path)) {
        Ok(m) => {
            let _ = ctx.with_conn(|c| set_setting(c, LAST_BACKUP_KEY, &now_string()));
            ctx.success(format!(
                "{} saved to {}: {} orders, {} invoices, {} customers, {} items",
                if encrypted { "Encrypted backup" } else { "Backup" },
                files::saved_label(ctx, &path),
                m.orders,
                m.invoices,
                m.customers,
                m.items
            ));
            settings_ui::refresh(ctx);
        }
        Err(e) => ctx.fail(&e),
    }
}

fn restore_from_file(ctx: &Rc<Ctx>) {
    files::pick(
        ctx,
        "Restore backup",
        ("OpenBill backup", &[FILE_EXTENSION]),
        begin_restore,
    );
}

/// Restores `path`: asks for the password first when it is encrypted.
fn begin_restore(ctx: &Rc<Ctx>, path: PathBuf) {
    match backup_service::read_kind(&path) {
        Err(e) => ctx.fail(&e),
        Ok(BackupKind::Plain(manifest)) => confirm_restore(ctx, manifest, path),
        Ok(BackupKind::Encrypted { created_at }) => {
            PENDING_UNLOCK.with(|p| *p.borrow_mut() = Some(path));
            let ui = ctx.ui();
            let s = ui.global::<BackupState>();
            s.set_unlock_info(
                format!(
                    "This backup from {} is encrypted. Enter the backup password that was set when it was made.",
                    nice_time(&created_at)
                )
                .into(),
            );
            s.set_unlock_password(SharedString::new());
            s.set_unlock_error(SharedString::new());
            s.set_unlock_working(false);
            s.set_unlock_visible(true);
        }
    }
}

fn unlock(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    let s = ui.global::<BackupState>();
    if s.get_unlock_working() {
        return;
    }
    let password = s.get_unlock_password().to_string();
    if password.is_empty() {
        s.set_unlock_error("Enter the backup password.".into());
        return;
    }
    let Some(path) = PENDING_UNLOCK.with(|p| p.borrow().clone()) else {
        s.set_unlock_visible(false);
        return;
    };
    let out = work_dir(ctx).join("restore-decrypted.obbackup");
    s.set_unlock_working(true);
    s.set_unlock_error(SharedString::new());
    background(
        move || {
            std::fs::create_dir_all(out.parent().unwrap_or(Path::new(".")))?;
            backup_service::decrypt_backup(&path, &password, &out).map(|m| (m, out))
        },
        |ctx, result| {
            let ui = ctx.ui();
            let s = ui.global::<BackupState>();
            s.set_unlock_working(false);
            if !s.get_unlock_visible() {
                return; // cancelled meanwhile
            }
            match result {
                Ok((manifest, plain)) => {
                    s.set_unlock_visible(false);
                    s.set_unlock_password(SharedString::new());
                    PENDING_UNLOCK.with(|p| p.borrow_mut().take());
                    confirm_restore(ctx, manifest, plain);
                }
                Err(e) => s.set_unlock_error(e.to_string().into()),
            }
        },
    );
}

fn cancel_unlock(ctx: &Ctx) {
    let ui = ctx.ui();
    let s = ui.global::<BackupState>();
    s.set_unlock_visible(false);
    s.set_unlock_password(SharedString::new());
    PENDING_UNLOCK.with(|p| p.borrow_mut().take());
}

fn confirm_restore(ctx: &Rc<Ctx>, manifest: BackupManifest, path: PathBuf) {
    let message = format!(
        "Backup from {} with {} customers, {} orders, {} invoices and {} items.\n\nAll current data will be replaced, including your PIN and recovery key. You'll sign in with the PIN that was active when this backup was made.",
        nice_time(&manifest.created_at),
        manifest.customers,
        manifest.orders,
        manifest.invoices,
        manifest.items
    );
    ctx.confirm(
        "Restore this backup?",
        &message,
        "Replace my data",
        true,
        move |c| {
            let result = c.app.borrow_mut().restore_backup(&path);
            if path.starts_with(work_dir(c)) {
                let _ = std::fs::remove_file(&path);
            }
            match result {
                Ok(_) => {
                    settings_ui::load_theme(c);
                    refresh(c);
                    auth_ui::lock(c);
                    c.success("Backup restored. Sign in with the backup's PIN.");
                }
                Err(e) => c.fail(&e),
            }
        },
    );
}

/// Android Back: closes a backup dialog. True if one was open.
pub fn close_dialog(ctx: &Rc<Ctx>) -> bool {
    let ui = ctx.ui();
    let s = ui.global::<BackupState>();
    if s.get_unlock_visible() {
        cancel_unlock(ctx);
        return true;
    }
    if s.get_drive_list_visible() {
        close_drive_list(ctx);
        return true;
    }
    false
}

// --------------------------------------------------------- backup password --

fn edit_password(ctx: &Ctx, open: bool) {
    let ui = ctx.ui();
    let s = ui.global::<BackupState>();
    s.set_password_editing(open);
    s.set_new_password(SharedString::new());
    s.set_confirm_password(SharedString::new());
    s.set_password_error(SharedString::new());
}

fn save_password(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    let s = ui.global::<BackupState>();
    if s.get_password_saving() {
        return;
    }
    let (password, confirm) = (
        s.get_new_password().to_string(),
        s.get_confirm_password().to_string(),
    );
    s.set_password_saving(true);
    s.set_password_error(SharedString::new());
    // Deriving the key is deliberately slow; keep the UI responsive.
    background(
        move || backup_crypto::new_key(&password, &confirm),
        |ctx, key: app_core::Result<BackupKey>| {
            let ui = ctx.ui();
            let s = ui.global::<BackupState>();
            s.set_password_saving(false);
            match key.and_then(|k| ctx.with_conn(|c| backup_crypto::store_key(c, &k))) {
                Ok(()) => {
                    edit_password(ctx, false);
                    refresh(ctx);
                    ctx.success("Backup password saved. New backups are encrypted with it.");
                }
                Err(e) => s.set_password_error(e.to_string().into()),
            }
        },
    );
}

// ---------------------------------------------------------- the schedule --

fn update_schedule(ctx: &Ctx, change: impl FnOnce(&mut Schedule)) {
    let result = ctx.with_conn(|c| {
        let mut s = backup_schedule::load(c)?;
        change(&mut s);
        backup_schedule::save(c, &s)
    });
    if let Err(e) = result {
        ctx.fail(&e);
    }
    refresh(ctx);
}

fn schedule_to_folder(ctx: &Rc<Ctx>, on: bool) {
    let has_folder = ctx
        .with_conn(backup_schedule::load)
        .is_ok_and(|s| !s.folder.trim().is_empty());
    if on && !has_folder {
        refresh(ctx); // the switch stays off until a folder is chosen
        choose_schedule_folder(ctx);
        return;
    }
    update_schedule(ctx, |s| s.to_folder = on);
    check_soon(ctx);
}

fn choose_schedule_folder(ctx: &Rc<Ctx>) {
    let start = ctx
        .with_conn(backup_schedule::load)
        .ok()
        .map(|s| PathBuf::from(s.folder))
        .filter(|p| !p.as_os_str().is_empty());
    files::choose_folder(ctx, "Folder for automatic backups", start.as_deref(), |ctx, dir| {
        update_schedule(ctx, |s| {
            s.folder = dir.display().to_string();
            s.to_folder = true;
        });
        check_soon(ctx);
    });
}

fn schedule_to_drive(ctx: &Rc<Ctx>, on: bool) {
    if on {
        let problem = if !drive_connected(ctx) {
            Some("Connect Google Drive first.")
        } else if !ctx.with_conn(backup_crypto::get_key).is_ok_and(|k| k.is_some()) {
            Some("Set a backup password first: only encrypted backups are uploaded.")
        } else {
            None
        };
        if let Some(p) = problem {
            refresh(ctx);
            ctx.toast("info", p);
            return;
        }
    }
    update_schedule(ctx, |s| s.to_drive = on);
    check_soon(ctx);
}

/// Checks for due backups every minute while the app runs, and soon after start.
fn start_schedule(ctx: &Rc<Ctx>) {
    let c = ctx.clone();
    TIMER.with(|t| {
        t.start(TimerMode::Repeated, CHECK_EVERY, move || {
            run_backups(&c, Run::Scheduled)
        })
    });
    let c = ctx.clone();
    Timer::single_shot(FIRST_CHECK, move || run_backups(&c, Run::Scheduled));
}

/// Looks for due backups shortly (after a settings change).
fn check_soon(ctx: &Rc<Ctx>) {
    RETRY_AT.with(|r| r.set(None));
    let c = ctx.clone();
    Timer::single_shot(Duration::from_secs(2), move || run_backups(&c, Run::Scheduled));
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Run {
    /// Timer: only due destinations, skipped when nothing changed.
    Scheduled,
    /// "Back up now": every enabled destination, right away.
    Now,
}

fn run_backups(ctx: &Rc<Ctx>, how: Run) {
    if is_busy(ctx) {
        if how == Run::Now {
            ctx.toast("info", "A backup is already running.");
        }
        return;
    }
    // Nothing to protect before the first sign-in is set up.
    if !ctx.with_conn(auth_service::is_initialized).unwrap_or(false) {
        return;
    }
    if how == Run::Scheduled
        && RETRY_AT.with(|r| r.get()).is_some_and(|t| Instant::now() < t)
    {
        return;
    }
    let now = Local::now().naive_local();
    let Ok(sched) = ctx.with_conn(backup_schedule::load) else {
        return;
    };
    let mut targets = match how {
        Run::Scheduled => ctx
            .with_conn(|c| backup_schedule::due_targets(c, now))
            .unwrap_or_default(),
        Run::Now => [
            (Target::Folder, sched.to_folder && !sched.folder.trim().is_empty()),
            (Target::Drive, sched.to_drive),
        ]
        .into_iter()
        .filter_map(|(t, on)| on.then_some(t))
        .collect(),
    };
    if targets.is_empty() {
        if how == Run::Now {
            ctx.toast("info", "Turn on a folder or Google Drive for automatic backups first.");
        }
        return;
    }

    let key = ctx.with_conn(backup_crypto::get_key).ok().flatten();
    if targets.contains(&Target::Drive) {
        let problem = if key.is_none() {
            Some("Set a backup password: only encrypted backups are uploaded.")
        } else if !drive_connected(ctx) {
            Some("Google Drive isn't connected. Connect it again.")
        } else {
            None
        };
        if let Some(p) = problem {
            let _ = ctx.with_conn(|c| backup_schedule::record_failure(c, Target::Drive, p));
            targets.retain(|t| *t != Target::Drive);
        }
    }
    if targets.is_empty() {
        refresh(ctx);
        return;
    }

    let snapshot = match ctx.with_conn(|c| Snapshot::take(c, &work_dir(ctx))) {
        Ok(s) => s,
        Err(e) => {
            for t in &targets {
                let _ = ctx.with_conn(|c| backup_schedule::record_failure(c, *t, &e.to_string()));
            }
            refresh(ctx);
            return ctx.fail(&e);
        }
    };
    let hash = snapshot.content_hash.clone();
    if how == Run::Scheduled {
        // Destinations that already hold exactly this data need nothing new.
        let at = now_string();
        targets.retain(|t| {
            let same = ctx
                .with_conn(|c| backup_schedule::target_state(c, *t))
                .is_ok_and(|st| st.last_hash.as_deref() == Some(hash.as_str()));
            if same {
                let _ = ctx.with_conn(|c| backup_schedule::record_success(c, *t, &at, &hash));
            }
            !same
        });
        if targets.is_empty() {
            refresh(ctx);
            return;
        }
    }

    let job = BackupJob {
        snapshot,
        key,
        targets: targets.clone(),
        folder: PathBuf::from(&sched.folder),
        keep: sched.keep,
        name: backup_schedule::auto_file_name(now),
    };
    let previous_errors: Vec<Option<String>> = targets
        .iter()
        .map(|t| {
            ctx.with_conn(|c| backup_schedule::target_state(c, *t))
                .ok()
                .and_then(|s| s.last_error)
        })
        .collect();
    set_busy(ctx, "Backing up…");
    let done = move |ctx: &Rc<Ctx>, results: Vec<(Target, Result<(), String>)>| {
        finish_backups(ctx, how, &hash, results, previous_errors)
    };
    if targets.contains(&Target::Drive) {
        with_drive(ctx, how == Run::Now, move |drive| job.run(Some(drive)), done);
    } else {
        background(move || job.run(None), done);
    }
}

/// An automatic backup, run on a worker thread.
struct BackupJob {
    snapshot: Snapshot,
    key: Option<BackupKey>,
    targets: Vec<Target>,
    folder: PathBuf,
    keep: u32,
    name: String,
}

impl BackupJob {
    fn run(self, drive: Option<app_core::Result<Drive>>) -> Vec<(Target, Result<(), String>)> {
        let bytes = match self.snapshot.seal(self.key.as_ref()) {
            Ok(b) => b,
            Err(e) => {
                return self
                    .targets
                    .iter()
                    .map(|t| (*t, Err(e.to_string())))
                    .collect();
            }
        };
        self.targets
            .iter()
            .map(|t| {
                let result = match t {
                    Target::Folder => (|| -> app_core::Result<()> {
                        std::fs::create_dir_all(&self.folder)?;
                        backup_service::write_atomic(&self.folder.join(&self.name), &bytes)?;
                        backup_schedule::prune_folder(&self.folder, self.keep)?;
                        Ok(())
                    })(),
                    Target::Drive => match &drive {
                        Some(Ok(d)) => (|| -> app_core::Result<()> {
                            let folder = d.backup_folder()?;
                            d.upload(&folder, &self.name, &bytes)?;
                            d.prune(&folder, self.keep)?;
                            Ok(())
                        })(),
                        Some(Err(e)) => Err(CoreError::Network(e.to_string())),
                        None => Err(CoreError::Network("Google Drive isn't connected.".into())),
                    },
                };
                (*t, result.map_err(|e| e.to_string()))
            })
            .collect()
    }
}

fn finish_backups(
    ctx: &Rc<Ctx>,
    how: Run,
    hash: &str,
    results: Vec<(Target, Result<(), String>)>,
    previous_errors: Vec<Option<String>>,
) {
    set_busy(ctx, "");
    let at = now_string();
    let mut saved = Vec::new();
    let mut failed = Vec::new();
    let mut any_failed = false;
    for (i, (target, result)) in results.into_iter().enumerate() {
        let place = match target {
            Target::Folder => "the folder",
            Target::Drive => "Google Drive",
        };
        match result {
            Ok(()) => {
                let _ = ctx.with_conn(|c| backup_schedule::record_success(c, target, &at, hash));
                saved.push(place);
            }
            Err(e) => {
                any_failed = true;
                let _ = ctx.with_conn(|c| backup_schedule::record_failure(c, target, &e));
                // Tell the user once per new problem, not every retry.
                let new_problem = previous_errors.get(i).cloned().flatten().as_deref() != Some(&e);
                if how == Run::Now || new_problem {
                    failed.push(format!("{place}: {e}"));
                }
            }
        }
    }
    if !saved.is_empty() {
        let _ = ctx.with_conn(|c| set_setting(c, LAST_BACKUP_KEY, &at));
    }
    RETRY_AT.with(|r| r.set(any_failed.then(|| Instant::now() + RETRY_AFTER)));
    if !failed.is_empty() {
        ctx.toast("error", format!("Automatic backup failed. {}", failed.join(" ")));
    } else if how == Run::Now && !saved.is_empty() {
        ctx.success(format!("Backed up to {}.", saved.join(" and ")));
    }
    refresh(ctx);
    settings_ui::refresh(ctx);
}

// ----------------------------------------------------------- Google Drive --

/// How this build reaches Google.
enum Google {
    /// Desktop: browser sign-in with this OAuth client.
    Browser(OAuthClient),
    /// Android: the system hands out tokens.
    System(fn(bool, GoogleTokenDone)),
}

fn google(ctx: &Ctx) -> Option<Google> {
    if let Some(g) = &ctx.platform.google {
        return Some(Google::System(g.authorize));
    }
    if ctx.platform.mobile {
        return None;
    }
    OAuthClient::desktop().map(Google::Browser)
}

fn drive_connected(ctx: &Ctx) -> bool {
    let has = |key| ctx.with_conn(|c| get_setting(c, key)).ok().flatten().is_some();
    match google(ctx) {
        Some(Google::Browser(_)) => has(DRIVE_EMAIL) && has(DRIVE_REFRESH),
        Some(Google::System(_)) => has(DRIVE_EMAIL),
        None => false,
    }
}

/// Gets Drive access, then runs `work` with it (or with why there is none) on
/// a worker thread, and `done` with the outcome on the UI thread.
/// `interactive`: on Android the system may ask the user to confirm.
fn with_drive<T: Send + 'static>(
    ctx: &Rc<Ctx>,
    interactive: bool,
    work: impl FnOnce(app_core::Result<Drive>) -> T + Send + 'static,
    done: impl FnOnce(&Rc<Ctx>, T) + Send + 'static,
) {
    let run = move |token: app_core::Result<String>| {
        std::thread::spawn(move || {
            let result = work(token.map(|t| Drive::new(&t)));
            on_ui(move |ctx| done(ctx, result));
        });
    };
    match google(ctx) {
        None => run(Err(CoreError::Network("Google Drive isn't available here.".into()))),
        Some(Google::Browser(client)) => {
            let refresh = ctx.with_conn(|c| get_setting(c, DRIVE_REFRESH)).ok().flatten();
            std::thread::spawn(move || {
                let token = match refresh {
                    Some(rt) => google_auth::refresh(&client, &rt).map(|t| t.access_token),
                    None => Err(CoreError::Auth("Google Drive isn't connected.".into())),
                };
                run(token);
            });
        }
        Some(Google::System(authorize)) => authorize(
            interactive,
            Box::new(move |result| {
                run(result.map_err(|e| {
                    CoreError::Network(if e.trim().is_empty() {
                        "Google sign-in was cancelled.".into()
                    } else {
                        e
                    })
                }))
            }),
        ),
    }
}

fn connect(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    let s = ui.global::<BackupState>();
    if s.get_connecting() {
        return;
    }
    let cancel = Arc::new(AtomicBool::new(false));
    CONNECT_CANCEL.with(|c| *c.borrow_mut() = Some(cancel.clone()));
    match google(ctx) {
        None => ctx.toast("error", s.get_drive_unavailable_reason().to_string()),
        Some(Google::Browser(client)) => {
            let sign_in = match SignIn::start(&client) {
                Ok(s) => s,
                Err(e) => return ctx.fail(&e),
            };
            if let Err(e) = files::open_url(sign_in.url()) {
                return ctx.toast("error", format!("Couldn't open the browser: {e}"));
            }
            s.set_connecting(true);
            background(
                move || -> app_core::Result<(Option<String>, String)> {
                    let tokens = sign_in.finish(SIGN_IN_TIMEOUT, &cancel)?;
                    let email = Drive::new(&tokens.access_token).account_email()?;
                    Ok((tokens.refresh_token, email))
                },
                |ctx, result| match result {
                    Ok((Some(refresh), email)) => connected(ctx, &email, Some(&refresh)),
                    Ok((None, _)) => connect_failed(
                        ctx,
                        CoreError::Network(
                            "Google didn't allow offline access. Try connecting again.".into(),
                        ),
                    ),
                    Err(e) => connect_failed(ctx, e),
                },
            );
        }
        Some(Google::System(_)) => {
            s.set_connecting(true);
            with_drive(
                ctx,
                true,
                |drive| drive.and_then(|d| d.account_email()),
                move |ctx, result| {
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    match result {
                        Ok(email) => connected(ctx, &email, None),
                        Err(e) => connect_failed(ctx, e),
                    }
                },
            );
        }
    }
}

fn connected(ctx: &Rc<Ctx>, email: &str, refresh_token: Option<&str>) {
    ctx.ui().global::<BackupState>().set_connecting(false);
    let email = if email.is_empty() { "your Google account" } else { email };
    let saved = ctx.with_conn(|c| -> app_core::Result<()> {
        if let Some(rt) = refresh_token {
            set_setting(c, DRIVE_REFRESH, rt)?;
        }
        set_setting(c, DRIVE_EMAIL, email)
    });
    match saved {
        Ok(()) => ctx.success(format!("Google Drive connected: {email}")),
        Err(e) => ctx.fail(&e),
    }
    refresh(ctx);
}

fn connect_failed(ctx: &Rc<Ctx>, e: CoreError) {
    ctx.ui().global::<BackupState>().set_connecting(false);
    let cancelled = CONNECT_CANCEL
        .with(|c| c.borrow().as_ref().is_some_and(|f| f.load(Ordering::Relaxed)));
    if !cancelled && !e.to_string().contains("cancelled") {
        ctx.fail(&e);
    }
    refresh(ctx);
}

fn cancel_connect(ctx: &Ctx) {
    CONNECT_CANCEL.with(|c| {
        if let Some(flag) = c.borrow().as_ref() {
            flag.store(true, Ordering::Relaxed);
        }
    });
    ctx.ui().global::<BackupState>().set_connecting(false);
}

fn disconnect(ctx: &Rc<Ctx>) {
    ctx.confirm(
        "Disconnect Google Drive?",
        "Backups already on Google Drive stay there, and you can still open them from the Drive website. Automatic uploads stop.",
        "Disconnect",
        true,
        |ctx| {
            // Withdraw the app's access at Google too (best effort).
            match google(ctx) {
                Some(Google::Browser(client)) => {
                    if let Some(rt) = ctx.with_conn(|c| get_setting(c, DRIVE_REFRESH)).ok().flatten()
                    {
                        std::thread::spawn(move || {
                            let _ = google_auth::revoke(&client, &rt);
                        });
                    }
                }
                Some(Google::System(_)) => {
                    with_drive(
                        ctx,
                        false,
                        |d| d.and_then(|d| d.revoke()),
                        |ctx, _| {
                            if let Some(g) = &ctx.platform.google {
                                (g.forget)();
                            }
                        },
                    );
                }
                None => {}
            }
            let result = ctx.with_conn(|c| -> app_core::Result<()> {
                c.execute(
                    "DELETE FROM settings WHERE key IN (?1, ?2)",
                    [DRIVE_EMAIL, DRIVE_REFRESH],
                )?;
                let mut s = backup_schedule::load(c)?;
                s.to_drive = false;
                backup_schedule::save(c, &s)
            });
            match result {
                Ok(()) => ctx.success("Google Drive disconnected."),
                Err(e) => ctx.fail(&e),
            }
            refresh(ctx);
        },
    );
}

/// Uploads a backup now, named as one saved by hand (never pruned).
fn drive_backup_now(ctx: &Rc<Ctx>) {
    if is_busy(ctx) {
        return;
    }
    let Some(key) = ctx.with_conn(backup_crypto::get_key).ok().flatten() else {
        return ctx.toast(
            "info",
            "Set a backup password first: only encrypted backups are uploaded.",
        );
    };
    let snapshot = match ctx.with_conn(|c| Snapshot::take(c, &work_dir(ctx))) {
        Ok(s) => s,
        Err(e) => return ctx.fail(&e),
    };
    let name = format!(
        "OpenBill-backup-{}.{FILE_EXTENSION}",
        Local::now().format("%Y-%m-%d_%H%M%S")
    );
    set_busy(ctx, "Uploading to Google Drive…");
    with_drive(
        ctx,
        true,
        move |drive| -> app_core::Result<String> {
            let d = drive?;
            let bytes = snapshot.seal(Some(&key))?;
            let folder = d.backup_folder()?;
            d.upload(&folder, &name, &bytes)?;
            Ok(name)
        },
        |ctx, result| {
            set_busy(ctx, "");
            match result {
                Ok(name) => {
                    let _ = ctx.with_conn(|c| set_setting(c, LAST_BACKUP_KEY, &now_string()));
                    ctx.success(format!("Uploaded {name} to Google Drive."));
                    settings_ui::refresh(ctx);
                }
                Err(e) => ctx.fail(&e),
            }
        },
    );
}

fn drive_restore(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    let s = ui.global::<BackupState>();
    DRIVE_LIST.with(|l| l.borrow_mut().clear());
    s.set_drive_backups(ModelRc::default());
    s.set_drive_list_loading(true);
    s.set_drive_list_visible(true);
    with_drive(
        ctx,
        true,
        |drive| -> app_core::Result<Vec<DriveFile>> {
            let d = drive?;
            let folder = d.backup_folder()?;
            d.list_backups(&folder)
        },
        |ctx, result| {
            let ui = ctx.ui();
            let s = ui.global::<BackupState>();
            if !s.get_drive_list_visible() {
                return; // closed meanwhile
            }
            s.set_drive_list_loading(false);
            match result {
                Ok(list) => {
                    let rows: Vec<DriveBackupRow> = list
                        .iter()
                        .map(|f| DriveBackupRow {
                            name: f.name.clone().into(),
                            detail: drive_detail(f).into(),
                        })
                        .collect();
                    DRIVE_LIST.with(|l| *l.borrow_mut() = list);
                    s.set_drive_backups(ModelRc::new(VecModel::from(rows)));
                }
                Err(e) => {
                    s.set_drive_list_visible(false);
                    ctx.fail(&e);
                }
            }
        },
    );
}

fn close_drive_list(ctx: &Ctx) {
    let ui = ctx.ui();
    let s = ui.global::<BackupState>();
    s.set_drive_list_visible(false);
    s.set_drive_list_loading(false);
}

fn drive_restore_pick(ctx: &Rc<Ctx>, index: i32) {
    let Some(file) = DRIVE_LIST.with(|l| l.borrow().get(index.max(0) as usize).cloned()) else {
        return;
    };
    close_drive_list(ctx);
    let dest = work_dir(ctx).join("drive-download.obbackup");
    set_busy(ctx, "Downloading the backup from Google Drive…");
    with_drive(
        ctx,
        true,
        move |drive| -> app_core::Result<PathBuf> {
            let bytes = drive?.download(&file.id)?;
            std::fs::create_dir_all(dest.parent().unwrap_or(Path::new(".")))?;
            backup_service::write_atomic(&dest, &bytes)?;
            Ok(dest)
        },
        |ctx, result| {
            set_busy(ctx, "");
            match result {
                Ok(path) => begin_restore(ctx, path),
                Err(e) => ctx.fail(&e),
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, TIME_FORMAT).unwrap()
    }

    #[test]
    fn status_shows_last_and_next_backup() {
        let st = TargetState {
            last_run: Some("2026-12-07 09:00:00".into()),
            ..Default::default()
        };
        let (text, failed) = status_text(Frequency::Daily, &st, at("2026-12-07 10:00:00"));
        assert_eq!(text, "Last backup 7 Dec 2026, 09:00. Next: 8 Dec 2026, 09:00.");
        assert!(!failed);
        let (text, _) = status_text(Frequency::Hourly, &st, at("2026-12-07 12:00:00"));
        assert!(text.ends_with("Next: soon."), "{text}");
    }

    #[test]
    fn status_shows_failures_first() {
        let st = TargetState {
            last_run: Some("2026-12-07 09:00:00".into()),
            last_error: Some("Couldn't reach Google.".into()),
            ..Default::default()
        };
        let (text, failed) = status_text(Frequency::Daily, &st, at("2026-12-07 10:00:00"));
        assert_eq!(text, "Last attempt failed: Couldn't reach Google.");
        assert!(failed);
        let (text, _) = status_text(Frequency::Daily, &TargetState::default(), at("2026-12-07 10:00:00"));
        assert!(text.starts_with("No automatic backup yet"), "{text}");
    }

    #[test]
    fn folder_job_writes_encrypted_backup_and_prunes_old_ones() {
        let dir = std::env::temp_dir().join(format!("ob-job-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = app_core::App::open(&dir.join("data")).unwrap();
        let key = backup_crypto::set_password(app.conn(), "correct horse", "correct horse").unwrap();
        let out = dir.join("auto");
        std::fs::create_dir_all(&out).unwrap();
        for old in ["2026-01-01 10:00:00", "2026-01-02 10:00:00"] {
            std::fs::write(out.join(backup_schedule::auto_file_name(at(old))), b"old").unwrap();
        }
        std::fs::write(out.join("OpenBill-backup-2026-01-01.obbackup"), b"manual").unwrap();

        let job = BackupJob {
            snapshot: Snapshot::take(app.conn(), &dir.join("work")).unwrap(),
            key: Some(key),
            targets: vec![Target::Folder, Target::Drive],
            folder: out.clone(),
            keep: 2,
            name: backup_schedule::auto_file_name(at("2026-12-07 09:00:00")),
        };
        let results = job.run(None);
        assert_eq!(results[0], (Target::Folder, Ok(())));
        assert!(results[1].1.as_ref().unwrap_err().contains("isn't connected"));

        let new = out.join(backup_schedule::auto_file_name(at("2026-12-07 09:00:00")));
        let kind = backup_service::read_kind(&new).unwrap();
        assert!(matches!(kind, BackupKind::Encrypted { .. }), "{kind:?}");
        assert!(!out.join(backup_schedule::auto_file_name(at("2026-01-01 10:00:00"))).exists());
        assert!(out.join(backup_schedule::auto_file_name(at("2026-01-02 10:00:00"))).exists());
        assert!(out.join("OpenBill-backup-2026-01-01.obbackup").exists(), "manual backups stay");
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn drive_rows_say_when_how_big_and_what_kind() {
        let f = DriveFile {
            id: "1".into(),
            name: "OpenBill-auto-2026-12-07_090000.obbackup".into(),
            size: 3 << 20,
            created_time: "garbage".into(),
        };
        assert_eq!(drive_detail(&f), "garbage · 3.0 MB · automatic");
        assert_eq!(nice_time("2026-12-07 09:05:00"), "7 Dec 2026, 09:05");
    }
}
