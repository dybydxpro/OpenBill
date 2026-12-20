use super::support::TestApp;
use crate::bridge::CustomersState;

#[test]
fn a_customer_needs_a_name() {
    let app = TestApp::signed_in();
    app.api().invoke_new_customer(false);
    app.api().invoke_customer_save();
    let s = app.ui().global::<CustomersState>().read().clone();
    assert!(s.dialog_visible);
    assert!(!app.field_error("customer.name").is_empty());
}

#[test]
fn a_saved_customer_appears_in_the_list() {
    let app = TestApp::signed_in();
    app.api().invoke_navigate("customers".into());
    app.api().invoke_new_customer(false);
    let st = app.ui().global::<CustomersState>();
    st.set_name("Ada Lovelace".into());
    st.set_email("ada@example.com".into());
    app.api().invoke_customer_save();
    let s = st.read().clone();
    assert!(!s.dialog_visible);
    assert_eq!(s.rows.len(), 1);
    assert_eq!(s.rows[0].name, "Ada Lovelace");
}

#[test]
fn a_bad_email_is_a_field_error() {
    let app = TestApp::signed_in();
    app.api().invoke_new_customer(false);
    let st = app.ui().global::<CustomersState>();
    st.set_name("Ada".into());
    st.set_email("not an email".into());
    app.api().invoke_customer_save();
    assert!(st.get_dialog_visible());
    assert!(!app.field_error("customer.email").is_empty());
}
