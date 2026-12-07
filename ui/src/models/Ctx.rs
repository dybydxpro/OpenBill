use app_core::services::TemplateService;
use app_core::{CoreError, DbContext};
use slint::{ComponentHandle, Timer, TimerMode, VecModel, Weak};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use crate::models::{OrderDraft, PendingPick, Platform};
use crate::{AppState, ItemRow, MainWindow};

type ConfirmAction = Box<dyn FnOnce(&Rc<Ctx>)>;

pub struct Ctx {
    pub db: RefCell<DbContext>,
    pub ui: Weak<MainWindow>,
    pub platform: Platform,

    pub pin: RefCell<String>,
    pub first_pin: RefCell<String>,
    pub reset_key: RefCell<String>,

    pub draft: RefCell<OrderDraft>,
    pub items_model: Rc<VecModel<ItemRow>>,
    pub customer_ids: RefCell<Vec<i64>>,
    pub item_choice_ids: RefCell<Vec<i64>>,
    pub template_ids: RefCell<Vec<i64>>,

    pub report_customer_ids: RefCell<Vec<i64>>,
    pub pending_confirm: RefCell<Option<ConfirmAction>>,
    pub toast_timer: Timer,
    pub pending_pick: RefCell<Option<PendingPick>>,
    pub logo: RefCell<String>,
    pub item_image: RefCell<String>,
    pub field_errors: RefCell<HashMap<String, String>>,
}

impl Ctx {
    pub fn new(db: DbContext, ui: &MainWindow, platform: Platform) -> Rc<Self> {
        Rc::new(Self {
            db: RefCell::new(db),
            ui: ui.as_weak(),
            platform,
            pin: RefCell::default(),
            first_pin: RefCell::default(),
            reset_key: RefCell::default(),
            draft: RefCell::default(),
            items_model: Rc::new(VecModel::default()),
            customer_ids: RefCell::default(),
            item_choice_ids: RefCell::default(),
            template_ids: RefCell::default(),
            report_customer_ids: RefCell::default(),
            pending_confirm: RefCell::default(),
            toast_timer: Timer::default(),
            pending_pick: RefCell::default(),
            logo: RefCell::default(),
            item_image: RefCell::default(),
            field_errors: RefCell::default(),
        })
    }

    pub fn ui(&self) -> MainWindow {
        self.ui
            .upgrade()
            .expect("main window is alive while callbacks run")
    }

    pub fn with_conn<T>(&self, f: impl FnOnce(&app_core::rusqlite::Connection) -> T) -> T {
        f(self.db.borrow().conn())
    }

    pub fn symbol(&self) -> String {
        self.with_conn(|c| {
            TemplateService::new(c)
                .get_default()
                .map(|t| t.template.settings.currency_symbol)
        })
        .unwrap_or_else(|_| "$".into())
    }

    pub fn toast(&self, kind: &str, text: impl Into<String>) {
        let ui = self.ui();
        let state = ui.global::<AppState>();
        state.set_toast_text(text.into().into());
        state.set_toast_kind(kind.into());
        state.set_toast_visible(true);
        let weak = self.ui.clone();
        let secs = if kind == "error" { 7 } else { 4 };
        self.toast_timer.start(
            TimerMode::SingleShot,
            Duration::from_secs(secs),
            move || {
                if let Some(ui) = weak.upgrade() {
                    ui.global::<AppState>().set_toast_visible(false);
                }
            },
        );
    }

    pub fn success(&self, text: impl Into<String>) {
        self.toast("success", text);
    }

    pub fn fail(&self, err: &CoreError) {
        self.toast("error", err.to_string());
    }

    pub fn confirm(
        &self,
        title: &str,
        message: &str,
        action_label: &str,
        danger: bool,
        action: impl FnOnce(&Rc<Ctx>) + 'static,
    ) {
        let ui = self.ui();
        let s = ui.global::<AppState>();
        s.set_confirm_title(title.into());
        s.set_confirm_message(message.into());
        s.set_confirm_action_label(action_label.into());
        s.set_confirm_danger(danger);
        s.set_confirm_visible(true);
        *self.pending_confirm.borrow_mut() = Some(Box::new(action));
    }

    pub fn copy_text(&self, text: &str) {
        self.ui().invoke_copy_to_clipboard(text.into());
        self.success("Copied to clipboard");
    }
}
