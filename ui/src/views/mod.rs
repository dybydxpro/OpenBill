use dioxus::prelude::*;
use futures_util::StreamExt;
use std::path::PathBuf;
use std::rc::Rc;

use crate::bridge::{AppState, MainWindow, Theme, UiQueue};
use crate::models::Ctx;

#[path = "Icons.rs"]
mod icons;
#[path = "Shell.rs"]
mod shell;
#[path = "Widgets.rs"]
mod widgets;

#[path = "screens/mod.rs"]
mod screens;

pub(crate) const STYLES: &str = include_str!("../../assets/tailwind.out.css");

const _: () = assert!(
    !STYLES.is_empty(),
    "ui/assets/tailwind.out.css is empty: run `npm run css` in ui/ before building"
);

#[derive(Clone, Copy)]
struct Revision(Signal<u64>);

pub(crate) fn use_ui() -> MainWindow {
    let rev = use_context::<Revision>();
    let _ = (rev.0)();
    use_context::<Rc<Ctx>>().ui()
}

pub(crate) fn launch(window_size: Option<(f32, f32)>, data_dir: PathBuf) {
    let head = format!(
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content\"><style>{STYLES}</style>"
    );

    #[cfg(feature = "desktop")]
    {
        use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
        let (w, h) = window_size.unwrap_or((1280.0, 820.0));
        let window = WindowBuilder::new()
            .with_title("OpenBill")
            .with_inner_size(LogicalSize::new(w as f64, h as f64))
            .with_min_inner_size(LogicalSize::new(360.0, 560.0));
        let window = match app_icon() {
            Some(icon) => window.with_window_icon(Some(icon)),
            None => window,
        };
        let config = Config::new()
            .with_window(window)
            .with_menu(None)
            .with_data_directory(data_dir.join("webview"))
            .with_background_color((233, 236, 239, 255))
            .with_custom_head(head);
        dioxus::LaunchBuilder::desktop()
            .with_cfg(config)
            .launch(App);
    }

    #[cfg(all(feature = "mobile", not(feature = "desktop")))]
    {
        let _ = (window_size, data_dir);
        let config = dioxus::mobile::Config::new().with_custom_head(head);
        dioxus::LaunchBuilder::mobile().with_cfg(config).launch(App);
    }

    #[cfg(not(any(feature = "desktop", feature = "mobile")))]
    {
        let _ = (window_size, data_dir, head);
        panic!("app-ui needs the \"desktop\" or \"mobile\" feature to open a window");
    }
}

#[cfg(feature = "desktop")]
fn app_icon() -> Option<dioxus::desktop::tao::window::Icon> {
    let rgba = include_bytes!("../../assets/app-icon-32.rgba").to_vec();
    dioxus::desktop::tao::window::Icon::from_rgba(rgba, 32, 32).ok()
}

pub(crate) const APP_ICON: &str = concat!(
    "data:image/png;base64,",
    include_str!("../../assets/app-icon-76.b64")
);

#[component]
fn App() -> Element {
    let ctx = use_hook(|| {
        let (platform, db) = crate::take_startup();
        crate::start(platform, db)
    });
    let revision = use_signal(|| 0u64);
    use_hook(|| {
        ctx.ui().store().set_notify(move |r| {
            let mut revision = revision;
            revision.set(r);
        });
    });
    use_context_provider(|| Revision(revision));
    use_context_provider(|| ctx.clone());

    use_hook(|| {
        if let Some(mut jobs) = UiQueue::receiver() {
            spawn(async move {
                while let Some(job) = jobs.next().await {
                    job();
                }
            });
        }
    });

    #[cfg(target_os = "android")]
    {
        let back_ui = ctx.ui();
        use_hook(move || {
            spawn(async move {
                let mut back = document::eval("window.__obBack = () => dioxus.send(true);");
                while let Ok(true) = back.recv::<bool>().await {
                    if !back_ui.global::<crate::bridge::Api>().invoke_back() {
                        document::eval("OpenBillAndroid.exit()");
                    }
                }
            });
        });
    }

    let ui = ctx.ui();
    let rev = revision();
    let scripts_ui = ui.clone();
    use_effect(move || {
        let _ = revision();
        for script in scripts_ui.store().take_scripts() {
            document::eval(&script);
        }
    });

    let app = ui.global::<AppState>();
    let theme = ui.global::<Theme>().get_mode();
    let touch = if app.get_mobile() { "touch" } else { "" };
    let screen = app.get_screen();
    let _ = rev;

    rsx! {
        div {
            id: "ob-root",
            "data-theme": "{theme}",
            class: "backdrop relative flex h-full flex-col overflow-hidden text-text {touch}",
            style: "padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left)",
            div { class: "relative min-h-0 flex-1",
                if screen == "auth" {
                    screens::auth::AuthScreen {}
                } else {
                    shell::Shell {}
                }
                screens::Dialogs {}
                shell::Toast {}
            }
        }
    }
}
