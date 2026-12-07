use app_core::services::TemplateService;
use slint::ComponentHandle;
use std::rc::Rc;

use crate::middlewares::BackHandler;
use crate::models::Ctx;
use crate::services::FileService;
use crate::viewmodels::{
    CustomersViewModel, DashboardViewModel, InvoicesViewModel, ItemsViewModel, OrdersViewModel,
    ReportsViewModel, SettingsViewModel, TemplatesViewModel,
};
use crate::{Api, AppState};

pub(crate) struct NavigationService;

impl NavigationService {
    pub(crate) fn init(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let api = ui.global::<Api>();

        let c = ctx.clone();
        api.on_navigate(move |page| Self::navigate(&c, page.as_str()));
        let c = ctx.clone();
        api.on_dismiss_toast(move || c.ui().global::<AppState>().set_toast_visible(false));
        let c = ctx.clone();
        api.on_confirm_accepted(move || {
            c.ui().global::<AppState>().set_confirm_visible(false);
            let action = c.pending_confirm.borrow_mut().take();
            if let Some(action) = action {
                action(&c);
            }
        });
        let c = ctx.clone();
        api.on_confirm_cancelled(move || {
            c.ui().global::<AppState>().set_confirm_visible(false);
            c.pending_confirm.borrow_mut().take();
        });
        let c = ctx.clone();
        api.on_copy_text(move |text| c.copy_text(text.as_str()));
        let c = ctx.clone();
        api.on_back(move || BackHandler::handle(&c));
        let c = ctx.clone();
        api.on_file_picked(move |i| FileService::picked(&c, i));
        let c = ctx.clone();
        api.on_file_picker_cancel(move || FileService::cancel_pick(&c));
        let c = ctx.clone();
        api.on_file_picker_up(move || {
            FileService::pick_up(&c);
        });
        let c = ctx.clone();
        api.on_file_picker_place(move |i| FileService::pick_place(&c, i));
        let c = ctx.clone();
        api.on_file_picker_here(move || FileService::pick_here(&c));
    }

    pub(crate) fn navigate(ctx: &Rc<Ctx>, page: &str) {
        Self::refresh_business_name(ctx);
        match page {
            "dashboard" => DashboardViewModel::refresh(ctx),
            "orders" => OrdersViewModel::refresh_list(ctx),
            "invoices" => InvoicesViewModel::refresh(ctx),
            "customers" => CustomersViewModel::refresh(ctx),
            "items" => ItemsViewModel::refresh(ctx),
            "templates" => TemplatesViewModel::refresh(ctx),
            "reports" => ReportsViewModel::open(ctx),
            "settings" => SettingsViewModel::refresh(ctx),
            _ => {}
        }
        ctx.ui().global::<AppState>().set_page(page.into());
    }

    pub(crate) fn refresh_business_name(ctx: &Ctx) {
        if let Ok(t) = ctx.with_conn(|c| TemplateService::new(c).get_default()) {
            ctx.ui()
                .global::<AppState>()
                .set_business_name(t.template.business.name.as_str().into());
        }
    }
}
