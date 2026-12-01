//! The app's Java helpers (`java/`), compiled to a .dex by `build.rs`.
//!
//! The app is a NativeActivity with no Java code in the APK, so the .dex is
//! embedded here and loaded with `InMemoryDexClassLoader` the first time a
//! helper is needed.

use jni::objects::{GlobalRef, JClass, JObject, JValue};
use jni::{JNIEnv, NativeMethod};
use std::sync::OnceLock;

use super::with_env;

static DEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/classes.dex"));

/// Loader of the embedded .dex (`None` if loading failed, so we don't retry).
static LOADER: OnceLock<Option<GlobalRef>> = OnceLock::new();

/// Loads the helper class `name` (e.g. `com.openbilling.app.BiometricBridge`)
/// and registers its native methods. `None` if that fails.
pub fn load_class(name: &str, natives: &[NativeMethod]) -> Option<GlobalRef> {
    let loader = LOADER
        .get_or_init(|| with_env(|env, activity| new_loader(env, activity)))
        .as_ref()?;
    with_env(|env, _| {
        let name = env.new_string(name)?;
        let class: JClass = env
            .call_method(
                loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&name)],
            )?
            .l()?
            .into();
        env.register_native_methods(&class, natives)?;
        env.new_global_ref(class)
    })
}

fn new_loader(env: &mut JNIEnv, activity: &JObject) -> jni::errors::Result<GlobalRef> {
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
    env.new_global_ref(loader)
}
