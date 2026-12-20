#[path = "AuthService.rs"]
mod auth_service;
#[path = "BackupKeyService.rs"]
mod backup_key_service;
#[path = "BackupScheduleService.rs"]
mod backup_schedule_service;
#[path = "BackupService.rs"]
mod backup_service;
#[path = "BatchService.rs"]
mod batch_service;
#[path = "CustomerService.rs"]
mod customer_service;
#[path = "InvoiceService.rs"]
mod invoice_service;
#[path = "ItemService.rs"]
mod item_service;
#[path = "OrderService.rs"]
mod order_service;
#[path = "ReportService.rs"]
mod report_service;
#[path = "SettingService.rs"]
mod setting_service;
#[path = "TemplateService.rs"]
mod template_service;

pub use auth_service::AuthService;
pub use backup_key_service::BackupKeyService;
pub use backup_schedule_service::BackupScheduleService;
pub use backup_service::BackupService;
pub use batch_service::BatchService;
pub use customer_service::CustomerService;
pub use invoice_service::InvoiceService;
pub use item_service::ItemService;
pub use order_service::OrderService;
pub use report_service::ReportService;
pub use setting_service::SettingService;
pub use template_service::TemplateService;
