use super::support::TestApp;
use crate::bridge::{TemplateForm, TemplatesState};

#[test]
fn a_short_accent_colour_is_a_field_error() {
    let app = TestApp::signed_in();
    app.api().invoke_new_template();
    let f = app.ui().global::<TemplateForm>();
    f.set_name("Mine".into());
    f.set_accent("#12ab".into());
    app.api().invoke_template_save();
    assert_eq!(app.page(), "template-edit");
    assert!(!app.field_error("template.accent").is_empty());
}

#[test]
fn a_new_template_is_listed_after_saving() {
    let app = TestApp::signed_in();
    app.api().invoke_navigate("templates".into());
    let before = app.ui().global::<TemplatesState>().get_rows().len();
    app.api().invoke_new_template();
    app.ui().global::<TemplateForm>().set_name("Second".into());
    app.api().invoke_template_save();
    assert_eq!(app.page(), "templates");
    assert_eq!(
        app.ui().global::<TemplatesState>().get_rows().len(),
        before + 1
    );
}
