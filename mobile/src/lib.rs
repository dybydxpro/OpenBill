//! OpenBill for phones and tablets.
//!
//! The UI and business logic are shared with the desktop app (`app-ui`,
//! `app-core`); this crate only provides the platform entry points and decides
//! where data and exported files live:
//!
//! | Platform | Database                                | Exports / imports (user-visible)            |
//! |----------|-----------------------------------------|---------------------------------------------|
//! | Android  | app-private internal storage            | `Android/data/com.OpenBill.app/files/OpenBill` |
//! | iOS      | `Library/Application Support/OpenBill` | `Documents/OpenBill` (Files app → On My iPhone → OpenBill) |

use app_ui::{Biometrics, FileAccess, GoogleAccess, Platform, PublicDownloads, SystemFiles};
use std::path::PathBuf;

/// Opens the database in `data_dir` and runs the app until it exits.
/// `export_dir` is where invoices, reports and backups are written, and where
/// files to import or restore are picked from.
/// `biometrics` enables fingerprint / face unlock (Android).
/// `system_files` is the OS file picker (Android): it picks logos and saves
/// invoices where the user chooses.
/// `google` is Google Drive access through the system (Android).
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
    let app = app_core::App::open(&platform.data_dir)?;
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
