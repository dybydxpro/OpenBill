use crate::models::GoogleTokenDone;
use app_core::libraries::OAuthClient;

pub enum GoogleSignInMode {
    Browser(OAuthClient),
    System(fn(bool, GoogleTokenDone)),
}
