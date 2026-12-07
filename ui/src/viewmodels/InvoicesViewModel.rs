use app_core::services::InvoiceService;
use slint::ComponentHandle;
use std::rc::Rc;

use crate::libraries::ViewMapper;
use crate::models::Ctx;
use crate::viewmodels::OrdersViewModel;
use crate::{Api, InvoicesState};

pub(crate) struct InvoicesViewModel;

impl InvoicesViewModel {
    pub(crate) fn init(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let api = ui.global::<Api>();
        let c = ctx.clone();
        api.on_invoices_search(move || Self::refresh(&c));
        let c = ctx.clone();
        api.on_open_latest(move |invoice_id| {
            match c.with_conn(|conn| InvoiceService::new(conn).latest_version_id(invoice_id as i64))
            {
                Ok(vid) => OrdersViewModel::open_version(&c, vid),
                Err(e) => c.fail(&e),
            }
        });
        let c = ctx.clone();
        api.on_download_latest(move |invoice_id| {
            match c.with_conn(|conn| InvoiceService::new(conn).latest_version_id(invoice_id as i64))
            {
                Ok(vid) => OrdersViewModel::download_version(&c, vid),
                Err(e) => c.fail(&e),
            }
        });
    }

    pub(crate) fn refresh(ctx: &Rc<Ctx>) {
        let ui_ = ctx.ui();
        let s = ui_.global::<InvoicesState>();
        let search = s.get_search().to_string();
        match ctx.with_conn(|c| InvoiceService::new(c).list(&search)) {
            Ok(list) => {
                let sym = ctx.symbol();
                s.set_rows(ViewMapper::model(
                    list.iter()
                        .map(|i| ViewMapper::invoice_row(i, &sym))
                        .collect(),
                ));
            }
            Err(e) => ctx.fail(&e),
        }
    }
}
