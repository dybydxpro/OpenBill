use app_core::services::AuthService;
use slint::ComponentHandle;

use crate::models::Ctx;
use crate::{AppState, AuthState};

pub(crate) struct SessionGuard;

impl SessionGuard {
    pub(crate) fn has_pin(ctx: &Ctx) -> bool {
        ctx.with_conn(|c| AuthService::new(c).is_initialized())
            .unwrap_or(false)
    }

    pub(crate) fn is_locked(ctx: &Ctx) -> bool {
        ctx.ui().global::<AppState>().get_screen() == "auth"
    }

    pub(crate) fn on_login_screen(ctx: &Ctx) -> bool {
        Self::is_locked(ctx) && ctx.ui().global::<AuthState>().get_mode() == "login"
    }
}
