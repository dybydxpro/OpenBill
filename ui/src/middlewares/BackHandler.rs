use slint::ComponentHandle;
use std::rc::Rc;

use crate::middlewares::SessionGuard;
use crate::models::Ctx;
use crate::services::{FileService, NavigationService};
use crate::viewmodels::{BackupViewModel, InvoicePreviewViewModel};
use crate::{
    Api, AppState, AuthState, CustomersState, FilePicker, InvoiceDoc, ItemForm, OrderView,
};

pub(crate) struct BackHandler;

impl BackHandler {
    pub(crate) fn handle(ctx: &Rc<Ctx>) -> bool {
        let ui = ctx.ui();
        let state = ui.global::<AppState>();

        if ui.global::<InvoiceDoc>().get_visible() {
            InvoicePreviewViewModel::close(ctx);
            return true;
        }

        if state.get_more_open() {
            state.set_more_open(false);
            return true;
        }
        if state.get_confirm_visible() {
            ui.global::<Api>().invoke_confirm_cancelled();
            return true;
        }
        if BackupViewModel::close_dialog(ctx) {
            return true;
        }
        if ui.global::<FilePicker>().get_visible() {
            if !FileService::pick_up(ctx) {
                FileService::cancel_pick(ctx);
            }
            return true;
        }
        if ui.global::<CustomersState>().get_dialog_visible() {
            ui.global::<CustomersState>().set_dialog_visible(false);
            return true;
        }
        if ui.global::<OrderView>().get_generate_visible() {
            ui.global::<OrderView>().set_generate_visible(false);
            return true;
        }
        if ui.global::<ItemForm>().get_batch_visible() {
            ui.global::<ItemForm>().set_batch_visible(false);
            return true;
        }

        if SessionGuard::is_locked(ctx) {
            let mode = ui.global::<AuthState>().get_mode();
            return match mode.as_str() {
                "setup-confirm" | "reset-key" | "reset-pin" | "reset-confirm" => {
                    ui.global::<Api>().invoke_auth_back();
                    true
                }
                "setup-biometric" => {
                    ui.global::<Api>().invoke_biometric_skip();
                    true
                }
                _ => false,
            };
        }

        match state.get_page().as_str() {
            "dashboard" => false,
            "order-edit" => {
                ui.global::<Api>().invoke_order_cancel();
                true
            }
            "order-view" => {
                NavigationService::navigate(ctx, "orders");
                true
            }
            "template-edit" => {
                NavigationService::navigate(ctx, "templates");
                true
            }
            "item-edit" => {
                NavigationService::navigate(ctx, "items");
                true
            }
            _ => {
                NavigationService::navigate(ctx, "dashboard");
                true
            }
        }
    }
}
