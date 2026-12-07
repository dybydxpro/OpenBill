use crate::models::Ctx;
use crate::services::{FileService, NavigationService};
use crate::viewmodels::{
    AuthViewModel, BackupViewModel, BiometricViewModel, CustomersViewModel, DashboardViewModel,
    FormsViewModel, InvoicesViewModel, ItemsViewModel, OrdersViewModel, ReportsViewModel,
    SettingsViewModel, TemplatesViewModel,
};

mod libraries;
mod middlewares;
mod models;
mod services;
mod viewmodels;

pub use models::{
    BiometricDone, BiometricResult, Biometrics, FileAccess, GoogleAccess, GoogleTokenDone,
    Platform, PublicDownloads, SystemFileDone, SystemFileResult, SystemFiles,
};

slint::include_modules!();

#[cfg(test)]
mod tests;

pub fn run(platform: Platform, db: app_core::DbContext) -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    if let Some((w, h)) = platform.window_size {
        ui.window().set_size(slint::LogicalSize::new(w, h));
    }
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

    ui.run()
}
