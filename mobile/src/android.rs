//! Android specifics: where data lives, the shared Download folder, the
//! one-time "All files access" request that lets us write there, and the
//! system file picker and Google Drive sign-in.
//!
//! * Data (database): `Android/data/com.OpenBill.app/files` in internal
//!   storage. Older versions kept it in app-private storage; it is copied over
//!   on first start.
//! * Invoices: saved through the system "Save as" screen, where the user
//!   chooses the folder. Logos come from the system file picker.
//! * Other downloaded files (backups, reports): the shared `Download` folder.
//!   Android only allows that with "All files access", so until the user
//!   grants it files go to the app folder instead.

use app_ui::PublicDownloads;
use jni::objects::{JObject, JValue};
use slint::android::AndroidApp;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

mod biometric;
mod dex;
mod google;
mod picker;

const PACKAGE: &str = "com.OpenBill.app";
const DOWNLOAD_DIR: &str = "/storage/emulated/0/Download";

static APP: OnceLock<AndroidApp> = OnceLock::new();

pub fn main(app: AndroidApp) {
    let internal = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp/OpenBill"));
    let data_dir = app
        .external_data_path()
        .unwrap_or_else(|| internal.clone());
    let export_dir = data_dir.join("OpenBill");
    if data_dir != internal {
        migrate_database(&internal, &data_dir);
    }

    // Panics are written next to the database; pull them with
    // `adb shell cat /sdcard/Android/data/com.OpenBill.app/files/crash.log`.
    let crash_log = data_dir.join("crash.log");
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&crash_log, format!("{info}\n"));
    }));

    let _ = APP.set(app.clone());
    slint::android::init(app).expect("failed to initialise the Slint Android backend");

    let downloads = PublicDownloads {
        dir: PathBuf::from(DOWNLOAD_DIR),
        has_access,
        request_access,
    };
    let biometrics = Some(biometric::biometrics());
    let system_files = Some(picker::system_files());
    let google = Some(google::access());
    if let Err(e) = crate::run(
        data_dir.clone(),
        export_dir,
        None,
        Some(downloads),
        biometrics,
        system_files,
        google,
    ) {
        let _ = std::fs::write(data_dir.join("startup-error.log"), e.to_string());
    }
}

/// Copies a database left in the old private folder to the new location (once).
fn migrate_database(old_dir: &Path, new_dir: &Path) {
    let name = app_core::DB_FILE;
    let (old, new) = (old_dir.join(name), new_dir.join(name));
    if !old.exists() || new.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(new_dir);
    if std::fs::copy(&old, &new).is_err() {
        let _ = std::fs::remove_file(&new);
        return;
    }
    for suffix in ["-wal", "-shm"] {
        let side = old_dir.join(format!("{name}{suffix}"));
        if side.exists() {
            let _ = std::fs::copy(&side, new_dir.join(format!("{name}{suffix}")));
        }
    }
    let _ = std::fs::rename(&old, old_dir.join(format!("{name}.migrated")));
}

/// Runs `f` on the JVM with the current activity.
fn with_env<R>(
    f: impl FnOnce(&mut jni::JNIEnv, &JObject) -> jni::errors::Result<R>,
) -> Option<R> {
    let app = APP.get()?;
    // SAFETY: the pointers come from the running Android activity and stay valid.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    let result = f(&mut env, &activity);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    result.ok()
}

/// True when we may write to the shared Download folder.
fn has_access() -> bool {
    let manager = with_env(|env, _| {
        env.call_static_method("android/os/Environment", "isExternalStorageManager", "()Z", &[])?
            .z()
    });
    if manager == Some(true) {
        return true;
    }
    // Android 10 and older: plain storage permission, so just try.
    let probe = Path::new(DOWNLOAD_DIR).join(".OpenBill-probe");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

/// Opens Settings > "All files access" for this app.
fn request_access() {
    with_env(|env, activity| {
        let uri_text = env.new_string(format!("package:{PACKAGE}"))?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&uri_text)],
            )?
            .l()?;
        let action = env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;Landroid/net/Uri;)V",
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        env.call_method(
            &intent,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(0x1000_0000)], // FLAG_ACTIVITY_NEW_TASK
        )?;
        env.call_method(
            activity,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    });
}
