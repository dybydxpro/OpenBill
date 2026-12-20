use app_core::{CoreError, FieldError};
use std::rc::Rc;

use crate::bridge::Forms;
use crate::models::Ctx;

pub(crate) struct FormsViewModel;

impl FormsViewModel {
    pub(crate) fn init(ctx: &Rc<Ctx>) {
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
                Self::changed(&c);
            }
        });
    }

    pub(crate) fn show(ctx: &Ctx, form: &str, error: &CoreError) -> String {
        Self::clear(ctx, form);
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
        Self::changed(ctx);
        if let Some(key) = first {
            Self::focus(ctx, &key);
        }
        general.join(" ")
    }

    pub(crate) fn clear(ctx: &Ctx, form: &str) {
        Self::clear_prefix(ctx, &format!("{form}."));
    }

    pub(crate) fn clear_prefix(ctx: &Ctx, prefix: &str) {
        let removed = {
            let mut map = ctx.field_errors.borrow_mut();
            let before = map.len();
            map.retain(|key, _| !key.starts_with(prefix));
            map.len() != before
        };
        if removed {
            Self::changed(ctx);
        }
    }

    pub(crate) fn focus(ctx: &Ctx, key: &str) {
        let ui = ctx.ui();
        let forms = ui.global::<Forms>();
        forms.set_focus_key(key.into());
        forms.set_focus_version(forms.get_focus_version() + 1);
        let key = serde_json::to_string(key).unwrap_or_default();
        ui.run_script(format!(
            "setTimeout(() => {{ const el = document.querySelector('[data-key=' + CSS.escape({key}) + ']'); if (el) {{ el.focus(); el.scrollIntoView({{block: 'center'}}); }} }}, 0);"
        ));
    }

    fn changed(ctx: &Ctx) {
        let ui = ctx.ui();
        let forms = ui.global::<Forms>();
        forms.set_errors_version(forms.get_errors_version() + 1);
    }
}
