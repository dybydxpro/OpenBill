use app_core::services::AuthService;
use slint::{ComponentHandle, Timer};
use std::rc::Rc;
use std::time::Duration;

use crate::middlewares::SessionGuard;
use crate::models::{BiometricResult, Ctx};
use crate::viewmodels::AuthViewModel;
use crate::{Api, AuthState, SettingsState};

const LOGIN: &str = "login";
const SETUP: &str = "setup";
const SETTINGS: &str = "settings";

const OK: i32 = 0;
const CANCELLED: i32 = 1;
const INTERRUPTED: i32 = 3;

const MAX_RETRIES: u32 = 3;

thread_local! {
    static RETRIES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

pub(crate) struct BiometricViewModel;

impl BiometricViewModel {
    pub(crate) fn init(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let api = ui.global::<Api>();

        let c = ctx.clone();
        api.on_biometric_unlock(move || Self::prompt(&c, LOGIN));
        let c = ctx.clone();
        api.on_biometric_enable(move || Self::prompt(&c, SETUP));
        let c = ctx.clone();
        api.on_biometric_skip(move || {
            if let Err(e) = c.with_conn(|conn| AuthService::new(conn).set_biometric_enabled(false))
            {
                c.fail(&e);
            }
            Self::refresh(&c);
            AuthViewModel::enter_app(&c);
        });
        let c = ctx.clone();
        api.on_set_biometric(move |on| {
            if on {
                Self::prompt(&c, SETTINGS);
            } else {
                match c.with_conn(|conn| AuthService::new(conn).set_biometric_enabled(false)) {
                    Ok(()) => c.success("Biometric unlock is off."),
                    Err(e) => c.fail(&e),
                }
                Self::refresh(&c);
            }
        });
        let c = ctx.clone();
        api.on_biometric_result(move |purpose, code, message| {
            Self::on_result(&c, purpose.as_str(), code, message.as_str())
        });

        Self::refresh(ctx);
    }

    pub(crate) fn available(ctx: &Ctx) -> bool {
        ctx.platform
            .biometrics
            .as_ref()
            .is_some_and(|b| (b.available)())
    }

    fn enabled(ctx: &Ctx) -> bool {
        ctx.with_conn(|c| AuthService::new(c).biometric_enabled())
            .unwrap_or(false)
    }

    pub(crate) fn ready(ctx: &Ctx) -> bool {
        Self::enabled(ctx) && Self::available(ctx)
    }

    pub(crate) fn refresh(ctx: &Ctx) {
        let ui = ctx.ui();
        let (supported, available, enabled) = (
            ctx.platform.biometrics.is_some(),
            Self::available(ctx),
            Self::enabled(ctx),
        );
        ui.global::<AuthState>()
            .set_biometric_ready(enabled && available);
        let s = ui.global::<SettingsState>();
        s.set_biometric_supported(supported);
        s.set_biometric_available(available);
        s.set_biometric_enabled(enabled);
    }

    pub(crate) fn prompt_soon(ctx: &Rc<Ctx>) {
        RETRIES.with(|r| r.set(0));
        Self::prompt_login_after(ctx, Duration::from_millis(500));
    }

    fn prompt_login_after(ctx: &Rc<Ctx>, delay: Duration) {
        if !Self::ready(ctx) {
            return;
        }
        let c = ctx.clone();
        Timer::single_shot(delay, move || {
            if SessionGuard::on_login_screen(&c) {
                Self::prompt(&c, LOGIN);
            }
        });
    }

    fn prompt(ctx: &Rc<Ctx>, purpose: &'static str) {
        let Some(bio) = &ctx.platform.biometrics else {
            return;
        };
        let ui = ctx.ui();
        let auth = ui.global::<AuthState>();
        if auth.get_biometric_busy() {
            return;
        }
        auth.set_biometric_busy(true);
        auth.set_error("".into());

        let (title, subtitle, cancel) = match purpose {
            LOGIN => ("Unlock OpenBill", "Confirm it's you", "Use PIN"),
            _ => (
                "Turn on biometric unlock",
                "Confirm with your fingerprint or face",
                "Cancel",
            ),
        };
        let weak = ctx.ui.clone();
        (bio.authenticate)(
            title,
            subtitle,
            cancel,
            Box::new(move |result| {
                let (code, message) = match result {
                    BiometricResult::Success => (OK, String::new()),
                    BiometricResult::Cancelled => (CANCELLED, String::new()),
                    BiometricResult::Interrupted => (INTERRUPTED, String::new()),
                    BiometricResult::Error(m) => (2, m),
                };
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.global::<Api>().invoke_biometric_result(
                        purpose.into(),
                        code,
                        message.into(),
                    );
                });
            }),
        );
    }

    fn on_result(ctx: &Rc<Ctx>, purpose: &str, code: i32, message: &str) {
        let ui = ctx.ui();
        let auth = ui.global::<AuthState>();
        auth.set_biometric_busy(false);
        let message = if message.is_empty() {
            "Biometric check failed. Use your PIN.".to_string()
        } else {
            message.to_string()
        };

        match purpose {
            LOGIN => {
                if !SessionGuard::on_login_screen(ctx) {
                    return;
                }
                match code {
                    OK => match ctx.with_conn(|c| AuthService::new(c).biometric_signed_in()) {
                        Ok(()) => AuthViewModel::enter_app(ctx),
                        Err(e) => auth.set_error(e.to_string().into()),
                    },
                    CANCELLED => {}
                    INTERRUPTED => {
                        let tries = RETRIES.with(|r| r.replace(r.get() + 1));
                        if tries < MAX_RETRIES {
                            Self::prompt_login_after(ctx, Duration::from_millis(700));
                        }
                    }
                    _ => auth.set_error(message.into()),
                }
            }
            SETUP => match code {
                OK => match ctx.with_conn(|c| AuthService::new(c).set_biometric_enabled(true)) {
                    Ok(()) => {
                        Self::refresh(ctx);
                        AuthViewModel::enter_app(ctx);
                        ctx.success("Biometric unlock is on.");
                    }
                    Err(e) => auth.set_error(e.to_string().into()),
                },
                CANCELLED | INTERRUPTED => {}
                _ => auth.set_error(message.into()),
            },
            SETTINGS => {
                if code == OK {
                    match ctx.with_conn(|c| AuthService::new(c).set_biometric_enabled(true)) {
                        Ok(()) => ctx.success("Biometric unlock is on."),
                        Err(e) => ctx.fail(&e),
                    }
                } else if code != CANCELLED && code != INTERRUPTED {
                    ctx.toast("error", message);
                }
                Self::refresh(ctx);
            }
            _ => {}
        }
    }
}
