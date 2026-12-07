use crate::libraries::BackgroundTask;
use crate::models::{Ctx, GoogleSignInMode};
use app_core::CoreError;
use app_core::libraries::{DriveClient, OAuthClient};
use app_core::services::SettingService;
use std::rc::Rc;

pub(crate) struct DriveService;

impl DriveService {
    pub(crate) const EMAIL_KEY: &'static str = "device.gdrive.email";
    pub(crate) const REFRESH_KEY: &'static str = "device.gdrive.refresh_token";

    pub(crate) fn access(ctx: &Ctx) -> Option<GoogleSignInMode> {
        if let Some(g) = &ctx.platform.google {
            return Some(GoogleSignInMode::System(g.authorize));
        }
        if ctx.platform.mobile {
            return None;
        }
        OAuthClient::desktop().map(GoogleSignInMode::Browser)
    }

    pub(crate) fn is_connected(ctx: &Ctx) -> bool {
        let has = |key| {
            ctx.with_conn(|c| SettingService::new(c).get(key))
                .ok()
                .flatten()
                .is_some()
        };
        match Self::access(ctx) {
            Some(GoogleSignInMode::Browser(_)) => has(Self::EMAIL_KEY) && has(Self::REFRESH_KEY),
            Some(GoogleSignInMode::System(_)) => has(Self::EMAIL_KEY),
            None => false,
        }
    }

    pub(crate) fn with_drive<T: Send + 'static>(
        ctx: &Rc<Ctx>,
        interactive: bool,
        work: impl FnOnce(app_core::Result<DriveClient>) -> T + Send + 'static,
        done: impl FnOnce(&Rc<Ctx>, T) + Send + 'static,
    ) {
        let run = move |token: app_core::Result<String>| {
            std::thread::spawn(move || {
                let result = work(token.map(|t| DriveClient::new(&t)));
                BackgroundTask::on_ui(move |ctx| done(ctx, result));
            });
        };
        match Self::access(ctx) {
            None => run(Err(CoreError::Network(
                "Google Drive isn't available here.".into(),
            ))),
            Some(GoogleSignInMode::Browser(client)) => {
                let refresh = ctx
                    .with_conn(|c| SettingService::new(c).get(Self::REFRESH_KEY))
                    .ok()
                    .flatten();
                std::thread::spawn(move || {
                    let token = match refresh {
                        Some(rt) => client.refresh(&rt).map(|t| t.access_token),
                        None => Err(CoreError::Auth("Google Drive isn't connected.".into())),
                    };
                    run(token);
                });
            }
            Some(GoogleSignInMode::System(authorize)) => authorize(
                interactive,
                Box::new(move |result| {
                    run(result.map_err(|e| {
                        CoreError::Network(if e.trim().is_empty() {
                            "Google sign-in was cancelled.".into()
                        } else {
                            e
                        })
                    }))
                }),
            ),
        }
    }
}
