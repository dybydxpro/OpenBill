use std::rc::Rc;
use std::sync::Mutex;

use crate::bridge::MainWindow;
use crate::models::Ctx;
use crate::services::{FileService, NavigationService};
use crate::viewmodels::{
    AuthViewModel, BackupViewModel, BiometricViewModel, CustomersViewModel, DashboardViewModel,
    FormsViewModel, InvoicesViewModel, ItemsViewModel, OrdersViewModel, ReportsViewModel,
    SettingsViewModel, TemplatesViewModel,
};

mod bridge;
mod libraries;
mod middlewares;
mod models;
mod services;
mod viewmodels;
mod views;

pub use models::{
    BiometricDone, BiometricResult, Biometrics, FileAccess, GoogleAccess, GoogleTokenDone,
    Platform, PublicDownloads, SystemFileDone, SystemFileResult, SystemFiles,
};

#[cfg(test)]
mod tests;

static STARTUP: Mutex<Option<(Platform, app_core::DbContext)>> = Mutex::new(None);

pub fn run(platform: Platform, db: app_core::DbContext) {
    let window_size = platform.window_size;
    let data_dir = platform.data_dir.clone();
    *STARTUP.lock().expect("startup lock") = Some((platform, db));
    views::launch(window_size, data_dir);
}

pub(crate) fn start(platform: Platform, db: app_core::DbContext) -> Rc<Ctx> {
    let ui = MainWindow::new();
    let ctx = Ctx::new(db, &ui, platform);

    FileService::init_ui_state(&ctx);
    FormsViewModel::init(&ctx);
    NavigationService::init(&ctx);
    AuthViewModel::init(&ctx);
    DashboardViewModel::init(&ctx);
    OrdersViewModel::init(&ctx);
    InvoicesViewModel::init(&ctx);
    CustomersViewModel::init(&ctx);
    ItemsViewModel::init(&ctx);
    TemplatesViewModel::init(&ctx);
    ReportsViewModel::init(&ctx);
    SettingsViewModel::init(&ctx);
    BackupViewModel::init(&ctx);
    BiometricViewModel::init(&ctx);
    BiometricViewModel::prompt_soon(&ctx);
    ctx
}

pub(crate) fn take_startup() -> (Platform, app_core::DbContext) {
    STARTUP
        .lock()
        .expect("startup lock")
        .take()
        .expect("run() stores the platform before the window opens")
}
