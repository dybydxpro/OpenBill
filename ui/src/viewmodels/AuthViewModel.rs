use crate::bridge::{SharedString, Timer};
use app_core::services::AuthService;
use std::rc::Rc;
use std::time::Duration;

use crate::bridge::{Api, AppState, AuthState};
use crate::libraries::ViewMapper;
use crate::middlewares::SessionGuard;
use crate::models::Ctx;
use crate::services::NavigationService;
use crate::viewmodels::{BiometricViewModel, InvoicePreviewViewModel, SettingsViewModel};

pub(crate) struct AuthViewModel;

impl AuthViewModel {
    pub(crate) fn init(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let api = ui.global::<Api>();

        let c = ctx.clone();
        api.on_pin_key(move |key| Self::pin_key(&c, key.as_str()));
        let c = ctx.clone();
        api.on_auth_continue(move || Self::auth_continue(&c));
        let c = ctx.clone();
        api.on_auth_forgot(move || Self::set_mode(&c, "reset-key"));
        let c = ctx.clone();
        api.on_auth_back(move || {
            let mode = c.ui().global::<AuthState>().get_mode();
            let back = match mode.as_str() {
                "setup-confirm" => "setup-pin",
                "reset-confirm" => "reset-pin",
                _ => "login",
            };
            Self::set_mode(&c, back);
        });
        let c = ctx.clone();
        api.on_lock(move || Self::lock(&c));

        Self::show_auth(ctx);
    }

    pub(crate) fn show_auth(ctx: &Rc<Ctx>) {
        let initialized = SessionGuard::has_pin(ctx);
        ctx.ui().global::<AppState>().set_screen("auth".into());
        Self::set_mode(ctx, if initialized { "login" } else { "setup-pin" });
        BiometricViewModel::refresh(ctx);
    }

    pub(crate) fn lock(ctx: &Rc<Ctx>) {
        Self::lock_screen(ctx);
        BiometricViewModel::prompt_soon(ctx);
    }

    fn lock_screen(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        ui.global::<AppState>().set_confirm_visible(false);
        ui.global::<AppState>().set_more_open(false);
        ui.global::<crate::bridge::FilePicker>().set_visible(false);
        InvoicePreviewViewModel::close(ctx);
        ctx.pending_pick.borrow_mut().take();
        ui.global::<crate::bridge::CustomersState>()
            .set_dialog_visible(false);
        ui.global::<crate::bridge::OrderView>()
            .set_generate_visible(false);
        SettingsViewModel::clear_sensitive(ctx);
        Self::show_auth(ctx);
    }

    fn set_mode(ctx: &Rc<Ctx>, mode: &str) {
        let ui_ = ctx.ui();
        let s = ui_.global::<AuthState>();
        s.set_mode(mode.into());
        s.set_error(SharedString::new());
        s.set_busy(false);
        if mode != "reset-key" {
            s.set_key_input(SharedString::new());
        }
        if !matches!(mode, "setup-key" | "reset-done") {
            s.set_recovery_key(SharedString::new());
            s.set_key_saved(false);
        }
        if matches!(mode, "login" | "setup-pin" | "reset-key") {
            ctx.first_pin.borrow_mut().clear();
        }
        if matches!(mode, "login" | "setup-pin" | "setup-confirm") {
            ctx.reset_key.borrow_mut().clear();
        }
        Self::clear_pin(ctx);
    }

    fn clear_pin(ctx: &Ctx) {
        ctx.pin.borrow_mut().clear();
        Self::sync_pin(ctx);
    }

    fn sync_pin(ctx: &Ctx) {
        let pin = ctx.pin.borrow();
        let digits: Vec<SharedString> = (0..AuthService::PIN_LENGTH)
            .map(|i| pin.get(i..i + 1).unwrap_or("").into())
            .collect();
        let ui_ = ctx.ui();
        let s = ui_.global::<AuthState>();
        s.set_pin_len(pin.len() as i32);
        s.set_pin_digits(ViewMapper::model(digits));
    }

    fn show_error(ctx: &Ctx, msg: impl Into<SharedString>) {
        let ui_ = ctx.ui();
        let s = ui_.global::<AuthState>();
        s.set_error(msg.into());
        s.set_busy(false);
        Self::clear_pin(ctx);
    }

