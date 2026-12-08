#[path = "AuthViewModel.rs"]
mod auth_view_model;
#[path = "BackupViewModel.rs"]
mod backup_view_model;
#[path = "BiometricViewModel.rs"]
mod biometric_view_model;
#[path = "CustomersViewModel.rs"]
mod customers_view_model;
#[path = "DashboardViewModel.rs"]
mod dashboard_view_model;
#[path = "FormsViewModel.rs"]
mod forms_view_model;
#[path = "InvoicePreviewViewModel.rs"]
mod invoice_preview_view_model;
#[path = "InvoicesViewModel.rs"]
mod invoices_view_model;
#[path = "ItemsViewModel.rs"]
mod items_view_model;
#[path = "OrdersViewModel.rs"]
mod orders_view_model;
#[path = "ReportsViewModel.rs"]
mod reports_view_model;
#[path = "SettingsViewModel.rs"]
mod settings_view_model;
#[path = "TemplatesViewModel.rs"]
mod templates_view_model;

pub(crate) use auth_view_model::AuthViewModel;
pub(crate) use backup_view_model::BackupViewModel;
pub(crate) use biometric_view_model::BiometricViewModel;
pub(crate) use customers_view_model::CustomersViewModel;
pub(crate) use dashboard_view_model::DashboardViewModel;
pub(crate) use forms_view_model::FormsViewModel;
pub(crate) use invoice_preview_view_model::InvoicePreviewViewModel;
pub(crate) use invoices_view_model::InvoicesViewModel;
pub(crate) use items_view_model::ItemsViewModel;
pub(crate) use orders_view_model::OrdersViewModel;
pub(crate) use reports_view_model::ReportsViewModel;
pub(crate) use settings_view_model::SettingsViewModel;
pub(crate) use templates_view_model::TemplatesViewModel;
