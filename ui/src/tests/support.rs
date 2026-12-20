use std::rc::Rc;

use crate::bridge::{Api, AppState, AuthState, MainWindow, Timer};
use crate::models::{Ctx, FileAccess, Platform};

pub(crate) const PIN: &str = "135790";

pub(crate) struct TestApp {
    pub ctx: Rc<Ctx>,
    _dir: tempfile::TempDir,
}

impl TestApp {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let platform = Platform {
            data_dir: dir.path().to_path_buf(),
            files: FileAccess::Folder(dir.path().join("exports")),
            mobile: false,
            window_size: None,
            public_downloads: None,
            biometrics: None,
            system_files: None,
            google: None,
        };
        let db = app_core::DbContext::open(&platform.data_dir).expect("database");
        let ctx = crate::start(platform, db);
        Self { ctx, _dir: dir }
    }

    pub fn signed_in() -> Self {
        let app = Self::new();
        app.type_pin(PIN);
        app.type_pin(PIN);
        app.ui().global::<AuthState>().set_key_saved(true);
        app.api().invoke_auth_continue();
        assert_eq!(app.ui().global::<AppState>().get_screen(), "app");
        app
    }

    pub fn ui(&self) -> MainWindow {
        self.ctx.ui()
    }

    pub fn api(&self) -> crate::bridge::Handle<Api> {
        self.ui().global::<Api>()
    }

    pub fn type_pin(&self, pin: &str) {
        for d in pin.chars() {
            self.api().invoke_pin_key(d.to_string());
        }
        Timer::run_single_shots();
    }

    pub fn field_error(&self, key: &str) -> String {
        self.ctx
            .field_errors
            .borrow()
            .get(key)
            .cloned()
            .unwrap_or_default()
    }

    pub fn page(&self) -> String {
        self.ui().global::<AppState>().get_page()
    }
}
