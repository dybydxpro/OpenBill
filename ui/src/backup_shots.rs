//! TEMPORARY: renders the backup screens off-screen to PNG files.
//! `SHOTS_DATA=<demo dir> SHOTS_OUT=<dir> cargo test -p app-ui --features desktop backup_shots -- --ignored --nocapture`

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform as SlintPlatform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::*;

struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    start: Instant,
}

impl SlintPlatform for Headless {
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
fn backup_shots() {
    let data = std::env::var("SHOTS_DATA").unwrap();
    let out = std::env::var("SHOTS_OUT").unwrap();
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless {
        window: window.clone(),
        start: Instant::now(),
    }))
    .unwrap();

    let dir = std::path::PathBuf::from(&data);
    let platform = files::Platform {
        data_dir: dir.clone(),
        files: files::FileAccess::Folder(dir.clone()),
        mobile: false,
        window_size: None,
        public_downloads: None,
        biometrics: None,
        system_files: None,
        google: None,
    };
    let app = app_core::App::open(&dir).unwrap();
    let ui = MainWindow::new().unwrap();
    ui.window().set_size(PhysicalSize::new(1280, 2200));
    let ctx = ctx::Ctx::new(app, &ui, platform);
    files::init_ui_state(&ctx);
    forms::init(&ctx);
    nav::init(&ctx);
    auth_ui::init(&ctx);
    settings_ui::init(&ctx);
    backup_ui::init(&ctx);
    ui.show().unwrap();
    auth_ui::enter_app(&ctx);
    let api = ui.global::<Api>();
    let s = ui.global::<BackupState>();

    nav::navigate(&ctx, "settings");
    shot(&window, &out, "b1-settings-fresh");

    api.invoke_backup_password_edit(true);
    s.set_new_password("short".into());
    s.set_confirm_password("short".into());
    api.invoke_backup_password_save();
    std::thread::sleep(Duration::from_millis(300));
    shot(&window, &out, "b2-password-error");

    api.invoke_schedule_frequency("daily".into());
    // Pretend Drive is connected to see that layout.
    s.set_drive_available(true);
    s.set_drive_connected(true);
    s.set_drive_account("someone@example.com".into());
    s.set_folder_status("Last backup 7 Dec 2026, 09:00. Next: 8 Dec 2026, 09:00.".into());
    s.set_drive_status("Last attempt failed: Couldn't reach Google.".into());
    s.set_drive_failed(true);
    shot(&window, &out, "b3-schedule-daily");

    s.set_drive_backups(slint::ModelRc::new(slint::VecModel::from(vec![
        DriveBackupRow {
            name: "OpenBill-auto-2026-12-07_090000.obbackup".into(),
            detail: "7 Dec 2026, 09:00 · 2.4 MB · automatic".into(),
        },
        DriveBackupRow {
            name: "OpenBill-backup-2026-12-01_181500.obbackup".into(),
            detail: "1 Dec 2026, 18:15 · 2.3 MB · saved by hand".into(),
        },
    ])));
    s.set_drive_list_visible(true);
    ui.window().set_size(PhysicalSize::new(1280, 900));
    shot(&window, &out, "b4-drive-list");
    s.set_drive_list_visible(false);

    s.set_unlock_info("This backup from 7 Dec 2026, 09:00 is encrypted. Enter the backup password that was set when it was made.".into());
    s.set_unlock_error("Wrong backup password. Use the password that was set when this backup was made.".into());
    s.set_unlock_visible(true);
    shot(&window, &out, "b5-unlock");
    s.set_unlock_visible(false);

    ui.window().set_size(PhysicalSize::new(420, 2600));
    shot(&window, &out, "b6-settings-phone");
}
