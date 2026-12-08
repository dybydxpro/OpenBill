use app_core::CoreError;
use app_core::libraries::{BackupRotation, Clock, DriveClient, GoogleSignIn};
use app_core::models::{
    BackupKey, BackupKind, BackupManifest, BackupTarget, DriveFile, Frequency, Schedule,
};
use app_core::services::{BackupKeyService, BackupScheduleService, BackupService, SettingService};
use chrono::Local;
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::libraries::{BackgroundTask, ViewMapper};
use crate::middlewares::SessionGuard;
use crate::models::{BackupRun, Ctx, GoogleSignInMode};
use crate::services::{BackupJob, DriveService, FileService};
use crate::viewmodels::{AuthViewModel, SettingsViewModel};
use crate::{Api, BackupState, DriveBackupRow};

const BACKUP_FOLDER_KEY: &str = "device.backup.folder";
const WORK_DIR: &str = ".backup-work";
const CHECK_EVERY: Duration = Duration::from_secs(60);
const FIRST_CHECK: Duration = Duration::from_secs(8);
const RETRY_AFTER: Duration = Duration::from_secs(15 * 60);
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(5 * 60);

thread_local! {
    static TIMER: Timer = Timer::default();
    static RETRY_AT: Cell<Option<Instant>> = const { Cell::new(None) };
    static CONNECT_CANCEL: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
    static DRIVE_LIST: RefCell<Vec<DriveFile>> = const { RefCell::new(Vec::new()) };
    static PENDING_UNLOCK: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

pub(crate) struct BackupViewModel;

impl BackupViewModel {
    pub(crate) const LAST_BACKUP_KEY: &'static str = "device.backup.last";

    pub(crate) fn init(ctx: &Rc<Ctx>) {
        BackgroundTask::attach(ctx);
        let _ = std::fs::remove_dir_all(Self::work_dir(ctx));

        let ui = ctx.ui();
        let api = ui.global::<Api>();
        let c = ctx.clone();
        api.on_create_backup(move || Self::create_backup(&c));
        let c = ctx.clone();
        api.on_restore_backup(move || Self::restore_from_file(&c));
        let c = ctx.clone();
        api.on_backup_password_edit(move |open| Self::edit_password(&c, open));
        let c = ctx.clone();
        api.on_backup_password_save(move || Self::save_password(&c));
        let c = ctx.clone();
        api.on_schedule_frequency(move |key| {
            Self::update_schedule(&c, |s| s.frequency = Frequency::from_key(&key));
            Self::check_soon(&c);
        });
        let c = ctx.clone();
        api.on_schedule_to_folder(move |on| Self::schedule_to_folder(&c, on));
        let c = ctx.clone();
        api.on_schedule_choose_folder(move || Self::choose_schedule_folder(&c));
        let c = ctx.clone();
        api.on_schedule_to_drive(move |on| Self::schedule_to_drive(&c, on));
        let c = ctx.clone();
        api.on_schedule_keep(move |n| Self::update_schedule(&c, |s| s.keep = n.max(1) as u32));
        let c = ctx.clone();
        api.on_schedule_run_now(move || Self::run_backups(&c, BackupRun::Now));
        let c = ctx.clone();
        api.on_drive_connect(move || Self::connect(&c));
        let c = ctx.clone();
        api.on_drive_cancel_connect(move || Self::cancel_connect(&c));
        let c = ctx.clone();
        api.on_drive_disconnect(move || Self::disconnect(&c));
        let c = ctx.clone();
        api.on_drive_backup_now(move || Self::drive_backup_now(&c));
        let c = ctx.clone();
        api.on_drive_restore(move || Self::drive_restore(&c));
        let c = ctx.clone();
        api.on_drive_restore_pick(move |i| Self::drive_restore_pick(&c, i));
        let c = ctx.clone();
        api.on_drive_list_close(move || Self::close_drive_list(&c));
        let c = ctx.clone();
        api.on_backup_unlock(move || Self::unlock(&c));
        let c = ctx.clone();
        api.on_backup_unlock_cancel(move || Self::cancel_unlock(&c));

        Self::refresh(ctx);
        Self::start_schedule(ctx);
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

    pub(crate) fn refresh(ctx: &Ctx) {
        let ui = ctx.ui();
        let s = ui.global::<BackupState>();
        let key = ctx
            .with_conn(|c| BackupKeyService::new(c).get_key())
            .ok()
            .flatten();
        s.set_has_password(key.is_some());
        s.set_password_info(
            key.map(|k| {
                format!(
                    "Set on {}. Every backup is encrypted with it.",
                    ViewMapper::nice_time(&k.created_at)
                )
            })
            .unwrap_or_default()
            .into(),
        );

        let sched = ctx
            .with_conn(|c| BackupScheduleService::new(c).load())
            .unwrap_or_default();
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
                .with_conn(|c| BackupScheduleService::new(c).target_state(target))
                .unwrap_or_default();
            ViewMapper::backup_status_text(sched.frequency, &st, now)
        };
        let (folder_line, folder_failed) = if sched.to_folder && sched.folder.trim().is_empty() {
            ("Choose a folder first.".to_string(), true)
        } else {
            line(BackupTarget::Folder, sched.to_folder)
        };
        s.set_folder_status(folder_line.into());
        s.set_folder_failed(folder_failed);
        let (drive_line, drive_failed) = line(BackupTarget::Drive, sched.to_drive);
        s.set_drive_status(drive_line.into());
        s.set_drive_failed(drive_failed);

        let google = DriveService::access(ctx);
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
        s.set_drive_connected(google.is_some() && DriveService::is_connected(ctx));
        s.set_drive_account(
            ctx.with_conn(|c| SettingService::new(c).get(DriveService::EMAIL_KEY))
                .ok()
                .flatten()
                .unwrap_or_default()
                .into(),
        );
    }

    fn create_backup(ctx: &Rc<Ctx>) {
        let name = format!(
            "OpenBill-backup-{}.{}",
            Local::now().format("%Y-%m-%d"),
            BackupService::FILE_EXTENSION
        );
        let last_folder = ctx
            .with_conn(|c| SettingService::new(c).get(BACKUP_FOLDER_KEY))
            .ok()
            .flatten()
            .map(PathBuf::from);
        FileService::choose_save(
            ctx,
            "Save backup",
            &name,
            ("OpenBill backup", &[BackupService::FILE_EXTENSION]),
            last_folder.as_deref(),
            Self::write_backup,
        );
    }

    fn write_backup(ctx: &Rc<Ctx>, path: PathBuf) {
        if let Some(folder) = path.parent() {
            let _ = ctx.with_conn(|c| {
                SettingService::new(c).set(BACKUP_FOLDER_KEY, &folder.display().to_string())
            });
        }
        let encrypted = ctx
            .with_conn(|c| BackupKeyService::new(c).get_key())
            .is_ok_and(|k| k.is_some());
        match ctx.with_conn(|c| BackupService::new(c).create_backup(&path)) {
            Ok(m) => {
                let _ = ctx.with_conn(|c| {
                    SettingService::new(c).set(Self::LAST_BACKUP_KEY, &Clock::now_string())
                });
                ctx.success(format!(
                    "{} saved to {}: {} orders, {} invoices, {} customers, {} items",
                    if encrypted {
                        "Encrypted backup"
                    } else {
                        "Backup"
                    },
                    FileService::saved_label(ctx, &path),
                    m.orders,
                    m.invoices,
                    m.customers,
                    m.items
                ));
                SettingsViewModel::refresh(ctx);
            }
            Err(e) => ctx.fail(&e),
        }
    }

    fn restore_from_file(ctx: &Rc<Ctx>) {
        FileService::pick(
            ctx,
            "Restore backup",
            ("OpenBill backup", &[BackupService::FILE_EXTENSION]),
            Self::begin_restore,
        );
    }

    fn begin_restore(ctx: &Rc<Ctx>, path: PathBuf) {
        match BackupService::read_kind(&path) {
            Err(e) => ctx.fail(&e),
            Ok(BackupKind::Plain(manifest)) => Self::confirm_restore(ctx, manifest, path),
            Ok(BackupKind::Encrypted { created_at }) => {
                PENDING_UNLOCK.with(|p| *p.borrow_mut() = Some(path));
                let ui = ctx.ui();
                let s = ui.global::<BackupState>();
                s.set_unlock_info(
                format!(
                    "This backup from {} is encrypted. Enter the backup password that was set when it was made.",
                    ViewMapper::nice_time(&created_at)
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
        let out = Self::work_dir(ctx).join("restore-decrypted.obbackup");
        s.set_unlock_working(true);
        s.set_unlock_error(SharedString::new());
        BackgroundTask::run(
            move || {
                std::fs::create_dir_all(out.parent().unwrap_or(Path::new(".")))?;
                BackupService::decrypt_backup(&path, &password, &out).map(|m| (m, out))
            },
            |ctx, result| {
                let ui = ctx.ui();
                let s = ui.global::<BackupState>();
                s.set_unlock_working(false);
                if !s.get_unlock_visible() {
                    return;
                }
                match result {
                    Ok((manifest, plain)) => {
                        s.set_unlock_visible(false);
                        s.set_unlock_password(SharedString::new());
                        PENDING_UNLOCK.with(|p| p.borrow_mut().take());
                        Self::confirm_restore(ctx, manifest, plain);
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
            ViewMapper::nice_time(&manifest.created_at),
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
                let result = BackupService::restore(&mut c.db.borrow_mut(), &path);
                if path.starts_with(Self::work_dir(c)) {
                    let _ = std::fs::remove_file(&path);
                }
                match result {
                    Ok(_) => {
                        SettingsViewModel::load_theme(c);
                        Self::refresh(c);
                        AuthViewModel::lock(c);
                        c.success("Backup restored. Sign in with the backup's PIN.");
                    }
                    Err(e) => c.fail(&e),
                }
            },
        );
    }

    pub(crate) fn close_dialog(ctx: &Rc<Ctx>) -> bool {
        let ui = ctx.ui();
        let s = ui.global::<BackupState>();
        if s.get_unlock_visible() {
            Self::cancel_unlock(ctx);
            return true;
        }
        if s.get_drive_list_visible() {
            Self::close_drive_list(ctx);
            return true;
        }
        false
    }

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
        BackgroundTask::run(
            move || BackupKeyService::new_key(&password, &confirm),
            |ctx, key: app_core::Result<BackupKey>| {
                let ui = ctx.ui();
                let s = ui.global::<BackupState>();
                s.set_password_saving(false);
                match key.and_then(|k| ctx.with_conn(|c| BackupKeyService::new(c).store_key(&k))) {
                    Ok(()) => {
                        Self::edit_password(ctx, false);
                        Self::refresh(ctx);
                        ctx.success("Backup password saved. New backups are encrypted with it.");
                    }
                    Err(e) => s.set_password_error(e.to_string().into()),
                }
            },
        );
    }

    fn update_schedule(ctx: &Ctx, change: impl FnOnce(&mut Schedule)) {
        let result = ctx.with_conn(|c| {
            let mut s = BackupScheduleService::new(c).load()?;
            change(&mut s);
            BackupScheduleService::new(c).save(&s)
        });
        if let Err(e) = result {
            ctx.fail(&e);
        }
        Self::refresh(ctx);
    }

    fn schedule_to_folder(ctx: &Rc<Ctx>, on: bool) {
        let has_folder = ctx
            .with_conn(|c| BackupScheduleService::new(c).load())
            .is_ok_and(|s| !s.folder.trim().is_empty());
        if on && !has_folder {
            Self::refresh(ctx);
            Self::choose_schedule_folder(ctx);
            return;
        }
        Self::update_schedule(ctx, |s| s.to_folder = on);
        Self::check_soon(ctx);
    }

    fn choose_schedule_folder(ctx: &Rc<Ctx>) {
        let start = ctx
            .with_conn(|c| BackupScheduleService::new(c).load())
            .ok()
            .map(|s| PathBuf::from(s.folder))
            .filter(|p| !p.as_os_str().is_empty());
        FileService::choose_folder(
            ctx,
            "Folder for automatic backups",
            start.as_deref(),
            |ctx, dir| {
                Self::update_schedule(ctx, |s| {
                    s.folder = dir.display().to_string();
                    s.to_folder = true;
                });
                Self::check_soon(ctx);
            },
        );
    }

    fn schedule_to_drive(ctx: &Rc<Ctx>, on: bool) {
        if on {
            let problem = if !DriveService::is_connected(ctx) {
                Some("Connect Google Drive first.")
            } else if !ctx
                .with_conn(|c| BackupKeyService::new(c).get_key())
                .is_ok_and(|k| k.is_some())
            {
                Some("Set a backup password first: only encrypted backups are uploaded.")
            } else {
                None
            };
            if let Some(p) = problem {
                Self::refresh(ctx);
                ctx.toast("info", p);
                return;
            }
        }
        Self::update_schedule(ctx, |s| s.to_drive = on);
        Self::check_soon(ctx);
    }

    fn start_schedule(ctx: &Rc<Ctx>) {
        let c = ctx.clone();
        TIMER.with(|t| {
            t.start(TimerMode::Repeated, CHECK_EVERY, move || {
                Self::run_backups(&c, BackupRun::Scheduled)
            })
        });
        let c = ctx.clone();
        Timer::single_shot(FIRST_CHECK, move || {
            Self::run_backups(&c, BackupRun::Scheduled)
        });
    }

    fn check_soon(ctx: &Rc<Ctx>) {
        RETRY_AT.with(|r| r.set(None));
        let c = ctx.clone();
        Timer::single_shot(Duration::from_secs(2), move || {
            Self::run_backups(&c, BackupRun::Scheduled)
        });
    }

    fn run_backups(ctx: &Rc<Ctx>, how: BackupRun) {
        if Self::is_busy(ctx) {
            if how == BackupRun::Now {
                ctx.toast("info", "A backup is already running.");
            }
            return;
        }
        if !SessionGuard::has_pin(ctx) {
            return;
        }
        if how == BackupRun::Scheduled
            && RETRY_AT
                .with(|r| r.get())
                .is_some_and(|t| Instant::now() < t)
        {
            return;
        }
        let now = Local::now().naive_local();
        let Ok(sched) = ctx.with_conn(|c| BackupScheduleService::new(c).load()) else {
            return;
        };
        let mut targets = match how {
            BackupRun::Scheduled => ctx
                .with_conn(|c| BackupScheduleService::new(c).due_targets(now))
                .unwrap_or_default(),
            BackupRun::Now => [
                (
                    BackupTarget::Folder,
                    sched.to_folder && !sched.folder.trim().is_empty(),
                ),
                (BackupTarget::Drive, sched.to_drive),
            ]
            .into_iter()
            .filter_map(|(t, on)| on.then_some(t))
            .collect(),
        };
        if targets.is_empty() {
            if how == BackupRun::Now {
                ctx.toast(
                    "info",
                    "Turn on a folder or Google Drive for automatic backups first.",
                );
            }
            return;
        }

        let key = ctx
            .with_conn(|c| BackupKeyService::new(c).get_key())
            .ok()
            .flatten();
        if targets.contains(&BackupTarget::Drive) {
            let problem = if key.is_none() {
                Some("Set a backup password: only encrypted backups are uploaded.")
            } else if !DriveService::is_connected(ctx) {
                Some("Google Drive isn't connected. Connect it again.")
            } else {
                None
            };
            if let Some(p) = problem {
                let _ = ctx.with_conn(|c| {
                    BackupScheduleService::new(c).record_failure(BackupTarget::Drive, p)
                });
                targets.retain(|t| *t != BackupTarget::Drive);
            }
        }
        if targets.is_empty() {
            Self::refresh(ctx);
            return;
        }

        let snapshot = match ctx.with_conn(|c| BackupService::new(c).snapshot(&Self::work_dir(ctx)))
        {
            Ok(s) => s,
            Err(e) => {
                for t in &targets {
                    let _ = ctx.with_conn(|c| {
                        BackupScheduleService::new(c).record_failure(*t, &e.to_string())
                    });
                }
                Self::refresh(ctx);
                return ctx.fail(&e);
            }
        };
        let hash = snapshot.content_hash.clone();
        if how == BackupRun::Scheduled {
            let at = Clock::now_string();
            targets.retain(|t| {
                let same = ctx
                    .with_conn(|c| BackupScheduleService::new(c).target_state(*t))
                    .is_ok_and(|st| st.last_hash.as_deref() == Some(hash.as_str()));
                if same {
                    let _ = ctx.with_conn(|c| {
                        BackupScheduleService::new(c).record_success(*t, &at, &hash)
                    });
                }
                !same
            });
            if targets.is_empty() {
                Self::refresh(ctx);
                return;
            }
        }

        let job = BackupJob {
            snapshot,
            key,
            targets: targets.clone(),
            folder: PathBuf::from(&sched.folder),
            keep: sched.keep,
            name: BackupRotation::auto_file_name(now),
        };
        let previous_errors: Vec<Option<String>> = targets
            .iter()
            .map(|t| {
                ctx.with_conn(|c| BackupScheduleService::new(c).target_state(*t))
                    .ok()
                    .and_then(|s| s.last_error)
            })
            .collect();
        Self::set_busy(ctx, "Backing up…");
        let done = move |ctx: &Rc<Ctx>, results: Vec<(BackupTarget, Result<(), String>)>| {
            Self::finish_backups(ctx, how, &hash, results, previous_errors)
        };
        if targets.contains(&BackupTarget::Drive) {
            DriveService::with_drive(
                ctx,
                how == BackupRun::Now,
                move |drive| job.run(Some(drive)),
                done,
            );
        } else {
            BackgroundTask::run(move || job.run(None), done);
        }
    }

    fn finish_backups(
        ctx: &Rc<Ctx>,
        how: BackupRun,
        hash: &str,
        results: Vec<(BackupTarget, Result<(), String>)>,
        previous_errors: Vec<Option<String>>,
    ) {
        Self::set_busy(ctx, "");
        let at = Clock::now_string();
        let mut saved = Vec::new();
        let mut failed = Vec::new();
        let mut any_failed = false;
        for (i, (target, result)) in results.into_iter().enumerate() {
            let place = match target {
                BackupTarget::Folder => "the folder",
                BackupTarget::Drive => "Google Drive",
            };
            match result {
                Ok(()) => {
                    let _ = ctx.with_conn(|c| {
                        BackupScheduleService::new(c).record_success(target, &at, hash)
                    });
                    saved.push(place);
                }
                Err(e) => {
                    any_failed = true;
                    let _ =
                        ctx.with_conn(|c| BackupScheduleService::new(c).record_failure(target, &e));
                    let new_problem =
                        previous_errors.get(i).cloned().flatten().as_deref() != Some(&e);
                    if how == BackupRun::Now || new_problem {
                        failed.push(format!("{place}: {e}"));
                    }
                }
            }
        }
        if !saved.is_empty() {
            let _ = ctx.with_conn(|c| SettingService::new(c).set(Self::LAST_BACKUP_KEY, &at));
        }
        RETRY_AT.with(|r| r.set(any_failed.then(|| Instant::now() + RETRY_AFTER)));
        if !failed.is_empty() {
            ctx.toast(
                "error",
                format!("Automatic backup failed. {}", failed.join(" ")),
            );
        } else if how == BackupRun::Now && !saved.is_empty() {
            ctx.success(format!("Backed up to {}.", saved.join(" and ")));
        }
        Self::refresh(ctx);
        SettingsViewModel::refresh(ctx);
    }

    fn connect(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let s = ui.global::<BackupState>();
        if s.get_connecting() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        CONNECT_CANCEL.with(|c| *c.borrow_mut() = Some(cancel.clone()));
        match DriveService::access(ctx) {
            None => ctx.toast("error", s.get_drive_unavailable_reason().to_string()),
            Some(GoogleSignInMode::Browser(client)) => {
                let sign_in = match GoogleSignIn::start(&client) {
                    Ok(s) => s,
                    Err(e) => return ctx.fail(&e),
                };
                if let Err(e) = FileService::open_url(sign_in.url()) {
                    return ctx.toast("error", format!("Couldn't open the browser: {e}"));
                }
                s.set_connecting(true);
                BackgroundTask::run(
                    move || -> app_core::Result<(Option<String>, String)> {
                        let tokens = sign_in.finish(SIGN_IN_TIMEOUT, &cancel)?;
                        let email = DriveClient::new(&tokens.access_token).account_email()?;
                        Ok((tokens.refresh_token, email))
                    },
                    |ctx, result| match result {
                        Ok((Some(refresh), email)) => Self::connected(ctx, &email, Some(&refresh)),
                        Ok((None, _)) => Self::connect_failed(
                            ctx,
                            CoreError::Network(
                                "Google didn't allow offline access. Try connecting again.".into(),
                            ),
                        ),
                        Err(e) => Self::connect_failed(ctx, e),
                    },
                );
            }
            Some(GoogleSignInMode::System(_)) => {
                s.set_connecting(true);
                DriveService::with_drive(
                    ctx,
                    true,
                    |drive| drive.and_then(|d| d.account_email()),
                    move |ctx, result| {
                        if cancel.load(Ordering::Relaxed) {
                            return;
                        }
                        match result {
                            Ok(email) => Self::connected(ctx, &email, None),
                            Err(e) => Self::connect_failed(ctx, e),
                        }
                    },
                );
            }
        }
    }

    fn connected(ctx: &Rc<Ctx>, email: &str, refresh_token: Option<&str>) {
        ctx.ui().global::<BackupState>().set_connecting(false);
        let email = if email.is_empty() {
            "your Google account"
        } else {
            email
        };
        let saved = ctx.with_conn(|c| -> app_core::Result<()> {
            if let Some(rt) = refresh_token {
                SettingService::new(c).set(DriveService::REFRESH_KEY, rt)?;
            }
            SettingService::new(c).set(DriveService::EMAIL_KEY, email)
        });
        match saved {
            Ok(()) => ctx.success(format!("Google Drive connected: {email}")),
            Err(e) => ctx.fail(&e),
        }
        Self::refresh(ctx);
    }

    fn connect_failed(ctx: &Rc<Ctx>, e: CoreError) {
        ctx.ui().global::<BackupState>().set_connecting(false);
        let cancelled = CONNECT_CANCEL.with(|c| {
            c.borrow()
                .as_ref()
                .is_some_and(|f| f.load(Ordering::Relaxed))
        });
        if !cancelled && !e.to_string().contains("cancelled") {
            ctx.fail(&e);
        }
        Self::refresh(ctx);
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
            match DriveService::access(ctx) {
                Some(GoogleSignInMode::Browser(client)) => {
                    if let Some(rt) = ctx.with_conn(|c| SettingService::new(c).get(DriveService::REFRESH_KEY)).ok().flatten()
                    {
                        std::thread::spawn(move || {
                            let _ = client.revoke(&rt);
                        });
                    }
                }
                Some(GoogleSignInMode::System(_)) => {
                    DriveService::with_drive(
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
                let settings = SettingService::new(c);
                settings.remove(DriveService::EMAIL_KEY)?;
                settings.remove(DriveService::REFRESH_KEY)?;
                let schedules = BackupScheduleService::new(c);
                let mut s = schedules.load()?;
                s.to_drive = false;
                schedules.save(&s)
            });
            match result {
                Ok(()) => ctx.success("Google Drive disconnected."),
                Err(e) => ctx.fail(&e),
            }
            Self::refresh(ctx);
        },
    );
    }

    fn drive_backup_now(ctx: &Rc<Ctx>) {
        if Self::is_busy(ctx) {
            return;
        }
        let Some(key) = ctx
            .with_conn(|c| BackupKeyService::new(c).get_key())
            .ok()
            .flatten()
        else {
            return ctx.toast(
                "info",
                "Set a backup password first: only encrypted backups are uploaded.",
            );
        };
        let snapshot = match ctx.with_conn(|c| BackupService::new(c).snapshot(&Self::work_dir(ctx)))
        {
            Ok(s) => s,
            Err(e) => return ctx.fail(&e),
        };
        let name = format!(
            "OpenBill-backup-{}.{}",
            Local::now().format("%Y-%m-%d_%H%M%S"),
            BackupService::FILE_EXTENSION
        );
        Self::set_busy(ctx, "Uploading to Google Drive…");
        DriveService::with_drive(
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
                Self::set_busy(ctx, "");
                match result {
                    Ok(name) => {
                        let _ = ctx.with_conn(|c| {
                            SettingService::new(c).set(Self::LAST_BACKUP_KEY, &Clock::now_string())
                        });
                        ctx.success(format!("Uploaded {name} to Google Drive."));
                        SettingsViewModel::refresh(ctx);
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
        DriveService::with_drive(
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
                    return;
                }
                s.set_drive_list_loading(false);
                match result {
                    Ok(list) => {
                        let rows: Vec<DriveBackupRow> = list
                            .iter()
                            .map(|f| DriveBackupRow {
                                name: f.name.clone().into(),
                                detail: ViewMapper::drive_detail(f).into(),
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
        Self::close_drive_list(ctx);
        let dest = Self::work_dir(ctx).join("drive-download.obbackup");
        Self::set_busy(ctx, "Downloading the backup from Google Drive…");
        DriveService::with_drive(
            ctx,
            true,
            move |drive| -> app_core::Result<PathBuf> {
                let bytes = drive?.download(&file.id)?;
                std::fs::create_dir_all(dest.parent().unwrap_or(Path::new(".")))?;
                BackupService::write_atomic(&dest, &bytes)?;
                Ok(dest)
            },
            |ctx, result| {
                Self::set_busy(ctx, "");
                match result {
                    Ok(path) => Self::begin_restore(ctx, path),
                    Err(e) => ctx.fail(&e),
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::models::BackupTargetState;
    use chrono::NaiveDateTime;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, ViewMapper::TIME_FORMAT).unwrap()
    }

    #[test]
    fn status_shows_last_and_next_backup() {
        let st = BackupTargetState {
            last_run: Some("2026-12-07 09:00:00".into()),
            ..Default::default()
        };
        let (text, failed) =
            ViewMapper::backup_status_text(Frequency::Daily, &st, at("2026-12-07 10:00:00"));
        assert_eq!(
            text,
            "Last backup 7 Dec 2026, 09:00. Next: 8 Dec 2026, 09:00."
        );
        assert!(!failed);
        let (text, _) =
            ViewMapper::backup_status_text(Frequency::Hourly, &st, at("2026-12-07 12:00:00"));
        assert!(text.ends_with("Next: soon."), "{text}");
    }

    #[test]
    fn status_shows_failures_first() {
        let st = BackupTargetState {
            last_run: Some("2026-12-07 09:00:00".into()),
            last_error: Some("Couldn't reach Google.".into()),
            ..Default::default()
        };
        let (text, failed) =
            ViewMapper::backup_status_text(Frequency::Daily, &st, at("2026-12-07 10:00:00"));
        assert_eq!(text, "Last attempt failed: Couldn't reach Google.");
        assert!(failed);
        let (text, _) = ViewMapper::backup_status_text(
            Frequency::Daily,
            &BackupTargetState::default(),
            at("2026-12-07 10:00:00"),
        );
        assert!(text.starts_with("No automatic backup yet"), "{text}");
    }

    #[test]
    fn folder_job_writes_encrypted_backup_and_prunes_old_ones() {
        let dir = std::env::temp_dir().join(format!("ob-job-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = app_core::DbContext::open(&dir.join("data")).unwrap();
        let key = BackupKeyService::new(app.conn())
            .set_password("correct horse", "correct horse")
            .unwrap();
        let out = dir.join("auto");
        std::fs::create_dir_all(&out).unwrap();
        for old in ["2026-01-01 10:00:00", "2026-01-02 10:00:00"] {
            std::fs::write(out.join(BackupRotation::auto_file_name(at(old))), b"old").unwrap();
        }
        std::fs::write(out.join("OpenBill-backup-2026-01-01.obbackup"), b"manual").unwrap();

        let job = BackupJob {
            snapshot: BackupService::new(app.conn())
                .snapshot(&dir.join("work"))
                .unwrap(),
            key: Some(key),
            targets: vec![BackupTarget::Folder, BackupTarget::Drive],
            folder: out.clone(),
            keep: 2,
            name: BackupRotation::auto_file_name(at("2026-12-07 09:00:00")),
        };
        let results = job.run(None);
        assert_eq!(results[0], (BackupTarget::Folder, Ok(())));
        assert!(
            results[1]
                .1
                .as_ref()
                .unwrap_err()
                .contains("isn't connected")
        );

        let new = out.join(BackupRotation::auto_file_name(at("2026-12-07 09:00:00")));
        let kind = BackupService::read_kind(&new).unwrap();
        assert!(matches!(kind, BackupKind::Encrypted { .. }), "{kind:?}");
        assert!(
            !out.join(BackupRotation::auto_file_name(at("2026-01-01 10:00:00")))
                .exists()
        );
        assert!(
            out.join(BackupRotation::auto_file_name(at("2026-01-02 10:00:00")))
                .exists()
        );
        assert!(
            out.join("OpenBill-backup-2026-01-01.obbackup").exists(),
            "manual backups stay"
        );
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
        assert_eq!(ViewMapper::drive_detail(&f), "garbage · 3.0 MB · automatic");
        assert_eq!(
            ViewMapper::nice_time("2026-12-07 09:05:00"),
            "7 Dec 2026, 09:05"
        );
    }
}
