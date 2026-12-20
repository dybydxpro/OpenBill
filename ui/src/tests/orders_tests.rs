use super::support::TestApp;
use crate::bridge::{CustomersState, OrderForm};

fn with_customer() -> TestApp {
    let app = TestApp::signed_in();
    app.api().invoke_new_customer(false);
    app.ui().global::<CustomersState>().set_name("Ada".into());
    app.api().invoke_customer_save();
    app
}

fn choose_customer(app: &TestApp, i: i32) {
    app.ui().global::<OrderForm>().set_customer_index(i);
    app.api().invoke_order_customer_chosen(i);
}

#[test]
fn quantity_that_is_not_a_number_is_refused() {
    let app = with_customer();
    app.api().invoke_new_order();
    assert_eq!(app.page(), "order-edit");
    choose_customer(&app, 0);
    app.api()
        .invoke_order_item_edited(0, "description".into(), "Widget".into());
    app.api()
        .invoke_order_item_edited(0, "quantity".into(), "abc".into());
    app.api()
        .invoke_order_item_edited(0, "price".into(), "5".into());
    app.api().invoke_order_save();
    assert_eq!(app.page(), "order-edit");
    assert!(!app.ctx.field_errors.borrow().is_empty());
}

#[test]
fn typed_lines_update_the_total() {
    let app = with_customer();
    app.api().invoke_new_order();
    app.api()
        .invoke_order_item_edited(0, "description".into(), "Widget".into());
    app.api()
        .invoke_order_item_edited(0, "quantity".into(), "3".into());
    app.api()
        .invoke_order_item_edited(0, "price".into(), "2.50".into());
    let f = app.ui().global::<OrderForm>().read().clone();
    assert_eq!(f.items[0].quantity, "3");
    assert!(f.total.contains("7.50"), "{}", f.total);
}

#[test]
fn a_valid_order_is_saved() {
    let app = with_customer();
    app.api().invoke_new_order();
    choose_customer(&app, 0);
    app.api()
        .invoke_order_item_edited(0, "description".into(), "Widget".into());
    app.api()
        .invoke_order_item_edited(0, "quantity".into(), "2".into());
    app.api()
        .invoke_order_item_edited(0, "price".into(), "5".into());
    app.api().invoke_order_save();
    assert_ne!(
        app.page(),
        "order-edit",
        "{:?} {:?}",
        app.ctx.field_errors.borrow(),
        app.ui().global::<OrderForm>().get_error()
    );
}
