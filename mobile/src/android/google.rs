//! Google Drive access through Google Play services.
//!
//! `java/.../GoogleDriveBridge.java` asks Play services for a token for the
//! Drive "files this app created" permission and reports back through its
//! native `onResult` method, implemented below. Requests can overlap (a
//! scheduled upload while the user connects), so each one has an id.

use app_ui::{GoogleAccess, GoogleTokenDone};
use jni::NativeMethod;
use jni::objects::{GlobalRef, JClass, JString, JValue};
use jni::sys::{jint, jlong};
use jni::JNIEnv;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};

use super::{dex, with_env};

const BRIDGE_CLASS: &str = "com.OpenBill.app.GoogleDriveBridge";

/// The loaded bridge class (`None` if loading failed, so we don't retry).
static BRIDGE: OnceLock<Option<GlobalRef>> = OnceLock::new();
/// Callbacks of the requests waiting for Play services, by id.
static PENDING: Mutex<Option<HashMap<i64, GoogleTokenDone>>> = Mutex::new(None);
static NEXT_ID: AtomicI64 = AtomicI64::new(1);

pub fn access() -> GoogleAccess {
    GoogleAccess { authorize, forget }
}

fn bridge() -> Option<&'static GlobalRef> {
    BRIDGE
        .get_or_init(|| {
            dex::load_class(
                BRIDGE_CLASS,
                &[NativeMethod {
                    name: "onResult".into(),
                    sig: "(JILjava/lang/String;)V".into(),
                    fn_ptr: on_result as *mut c_void,
                }],
            )
        })
        .as_ref()
}

fn authorize(interactive: bool, done: GoogleTokenDone) {
    let Some(class) = bridge() else {
        done(Err("Google sign-in isn't available in this build.".into()));
        return;
    };
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut pending) = PENDING.lock() {
        pending.get_or_insert_with(HashMap::new).insert(id, done);
    }
    let started = with_env(|env, activity| {
        env.call_static_method(
            class,
            "authorize",
            "(Landroid/app/Activity;JZ)V",
            &[
                JValue::Object(activity),
                JValue::Long(id),
                JValue::Bool(interactive.into()),
            ],
        )?;
        Ok(())
    });
    if started.is_none() {
        finish(id, Err("Couldn't start Google sign-in.".into()));
    }
}

fn forget() {
    let Some(class) = bridge() else { return };
    with_env(|env, activity| {
        env.call_static_method(
            class,
            "forget",
            "(Landroid/app/Activity;)V",
            &[JValue::Object(activity)],
        )?;
        Ok(())
    });
}

fn finish(id: i64, result: Result<String, String>) {
    let done = PENDING
        .lock()
        .ok()
        .and_then(|mut p| p.as_mut().and_then(|p| p.remove(&id)));
    if let Some(done) = done {
        done(result);
    }
}

/// `GoogleDriveBridge.onResult(long, int, String)`, called on Android's UI
/// thread. The callback only starts work on another thread.
extern "system" fn on_result(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
    code: jint,
    value: JString,
) {
    let value: String = env.get_string(&value).map(Into::into).unwrap_or_default();
    finish(
        id,
        match code {
            0 => Ok(value),
            1 => Err(String::new()),
            _ => Err(value),
        },
    );
}