    fn pin_key(ctx: &Rc<Ctx>, key: &str) {
        let ui_ = ctx.ui();
        let s = ui_.global::<AuthState>();
        if s.get_busy() {
            return;
        }
        {
            let mut pin = ctx.pin.borrow_mut();
            match key {
                "back" => {
                    pin.pop();
                }
                "clear" => pin.clear(),
                k if k.len() == 1 && k.as_bytes()[0].is_ascii_digit() => {
                    if pin.len() < AuthService::PIN_LENGTH {
                        pin.push_str(k);
                    }
                }
                _ => return,
            }
        }
        if !ctx.pin.borrow().is_empty() {
            s.set_error(SharedString::new());
        }
        Self::sync_pin(ctx);

        if ctx.pin.borrow().len() == AuthService::PIN_LENGTH {
            s.set_busy(true);
            let c = ctx.clone();
            Timer::single_shot(Duration::from_millis(120), move || Self::submit_pin(&c));
        }
    }

    fn submit_pin(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let s = ui.global::<AuthState>();
        let mode = s.get_mode();
        let pin = ctx.pin.borrow().clone();

        match mode.as_str() {
            "setup-pin" | "reset-pin" => {
                if let Err(e) = AuthService::validate_new_pin(&pin, &pin) {
                    return Self::show_error(ctx, e.to_string());
                }
                *ctx.first_pin.borrow_mut() = pin;
                let next = if mode == "setup-pin" {
                    "setup-confirm"
                } else {
                    "reset-confirm"
                };
                Self::set_mode(ctx, next);
            }
            "setup-confirm" | "reset-confirm" => {
                let first = ctx.first_pin.borrow().clone();
                if first != pin {
                    Self::set_mode(
                        ctx,
                        if mode == "setup-confirm" {
                            "setup-pin"
                        } else {
                            "reset-pin"
                        },
                    );
                    return Self::show_error(
                        ctx,
                        "The PINs didn't match. Please choose your PIN again.",
                    );
                }
                let result = if mode == "setup-confirm" {
                    ctx.with_conn(|c| AuthService::new(c).setup(&first, &pin))
                } else {
                    let key = ctx.reset_key.borrow().clone();
                    ctx.with_conn(|c| {
                        AuthService::new(c).reset_with_recovery_key(&key, &first, &pin)
                    })
                };
                match result {
                    Ok(recovery_key) => {
                        let done = if mode == "setup-confirm" {
                            "setup-key"
                        } else {
                            "reset-done"
                        };
                        Self::set_mode(ctx, done);
                        s.set_recovery_key(recovery_key.into());
                        ctx.first_pin.borrow_mut().clear();
                        ctx.reset_key.borrow_mut().clear();
                    }
                    Err(e) => {
                        Self::set_mode(
                            ctx,
                            if mode == "setup-confirm" {
                                "setup-pin"
                            } else {
                                "reset-key"
                            },
                        );
                        Self::show_error(ctx, e.to_string());
                    }
                }
            }
            "login" => match ctx.with_conn(|c| AuthService::new(c).verify_pin(&pin)) {
                Ok(()) => Self::enter_app(ctx),
                Err(e) => Self::show_error(ctx, e.to_string()),
            },
            _ => Self::clear_pin(ctx),
        }
    }

    fn auth_continue(ctx: &Rc<Ctx>) {
        let ui_ = ctx.ui();
        let s = ui_.global::<AuthState>();
        match s.get_mode().as_str() {
            "setup-key" if s.get_key_saved() => {
                if BiometricViewModel::available(ctx) {
                    Self::set_mode(ctx, "setup-biometric");
                } else {
                    Self::enter_app(ctx);
                }
            }
            "reset-done" if s.get_key_saved() => Self::enter_app(ctx),
            "reset-key" => {
                let key = s.get_key_input().to_string();
                s.set_busy(true);
                let c = ctx.clone();
                Timer::single_shot(Duration::from_millis(60), move || {
                    match c.with_conn(|conn| AuthService::new(conn).verify_recovery_key(&key)) {
                        Ok(()) => {
                            *c.reset_key.borrow_mut() = key;
                            Self::set_mode(&c, "reset-pin");
                        }
                        Err(e) => {
                            let ui_ = c.ui();
                            let s = ui_.global::<AuthState>();
                            s.set_busy(false);
                            s.set_error(e.to_string().into());
                        }
                    }
                });
            }
            _ => {}
        }
    }

    pub(crate) fn enter_app(ctx: &Rc<Ctx>) {
        Self::set_mode(ctx, "login");
        let ui = ctx.ui();
        ui.global::<AppState>().set_screen("app".into());
        NavigationService::navigate(ctx, "dashboard");
    }
}
