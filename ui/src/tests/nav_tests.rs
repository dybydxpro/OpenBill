use super::support::TestApp;
use crate::bridge::{AppState, CustomersState};

#[test]
fn back_closes_an_open_dialog_first() {
    let app = TestApp::signed_in();
    app.api().invoke_navigate("customers".into());
    app.api().invoke_new_customer(false);
    assert!(app.api().invoke_back());
    assert!(!app.ui().global::<CustomersState>().get_dialog_visible());
    assert_eq!(app.page(), "customers");
}

#[test]
fn back_from_a_page_goes_home_and_home_exits() {
    let app = TestApp::signed_in();
    app.api().invoke_navigate("invoices".into());
    assert!(app.api().invoke_back());
    assert_eq!(app.page(), "dashboard");
    assert!(!app.api().invoke_back());
}

#[test]
fn back_closes_the_more_sheet() {
    let app = TestApp::signed_in();
    app.ui().global::<AppState>().set_more_open(true);
    assert!(app.api().invoke_back());
    assert!(!app.ui().global::<AppState>().get_more_open());
}

#[test]
fn back_on_the_login_screen_exits() {
    let app = TestApp::signed_in();
    app.api().invoke_lock();
    assert!(!app.api().invoke_back());
}
