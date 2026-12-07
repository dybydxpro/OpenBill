use app_ui::{Biometrics, FileAccess, GoogleAccess, Platform, PublicDownloads, SystemFiles};
use std::path::PathBuf;

pub fn run(
    data_dir: PathBuf,
    export_dir: PathBuf,
    window_size: Option<(f32, f32)>,
    public_downloads: Option<PublicDownloads>,
    biometrics: Option<Biometrics>,
    system_files: Option<SystemFiles>,
    google: Option<GoogleAccess>,
) -> Result<(), Box<dyn std::error::Error>> {
    let platform = Platform {
        data_dir,
        files: FileAccess::Folder(export_dir),
        mobile: true,
        window_size,
        public_downloads,
        biometrics,
        system_files,
        google,
    };
    let app = app_core::DbContext::open(&platform.data_dir)?;
    app_ui::run(platform, app)?;
    Ok(())
}

#[cfg(target_os = "android")]
mod android;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    android::main(app);
}
