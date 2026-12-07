use jni::NativeMethod;
use jni::objects::{GlobalRef, JClass, JValue};

use super::with_env;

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
