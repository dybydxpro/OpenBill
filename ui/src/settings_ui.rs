//! Appearance, PIN change and recovery key rotation. Backups live in
//! `backup_ui`.

use app_core::db::{get_setting, set_setting};
use app_core::{
    auth_service, customer_service, invoice_service, item_service, order_service, template_service,
};
use slint::{ComponentHandle, SharedString};
use std::rc::Rc;

use crate::ctx::Ctx;
use crate::{Api, SettingsState, Theme, backup_ui, files};

const THEME_KEY: &str = "ui.theme";
const THEME_MODES: [&str; 3] = ["system", "light", "dark"];

pub fn init(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    load_theme(ctx);
    let api = ui.global::<Api>();
    let c = ctx.clone();
    api.on_set_theme(move |mode| set_theme(&c, &mode));
    let c = ctx.clone();
    api.on_change_pin(move || change_pin(&c));
    let c = ctx.clone();
    api.on_regenerate_key(move || regenerate_key(&c));
    let c = ctx.clone();
    api.on_open_data_dir(move || files::open_folder(&c, &c.platform.data_dir));
}

pub fn refresh(ctx: &Ctx) {
    let ui_ = ctx.ui();
    let s = ui_.global::<SettingsState>();
    s.set_data_dir(ctx.platform.data_dir.display().to_string().into());
    let stats = ctx.with_conn(|c| -> app_core::Result<String> {
        let customers = customer_service::list(c, "")?.len();
        let orders = order_service::list(c, &Default::default())?.len();
        let invoices = invoice_service::list(c, "")?.len();
        let items = item_service::list(c, "")?.len();
        let templates = template_service::list(c)?.len();
        Ok(format!(
            "{customers} customers · {orders} orders · {invoices} invoices · {items} items · {templates} templates, stored in a local SQLite database."
        ))
    });
    s.set_stats(stats.unwrap_or_default().into());
    let last = ctx
        .with_conn(|c| get_setting(c, backup_ui::LAST_BACKUP_KEY))
        .ok()
        .flatten();
    s.set_last_backup(
        last.map(|t| backup_ui::nice_time(&t))
            .unwrap_or_else(|| "Never".into())
            .into(),
    );
    backup_ui::refresh(ctx);
}
/// Applies the saved appearance ("system" when nothing valid is stored).
/// Settings are readable before sign-in, so the PIN screen is themed too.
pub fn load_theme(ctx: &Ctx) {
    let saved = ctx.with_conn(|c| get_setting(c, THEME_KEY)).ok().flatten();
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
    if let Err(e) = ctx.with_conn(|c| set_setting(c, THEME_KEY, mode)) {
        ctx.fail(&e);
    }
}

/// Clears PIN fields and any recovery key on screen (used when locking).
pub fn clear_sensitive(ctx: &Ctx) {
    let ui_ = ctx.ui();
    let s = ui_.global::<SettingsState>();
    for set in [
        SettingsState::set_current_pin,
        SettingsState::set_new_pin,
        SettingsState::set_confirm_pin,
        SettingsState::set_key_pin,
        SettingsState::set_new_key,
        SettingsState::set_pin_error,
        SettingsState::set_key_error,
    ] {
        set(&s, SharedString::new());
    }
}

fn change_pin(ctx: &Rc<Ctx>) {
    let ui_ = ctx.ui();
    let s = ui_.global::<SettingsState>();
    let (current, new, confirm) = (s.get_current_pin(), s.get_new_pin(), s.get_confirm_pin());
    match ctx.with_conn(|c| auth_service::change_pin(c, &current, &new, &confirm)) {
        Ok(()) => {
            clear_sensitive(ctx);
            ctx.success("PIN updated");
        }
        Err(e) => s.set_pin_error(e.to_string().into()),
    }
}

fn regenerate_key(ctx: &Rc<Ctx>) {
    let ui_ = ctx.ui();
    let s = ui_.global::<SettingsState>();
    let pin = s.get_key_pin();
    match ctx.with_conn(|c| auth_service::regenerate_recovery_key(c, &pin)) {
        Ok(key) => {
            s.set_key_pin(SharedString::new());
            s.set_key_error(SharedString::new());
            s.set_new_key(key.into());
        }
        Err(e) => s.set_key_error(e.to_string().into()),
    }
}
