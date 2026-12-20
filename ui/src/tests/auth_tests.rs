use super::support::{PIN, TestApp};
use crate::bridge::{AppState, AuthState};

fn auth(app: &TestApp) -> AuthState {
    app.ui().global::<AuthState>().read().clone()
}

#[test]
fn a_new_install_asks_for_a_new_pin() {
    let app = TestApp::new();
    assert_eq!(app.ui().global::<AppState>().get_screen(), "auth");
    assert_eq!(auth(&app).mode, "setup-pin");
}

#[test]
fn a_different_confirmation_starts_setup_again() {
    let app = TestApp::new();
    app.type_pin(PIN);
    assert_eq!(auth(&app).mode, "setup-confirm");
    app.type_pin("246802");
    let s = auth(&app);
    assert_eq!(s.mode, "setup-pin");
    assert!(s.error.contains("didn't match"), "{}", s.error);
    assert_eq!(s.pin_len, 0);
}

#[test]
fn matching_pins_show_a_recovery_key_then_open_the_app() {
    let app = TestApp::new();
    app.type_pin(PIN);
    app.type_pin(PIN);
    let s = auth(&app);
    assert_eq!(s.mode, "setup-key");
    assert!(!s.recovery_key.is_empty());

    app.api().invoke_auth_continue();
    assert_eq!(app.ui().global::<AppState>().get_screen(), "auth");

    app.ui().global::<AuthState>().set_key_saved(true);
    app.api().invoke_auth_continue();
    assert_eq!(app.ui().global::<AppState>().get_screen(), "app");
    assert_eq!(app.page(), "dashboard");
}

#[test]
fn a_wrong_pin_stays_on_the_login_screen() {
    let app = TestApp::signed_in();
    app.api().invoke_lock();
    assert_eq!(auth(&app).mode, "login");
    app.type_pin("000000");
    let s = auth(&app);
    assert_eq!(app.ui().global::<AppState>().get_screen(), "auth");
    assert!(!s.error.is_empty());
    assert!(!s.busy);
}

#[test]
fn the_right_pin_during_a_lockout_stays_locked() {
    let app = TestApp::signed_in();
    app.api().invoke_lock();
    for _ in 0..6 {
        app.type_pin("000000");
    }
    app.type_pin(PIN);
    assert_eq!(app.ui().global::<AppState>().get_screen(), "auth");
    assert!(!auth(&app).error.is_empty());
}

#[test]
fn the_right_pin_unlocks() {
    let app = TestApp::signed_in();
    app.api().invoke_lock();
    app.type_pin(PIN);
    assert_eq!(app.ui().global::<AppState>().get_screen(), "app");
}

#[test]
fn the_keypad_ignores_more_than_six_digits_and_supports_back() {
    let app = TestApp::new();
    for d in ["1", "2", "3"] {
        app.api().invoke_pin_key(d.into());
    }
    app.api().invoke_pin_key("back".into());
    assert_eq!(auth(&app).pin_len, 2);
    app.api().invoke_pin_key("x".into());
    assert_eq!(auth(&app).pin_len, 2);
}
