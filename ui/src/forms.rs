//! Validation messages and focus for every form (see the `Forms` global and
//! `Field` in widgets.slint).
//!
//! Field keys are `<form>.<field>`, for example `customer.email` or
//! `order.item-2-price`. The core reports problems by field name (`email`);
//! [`show`] puts the form name in front.

use app_core::{CoreError, FieldError};
use slint::ComponentHandle;
use std::rc::Rc;

use crate::Forms;
use crate::ctx::Ctx;

pub fn init(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    let forms = ui.global::<Forms>();
    let c = ctx.clone();
    forms.on_error_for(move |key, _version| {
        c.field_errors
            .borrow()
            .get(key.as_str())
            .map(|m| m.as_str().into())
            .unwrap_or_default()
    });
    let c = ctx.clone();
    forms.on_edited(move |key| {
        let removed = c.field_errors.borrow_mut().remove(key.as_str()).is_some();
        if removed {
            changed(&c);
        }
    });
}

/// Shows the problems in `error` next to the fields of `form` (e.g.
/// `"customer"`) and moves the focus to the first one. Returns what is left
/// for a message above the form: problems that belong to no field, or the
/// whole error when it isn't about fields at all.
pub fn show(ctx: &Ctx, form: &str, error: &CoreError) -> String {
    clear(ctx, form);
    let CoreError::Fields(list) = error else {
        return error.to_string();
    };
    let mut general = Vec::new();
    let mut first = None;
    {
        let mut map = ctx.field_errors.borrow_mut();
        for FieldError { field, message } in list {
            if field.is_empty() {
                general.push(message.clone());
                continue;
            }
            let key = format!("{form}.{field}");
            first.get_or_insert_with(|| key.clone());
            map.insert(key, message.clone());
        }
    }
    changed(ctx);
    if let Some(key) = first {
        focus(ctx, &key);
    }
    general.join(" ")
}

/// Removes the messages of one form: when it opens, and after it saved.
pub fn clear(ctx: &Ctx, form: &str) {
    clear_prefix(ctx, &format!("{form}."));
}

/// Removes the messages of every field whose key starts with `prefix`, e.g.
/// `order.item-` when rows are renumbered.
pub fn clear_prefix(ctx: &Ctx, prefix: &str) {
    let removed = {
        let mut map = ctx.field_errors.borrow_mut();
        let before = map.len();
        map.retain(|key, _| !key.starts_with(prefix));
        map.len() != before
    };
    if removed {
        changed(ctx);
    }
}

/// Asks the field with `key` to take the focus.
pub fn focus(ctx: &Ctx, key: &str) {
    let ui = ctx.ui();
    let forms = ui.global::<Forms>();
    forms.set_focus_key(key.into());
    forms.set_focus_version(forms.get_focus_version() + 1);
}

/// Makes every field read its message again.
fn changed(ctx: &Ctx) {
    let ui = ctx.ui();
    let forms = ui.global::<Forms>();
    forms.set_errors_version(forms.get_errors_version() + 1);
}
