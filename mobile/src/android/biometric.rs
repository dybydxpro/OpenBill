//! Fingerprint / face unlock through Android's BiometricPrompt.
//!
//! BiometricPrompt reports through a Java callback class, and this app has no
//! Java code (NativeActivity). So `java/.../BiometricBridge.java` is compiled
//! to a .dex by `build.rs`, embedded here, and loaded with
//! `InMemoryDexClassLoader` the first time it is needed. Its native
//! `onResult` method is implemented below.

use app_ui::{BiometricDone, BiometricResult, Biometrics};
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::jint;
use jni::{JNIEnv, NativeMethod};
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use super::with_env;

static DEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/classes.dex"));
const BRIDGE_CLASS: &str = "com.openbilling.app.BiometricBridge";

/// The loaded bridge class (`None` if loading failed, so we don't retry).
static BRIDGE: OnceLock<Option<GlobalRef>> = OnceLock::new();
/// Callback of the prompt that is currently open.
static PENDING: Mutex<Option<BiometricDone>> = Mutex::new(None);

pub fn biometrics() -> Biometrics {
    Biometrics {
        available,
        authenticate,
    }
}

fn bridge() -> Option<&'static GlobalRef> {
    BRIDGE
        .get_or_init(|| with_env(|env, activity| load_bridge(env, activity)))
        .as_ref()
}

fn load_bridge(env: &mut JNIEnv, activity: &JObject) -> jni::errors::Result<GlobalRef> {
    // SAFETY: DEX is static, lives for the whole program and is never written.
    let buffer = unsafe { env.new_direct_byte_buffer(DEX.as_ptr() as *mut u8, DEX.len())? };
    let parent = env
        .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let loader = env.new_object(
        "dalvik/system/InMemoryDexClassLoader",
        "(Ljava/nio/ByteBuffer;Ljava/lang/ClassLoader;)V",
        &[JValue::Object(&buffer), JValue::Object(&parent)],
    )?;
    let name = env.new_string(BRIDGE_CLASS)?;
    let class: JClass = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?
        .into();
    env.register_native_methods(
        &class,
        &[NativeMethod {
            name: "onResult".into(),
            sig: "(ILjava/lang/String;)V".into(),
            fn_ptr: on_result as *mut c_void,
        }],
    )?;
    env.new_global_ref(class)
}

fn available() -> bool {
    let Some(class) = bridge() else {
        return false;
    };
    with_env(|env, activity| {
        env.call_static_method(
            class,
            "isAvailable",
            "(Landroid/app/Activity;)Z",
            &[JValue::Object(activity)],
        )?
        .z()
    })
    .unwrap_or(false)
}

fn authenticate(title: &str, subtitle: &str, cancel: &str, done: BiometricDone) {
    let Some(class) = bridge() else {
        done(BiometricResult::Error(
            "Biometric unlock isn't available on this device.".into(),
        ));
        return;
    };
    // A previous prompt that never reported back counts as cancelled.
    let previous = PENDING.lock().ok().and_then(|mut p| p.replace(done));
    if let Some(previous) = previous {
        previous(BiometricResult::Cancelled);
    }

    let shown = with_env(|env, activity| {
        let title = env.new_string(title)?;
        let subtitle = env.new_string(subtitle)?;
        let cancel = env.new_string(cancel)?;
        env.call_static_method(
            class,
            "authenticate",
            "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            &[
                JValue::Object(activity),
                JValue::Object(&title),
                JValue::Object(&subtitle),
                JValue::Object(&cancel),
            ],
        )?;
        Ok(())
    });
    if shown.is_none() {
        finish(BiometricResult::Error(
            "Couldn't open the biometric prompt. Use your PIN.".into(),
        ));
    }
}

fn finish(result: BiometricResult) {
    let done = PENDING.lock().ok().and_then(|mut p| p.take());
    if let Some(done) = done {
        done(result);
    }
}

/// `BiometricBridge.onResult(int, String)`, called on Android's UI thread.
extern "system" fn on_result(mut env: JNIEnv, _class: JClass, code: jint, message: JString) {
    let message: String = env
        .get_string(&message)
        .map(Into::into)
        .unwrap_or_default();
    finish(match code {
        0 => BiometricResult::Success,
        1 => BiometricResult::Cancelled,
        3 => BiometricResult::Interrupted,
        _ => BiometricResult::Error(message),
    });
}
