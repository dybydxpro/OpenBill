use crate::bridge::SharedString;
use app_core::services::{
    AuthService, CustomerService, InvoiceService, ItemService, OrderService, SettingService,
    TemplateService,
};
use std::rc::Rc;

use crate::bridge::{Api, SettingsState, Theme};
use crate::libraries::ViewMapper;
use crate::models::Ctx;
use crate::services::FileService;
use crate::viewmodels::BackupViewModel;

const THEME_KEY: &str = "ui.theme";
const THEME_MODES: [&str; 3] = ["system", "light", "dark"];

pub(crate) struct SettingsViewModel;

impl SettingsViewModel {
    pub(crate) fn init(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        Self::load_theme(ctx);
        let api = ui.global::<Api>();
        let c = ctx.clone();
        api.on_set_theme(move |mode| Self::set_theme(&c, &mode));
        let c = ctx.clone();
        api.on_change_pin(move || Self::change_pin(&c));
        let c = ctx.clone();
        api.on_regenerate_key(move || Self::regenerate_key(&c));
        let c = ctx.clone();
        api.on_open_data_dir(move || FileService::open_folder(&c, &c.platform.data_dir));
    }

    pub(crate) fn refresh(ctx: &Ctx) {
        let ui_ = ctx.ui();
        let s = ui_.global::<SettingsState>();
        s.set_data_dir(ctx.platform.data_dir.display().to_string().into());
        let stats = ctx.with_conn(|c| -> app_core::Result<String> {
        let customers = CustomerService::new(c).list("")?.len();
        let orders = OrderService::new(c).list(&Default::default())?.len();
        let invoices = InvoiceService::new(c).list("")?.len();
        let items = ItemService::new(c).list("")?.len();
        let templates = TemplateService::new(c).list()?.len();
        Ok(format!(
            "{customers} customers · {orders} orders · {invoices} invoices · {items} items · {templates} templates, stored in a local SQLite database."
        ))
    });
        s.set_stats(stats.unwrap_or_default().into());
        let last = ctx
            .with_conn(|c| SettingService::new(c).get(BackupViewModel::LAST_BACKUP_KEY))
            .ok()
            .flatten();
        s.set_last_backup(
            last.map(|t| ViewMapper::nice_time(&t))
                .unwrap_or_else(|| "Never".into())
                .into(),
        );
        BackupViewModel::refresh(ctx);
    }

    pub(crate) fn load_theme(ctx: &Ctx) {
        let saved = ctx
            .with_conn(|c| SettingService::new(c).get(THEME_KEY))
            .ok()
            .flatten();
        let mode = saved
            .as_deref()
            .filter(|m| THEME_MODES.contains(m))
            .unwrap_or("system");
        ctx.ui().global::<Theme>().set_mode(mode.into());
    }

    fn set_theme(ctx: &Ctx, mode: &str) {
        if !THEME_MODES.contains(&mode) {
            return;
        }
        ctx.ui().global::<Theme>().set_mode(mode.into());
        if let Err(e) = ctx.with_conn(|c| SettingService::new(c).set(THEME_KEY, mode)) {
            ctx.fail(&e);
        }
    }

    pub(crate) fn clear_sensitive(ctx: &Ctx) {
        let ui_ = ctx.ui();
        let s = ui_.global::<SettingsState>();
        for set in [
            crate::bridge::Handle::<SettingsState>::set_current_pin,
            crate::bridge::Handle::<SettingsState>::set_new_pin,
            crate::bridge::Handle::<SettingsState>::set_confirm_pin,
            crate::bridge::Handle::<SettingsState>::set_key_pin,
            crate::bridge::Handle::<SettingsState>::set_new_key,
            crate::bridge::Handle::<SettingsState>::set_pin_error,
            crate::bridge::Handle::<SettingsState>::set_key_error,
        ] {
            set(&s, SharedString::new());
        }
    }

    fn change_pin(ctx: &Rc<Ctx>) {
        let ui_ = ctx.ui();
        let s = ui_.global::<SettingsState>();
        let (current, new, confirm) = (s.get_current_pin(), s.get_new_pin(), s.get_confirm_pin());
        match ctx.with_conn(|c| AuthService::new(c).change_pin(&current, &new, &confirm)) {
            Ok(()) => {
                Self::clear_sensitive(ctx);
                ctx.success("PIN updated");
            }
            Err(e) => s.set_pin_error(e.to_string().into()),
        }
    }

    fn regenerate_key(ctx: &Rc<Ctx>) {
        let ui_ = ctx.ui();
        let s = ui_.global::<SettingsState>();
        let pin = s.get_key_pin();
        match ctx.with_conn(|c| AuthService::new(c).regenerate_recovery_key(&pin)) {
            Ok(key) => {
                s.set_key_pin(SharedString::new());
                s.set_key_error(SharedString::new());
                s.set_new_key(key.into());
            }
            Err(e) => s.set_key_error(e.to_string().into()),
        }
    }
}
