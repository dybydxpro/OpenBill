use crate::bridge::{Api, AppState, MainWindow};

#[test]
fn setting_a_new_value_rerenders_once() {
    let ui = MainWindow::new();
    let before = ui.store().revision();
    ui.global::<AppState>().set_page("orders".into());
    assert_eq!(ui.store().revision(), before + 1);
}

#[test]
fn setting_the_same_value_does_not_rerender() {
    let ui = MainWindow::new();
    ui.global::<AppState>().set_page("orders".into());
    let before = ui.store().revision();
    ui.global::<AppState>().set_page("orders".into());
    assert_eq!(ui.store().revision(), before);
}

#[test]
fn a_callback_nobody_registered_returns_the_default() {
    let ui = MainWindow::new();
    assert!(!ui.global::<Api>().invoke_back());
}

#[test]
fn registered_callbacks_receive_their_arguments() {
    let ui = MainWindow::new();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let s = seen.clone();
    ui.global::<Api>().on_navigate(move |p| *s.borrow_mut() = p);
    ui.global::<Api>().invoke_navigate("items".into());
    assert_eq!(*seen.borrow(), "items");
}

#[test]
fn scripts_wait_for_the_next_render() {
    let ui = MainWindow::new();
    ui.invoke_copy_to_clipboard("it's \"quoted\"".into());
    let scripts = ui.store().take_scripts();
    assert_eq!(scripts.len(), 1);
    assert!(scripts[0].contains(r#""it's \"quoted\"""#));
    assert!(ui.store().take_scripts().is_empty());
}
