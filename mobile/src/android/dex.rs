//! The app's Java helpers (`java/`), compiled into the APK by Gradle
//! (`mobile/android`).
//!
//! Threads that Rust attaches to the JVM only see system classes through
//! `FindClass`, so the helpers are loaded through the activity's class loader.

use jni::NativeMethod;
use jni::objects::{GlobalRef, JClass, JValue};

use super::with_env;

/// Loads the helper class `name` (e.g. `com.OpenBill.app.BiometricBridge`)
/// and registers its native methods. `None` if that fails.
pub fn load_class(name: &str, natives: &[NativeMethod]) -> Option<GlobalRef> {
    with_env(|env, activity| {
        let loader = env
            .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let name = env.new_string(name)?;
        let class: JClass = env
            .call_method(
                &loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&name)],
            )?
            .l()?
            .into();
        if !natives.is_empty() {
            env.register_native_methods(&class, natives)?;
        }
        env.new_global_ref(class)
    })
}
