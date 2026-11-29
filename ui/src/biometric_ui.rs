//! Fingerprint / face unlock on phones.
//!
//! The OS draws the prompt and checks the biometrics; we only record whether
//! the user turned the feature on (in the database) and react to the result.
//! The PIN always keeps working, and it is the only way to set things up.

use app_core::auth_service;
use slint::{ComponentHandle, Timer};
use std::rc::Rc;
use std::time::Duration;

use crate::ctx::Ctx;
use crate::files::BiometricResult;
use crate::{Api, AppState, AuthState, SettingsState, auth_ui};

const LOGIN: &str = "login";
const SETUP: &str = "setup";
const SETTINGS: &str = "settings";

const OK: i32 = 0;
const CANCELLED: i32 = 1;

pub fn init(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    let api = ui.global::<Api>();

    let c = ctx.clone();
    api.on_biometric_unlock(move || prompt(&c, LOGIN));
    let c = ctx.clone();
    api.on_biometric_enable(move || prompt(&c, SETUP));
    let c = ctx.clone();
    api.on_biometric_skip(move || auth_ui::enter_app(&c));
    let c = ctx.clone();
    api.on_set_biometric(move |on| {
        if on {
            prompt(&c, SETTINGS);
        } else {
            match c.with_conn(|conn| auth_service::set_biometric_enabled(conn, false)) {
                Ok(()) => c.success("Biometric unlock is off."),
                Err(e) => c.fail(&e),
            }
            refresh(&c);
        }
    });
    let c = ctx.clone();
    api.on_biometric_result(move |purpose, code, message| {
        on_result(&c, purpose.as_str(), code, message.as_str())
    });

    refresh(ctx);
}

/// True when this device can show a biometric prompt right now.
pub fn available(ctx: &Ctx) -> bool {
    ctx.platform
        .biometrics
        .as_ref()
        .is_some_and(|b| (b.available)())
}

fn enabled(ctx: &Ctx) -> bool {
    ctx.with_conn(auth_service::biometric_enabled)
        .unwrap_or(false)
}

/// True when the sign-in screen should offer biometrics.
pub fn ready(ctx: &Ctx) -> bool {
    enabled(ctx) && available(ctx)
}

/// Updates the sign-in button and the Settings switch.
pub fn refresh(ctx: &Ctx) {
    let ui = ctx.ui();
    let (supported, available, enabled) = (
        ctx.platform.biometrics.is_some(),
        available(ctx),
        enabled(ctx),
    );
    ui.global::<AuthState>()
        .set_biometric_ready(enabled && available);
    let s = ui.global::<SettingsState>();
    s.set_biometric_supported(supported);
    s.set_biometric_available(available);
    s.set_biometric_enabled(enabled);
}

/// Opens the sign-in prompt shortly after the sign-in screen appears, so the
/// window is up before the system dialog is drawn over it.
pub fn prompt_soon(ctx: &Rc<Ctx>) {
    if !ready(ctx) {
        return;
    }
    let c = ctx.clone();
    Timer::single_shot(Duration::from_millis(350), move || {
        let ui = c.ui();
        if ui.global::<AppState>().get_screen() == "auth"
            && ui.global::<AuthState>().get_mode() == "login"
        {
            prompt(&c, LOGIN);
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
        LOGIN => ("Unlock OpenBilling", "Confirm it's you", "Use PIN"),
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
                BiometricResult::Error(m) => (2, m),
            };
            // The OS calls back on its own thread; hop to the UI thread.
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.global::<Api>()
                    .invoke_biometric_result(purpose.into(), code, message.into());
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
            // Ignore a late result if the user already signed in with the PIN.
            if ui.global::<AppState>().get_screen() != "auth" || auth.get_mode() != "login" {
                return;
            }
            match code {
                OK => match ctx.with_conn(auth_service::biometric_signed_in) {
                    Ok(()) => auth_ui::enter_app(ctx),
                    Err(e) => auth.set_error(e.to_string().into()),
                },
                CANCELLED => {}
                _ => auth.set_error(message.into()),
            }
        }
        SETUP => match code {
            OK => match ctx.with_conn(|c| auth_service::set_biometric_enabled(c, true)) {
                Ok(()) => {
                    refresh(ctx);
                    auth_ui::enter_app(ctx);
                    ctx.success("Biometric unlock is on.");
                }
                Err(e) => auth.set_error(e.to_string().into()),
            },
            CANCELLED => {}
            _ => auth.set_error(message.into()),
        },
        SETTINGS => {
            if code == OK {
                match ctx.with_conn(|c| auth_service::set_biometric_enabled(c, true)) {
                    Ok(()) => ctx.success("Biometric unlock is on."),
                    Err(e) => ctx.fail(&e),
                }
            } else if code != CANCELLED {
                ctx.toast("error", message);
            }
            // Puts the switch back if the prompt was cancelled or failed.
            refresh(ctx);
        }
        _ => {}
    }
}
