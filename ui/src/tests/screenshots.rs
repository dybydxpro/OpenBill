use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::models::{Ctx, FileAccess};
use crate::services::{FileService, NavigationService};
use crate::viewmodels::{
    AuthViewModel, CustomersViewModel, DashboardViewModel, FormsViewModel, InvoicesViewModel,
    ItemsViewModel, OrdersViewModel, ReportsViewModel, SettingsViewModel, TemplatesViewModel,
};
use crate::*;

struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    start: Instant,
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }
}

fn shot(window: &MinimalSoftwareWindow, out: &str, name: &str) {
    for _ in 0..5 {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(Duration::from_millis(60));
    }
    window.request_redraw();
    let size = window.size();
    let (w, h) = (size.width as usize, size.height as usize);
    let mut buf = vec![Rgb8Pixel::default(); w * h];
    window.draw_if_needed(|r| {
        r.render(&mut buf, w);
    });
    let raw: Vec<u8> = buf.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::RgbImage::from_raw(w as u32, h as u32, raw)
        .unwrap()
        .save(format!("{out}/{name}.png"))
        .unwrap();
    println!("saved {name}");
}

#[test]
#[ignore]
fn shots() {
    let data = std::env::var("SHOTS_DATA").unwrap();
    let out = std::env::var("SHOTS_OUT").unwrap();
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless {
        window: window.clone(),
        start: Instant::now(),
    }))
    .unwrap();

    let dir = std::path::PathBuf::from(&data);
    let platform = crate::Platform {
        data_dir: dir.clone(),
        files: FileAccess::Folder(dir.clone()),
        mobile: false,
        window_size: None,
        public_downloads: None,
        biometrics: None,
        system_files: None,
        google: None,
    };
    let app = app_core::DbContext::open(&dir).unwrap();
    let ui = MainWindow::new().unwrap();
    ui.window().set_size(PhysicalSize::new(1280, 900));
    let ctx = Ctx::new(app, &ui, platform);
    FileService::init_ui_state(&ctx);
    FormsViewModel::init(&ctx);
    NavigationService::init(&ctx);
    AuthViewModel::init(&ctx);
    DashboardViewModel::init(&ctx);
    OrdersViewModel::init(&ctx);
    InvoicesViewModel::init(&ctx);
    CustomersViewModel::init(&ctx);
    ItemsViewModel::init(&ctx);
    TemplatesViewModel::init(&ctx);
    ReportsViewModel::init(&ctx);
    SettingsViewModel::init(&ctx);
    ui.show().unwrap();
    AuthViewModel::enter_app(&ctx);
    let api = ui.global::<Api>();

    NavigationService::navigate(&ctx, "items");
    shot(&window, &out, "01-items");

    let first = ui.global::<ItemsState>().get_rows();
    let id = slint::Model::row_data(&first, 0).unwrap().id;
    api.invoke_edit_item(id);
    shot(&window, &out, "02-item-edit");

    api.invoke_new_batch();
    shot(&window, &out, "03-batch-dialog");
    api.invoke_batch_cancel();

    api.invoke_new_item();
    shot(&window, &out, "04-new-item");

    api.invoke_new_order();
    let form = ui.global::<OrderForm>();
    form.set_customer_search("0773".into());
    api.invoke_order_customer_search();
    api.invoke_order_item_chosen(0, 1);
    api.invoke_order_add_item();
    api.invoke_order_item_chosen(1, 2);
    api.invoke_order_batch_chosen(1, 1);
    shot(&window, &out, "05-order-edit");
    println!(
        "customers={:?} index={}",
        slint::Model::iter(&form.get_customers()).collect::<Vec<_>>(),
        form.get_customer_index()
    );

    api.invoke_order_item_edited(0, "quantity".into(), "500".into());
    form.set_status_index(1);
    api.invoke_order_save();
    shot(&window, &out, "06-order-stock-error");

    api.invoke_order_item_edited(0, "quantity".into(), "3".into());
    api.invoke_order_save();
    shot(&window, &out, "07-order-view");
    api.invoke_edit_item(id);
    shot(&window, &out, "08-item-after-sale");

    ui.window().set_size(PhysicalSize::new(420, 900));
    api.invoke_new_order();
    api.invoke_order_item_chosen(0, 1);
    shot(&window, &out, "09-order-edit-phone");
    NavigationService::navigate(&ctx, "items");
    shot(&window, &out, "10-items-phone");
}
