use app_ui::PublicDownloads;
use jni::objects::{JObject, JValue};
use std::path::{Path, PathBuf};

mod biometric;
mod dex;
mod google;
mod picker;

const PACKAGE: &str = "com.OpenBill.app";
const DOWNLOAD_DIR: &str = "/storage/emulated/0/Download";

pub fn main() {
    let internal = app_dir("getFilesDir", "()Ljava/io/File;", false)
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp/OpenBill"));
    let data_dir = app_dir(
        "getExternalFilesDir",
        "(Ljava/lang/String;)Ljava/io/File;",
        true,
    )
    .unwrap_or_else(|| internal.clone());
    let export_dir = data_dir.join("OpenBill");
    if data_dir != internal {
        migrate_database(&internal, &data_dir);
    }

    let crash_log = data_dir.join("crash.log");
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&crash_log, format!("{info}\n"));
    }));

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

fn migrate_database(old_dir: &Path, new_dir: &Path) {
    let name = app_core::DbContext::DB_FILE;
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

fn app_dir(method: &str, sig: &str, null_arg: bool) -> Option<PathBuf> {
    with_env(|env, activity| {
        let null = JObject::null();
        let args: &[JValue] = if null_arg {
            &[JValue::Object(&null)]
        } else {
            &[]
        };
        let file = env.call_method(activity, method, sig, args)?.l()?;
        if file.is_null() {
            return Ok(None);
        }
        let path = env
            .call_method(&file, "getAbsolutePath", "()Ljava/lang/String;", &[])?
            .l()?;
        let path: String = env.get_string(&path.into())?.into();
        Ok(Some(PathBuf::from(path)))
    })
    .flatten()
}

fn with_env<R>(f: impl FnOnce(&mut jni::JNIEnv, &JObject) -> jni::errors::Result<R>) -> Option<R> {
    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };
    let result = f(&mut env, &activity);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    result.ok()
}

fn has_access() -> bool {
    let manager = with_env(|env, _| {
        env.call_static_method(
            "android/os/Environment",
            "isExternalStorageManager",
            "()Z",
            &[],
        )?
        .z()
    });
    if manager == Some(true) {
        return true;
    }
    let probe = Path::new(DOWNLOAD_DIR).join(".OpenBill-probe");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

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
            &[JValue::Int(0x1000_0000)],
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
