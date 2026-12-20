use std::cell::{Cell, Ref, RefCell, RefMut};
use std::marker::PhantomData;
use std::rc::Rc;

use super::globals::*;

pub trait Global: Sized + 'static {
    fn cell(store: &Store) -> &RefCell<Self>;
}

#[derive(Default)]
pub struct Store {
    pub(crate) app_state: RefCell<AppState>,
    pub(crate) auth_state: RefCell<AuthState>,
    pub(crate) dashboard_state: RefCell<DashboardState>,
    pub(crate) orders_state: RefCell<OrdersState>,
    pub(crate) order_form: RefCell<OrderForm>,
    pub(crate) order_view: RefCell<OrderView>,
    pub(crate) invoices_state: RefCell<InvoicesState>,
    pub(crate) customers_state: RefCell<CustomersState>,
    pub(crate) items_state: RefCell<ItemsState>,
    pub(crate) item_form: RefCell<ItemForm>,
    pub(crate) templates_state: RefCell<TemplatesState>,
    pub(crate) template_form: RefCell<TemplateForm>,
    pub(crate) reports_state: RefCell<ReportsState>,
    pub(crate) settings_state: RefCell<SettingsState>,
    pub(crate) forms: RefCell<Forms>,
    pub(crate) file_picker: RefCell<FilePicker>,
    pub(crate) invoice_doc: RefCell<InvoiceDoc>,
    pub(crate) backup_state: RefCell<BackupState>,
    pub(crate) theme: RefCell<Theme>,

    pub(crate) api: Api,
    pub(crate) forms_callbacks: FormsCallbacks,

    revision: Cell<u64>,
    notify: RefCell<Option<Rc<dyn Fn(u64)>>>,

    scripts: RefCell<Vec<String>>,
}

impl Store {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn revision(&self) -> u64 {
        self.revision.get()
    }

    pub(crate) fn changed(&self) {
        self.revision.set(self.revision.get() + 1);
        let notify = self.notify.borrow().clone();
        if let Some(notify) = notify {
            notify(self.revision.get());
        }
    }

    pub fn set_notify(&self, f: impl Fn(u64) + 'static) {
        *self.notify.borrow_mut() = Some(Rc::new(f));
    }

    pub fn take_scripts(&self) -> Vec<String> {
        std::mem::take(&mut *self.scripts.borrow_mut())
    }
}

pub struct Handle<T> {
    store: Rc<Store>,
    _t: PhantomData<T>,
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        Self {
            store: self.store.clone(),
            _t: PhantomData,
        }
    }
}

impl<T> Handle<T> {
    pub(crate) fn store(&self) -> &Store {
        &self.store
    }
}

impl<T: Global> Handle<T> {
    pub fn read(&self) -> Ref<'_, T> {
        T::cell(&self.store).borrow()
    }

    pub(crate) fn write_quiet(&self) -> RefMut<'_, T> {
        T::cell(&self.store).borrow_mut()
    }

    pub(crate) fn changed(&self) {
        self.store.changed();
    }

    pub fn update(&self, f: impl FnOnce(&mut T)) {
        f(&mut self.write_quiet());
        self.changed();
    }
}

thread_local! {
    static CURRENT: RefCell<Option<MainWindow>> = const { RefCell::new(None) };
}

#[derive(Clone, Default)]
pub struct MainWindow {
    store: Rc<Store>,
}

impl MainWindow {
    pub fn new() -> Self {
        let w = Self::default();
        CURRENT.with(|c| *c.borrow_mut() = Some(w.clone()));
        w
    }

    pub fn in_event_loop(f: impl FnOnce(MainWindow) + Send + 'static) -> Result<(), String> {
        super::invoke_from_event_loop(move || {
            if let Some(w) = CURRENT.with(|c| c.borrow().clone()) {
                f(w);
            }
        })
    }

    pub fn global<T>(&self) -> Handle<T> {
        Handle {
            store: self.store.clone(),
            _t: PhantomData,
        }
    }

    pub fn store(&self) -> &Rc<Store> {
        &self.store
    }

    pub fn run_script(&self, script: impl Into<String>) {
        self.store.scripts.borrow_mut().push(script.into());
        self.store.changed();
    }

    pub fn invoke_copy_to_clipboard(&self, text: SharedString) {
        let quoted = serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".into());
        self.run_script(format!(
            "(async()=>{{const t={quoted};try{{await navigator.clipboard.writeText(t)}}catch(e){{const a=document.createElement('textarea');a.value=t;document.body.appendChild(a);a.select();document.execCommand('copy');a.remove()}}}})()"
        ));
    }
}

use super::SharedString;
