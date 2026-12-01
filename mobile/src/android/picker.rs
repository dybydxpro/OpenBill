//! The system file picker and "Save as" screen (Storage Access Framework).
//!
//! `java/.../FilePickerBridge.java` opens them and reports back through its
//! native `onResult` method, implemented below. A chosen file is copied into
//! the app's cache, so the UI reads it like any other file, and no storage
//! permission is needed.

use app_ui::{SystemFileDone, SystemFileResult, SystemFiles};
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::jint;
use jni::{JNIEnv, NativeMethod};
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use super::{dex, with_env};

const BRIDGE_CLASS: &str = "com.openbilling.app.FilePickerBridge";

/// The loaded bridge class (`None` if loading failed, so we don't retry).
static BRIDGE: OnceLock<Option<GlobalRef>> = OnceLock::new();
/// Callback of the dialog that is open now.
static PENDING: Mutex<Option<SystemFileDone>> = Mutex::new(None);

pub fn system_files() -> SystemFiles {
    SystemFiles { open, save }
}

fn bridge() -> Option<&'static GlobalRef> {
    BRIDGE
        .get_or_init(|| {
            dex::load_class(
                BRIDGE_CLASS,
                &[NativeMethod {
                    name: "onResult".into(),
                    sig: "(ILjava/lang/String;)V".into(),
                    fn_ptr: on_result as *mut c_void,
                }],
            )
        })
        .as_ref()
}

fn open(mime_types: &[&str], done: SystemFileDone) {
    show(done, |env, activity, class| {
        let types =
            env.new_object_array(mime_types.len() as i32, "java/lang/String", JObject::null())?;
        for (i, mime) in mime_types.iter().enumerate() {
            let mime = env.new_string(mime)?;
            env.set_object_array_element(&types, i as i32, mime)?;
        }
        env.call_static_method(
            class,
            "open",
            "(Landroid/app/Activity;[Ljava/lang/String;)V",
            &[JValue::Object(activity), JValue::Object(&types)],
        )?;
        Ok(())
    });
}

fn save(file_name: &str, mime_type: &str, bytes: &[u8], done: SystemFileDone) {
    show(done, |env, activity, class| {
        let name = env.new_string(file_name)?;
        let mime = env.new_string(mime_type)?;
        let bytes = env.byte_array_from_slice(bytes)?;
        env.call_static_method(
            class,
            "save",
            "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;[B)V",
            &[
                JValue::Object(activity),
                JValue::Object(&name),
                JValue::Object(&mime),
                JValue::Object(&bytes),
            ],
        )?;
        Ok(())
    });
}

/// Remembers `done`, then opens the dialog with `start`.
fn show(
    done: SystemFileDone,
    start: impl FnOnce(&mut JNIEnv, &JObject, &GlobalRef) -> jni::errors::Result<()>,
) {
    let Some(class) = bridge() else {
        done(SystemFileResult::Error(
            "The system file picker isn't available.".into(),
        ));
        return;
    };
    // A dialog that never reported back counts as cancelled.
    let previous = PENDING.lock().ok().and_then(|mut p| p.replace(done));
    if let Some(previous) = previous {
        previous(SystemFileResult::Cancelled);
    }
    if with_env(|env, activity| start(env, activity, class)).is_none() {
        finish(SystemFileResult::Error(
            "Couldn't open the system file picker.".into(),
        ));
    }
}

fn finish(result: SystemFileResult) {
    let done = PENDING.lock().ok().and_then(|mut p| p.take());
    if let Some(done) = done {
        done(result);
    }
}

/// `FilePickerBridge.onResult(int, String)`, called on Android's UI thread or
/// on the bridge's copy thread.
extern "system" fn on_result(mut env: JNIEnv, _class: JClass, code: jint, value: JString) {
    let value: String = env.get_string(&value).map(Into::into).unwrap_or_default();
    finish(match code {
        0 => SystemFileResult::Done(value),
        1 => SystemFileResult::Cancelled,
        _ => SystemFileResult::Error(value),
    });
}
