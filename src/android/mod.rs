//! Tudo que fala com o Android, via JNI

mod apps;
mod inputs;
mod system;

pub use apps::{launch, load, open_app_info, uninstall};
pub use inputs::{inputs, open_input};
pub use system::{animation_scale, announce, clock, font_scale, language, start_keep_alive, usage};

use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{JObject, JString, JValue};

/// NEW_TASK | TASK_ON_HOME: o "voltar" do app aberto cai no launcher
const LAUNCH_FLAGS: i32 = 0x1000_0000 | 0x0000_4000;

/// Roda `f` num frame local de JNI. Se falhar, limpa a exceção, loga e devolve `fallback`
fn guarded<T>(
    env: &mut JNIEnv,
    what: &str,
    fallback: T,
    f: impl FnOnce(&mut JNIEnv) -> Result<T>,
) -> T {
    match env.with_local_frame(16, f) {
        Ok(v) => v,
        Err(e) => {
            clear_exception(env);
            log::warn!("{what}: {e}");
            fallback
        }
    }
}

fn clear_exception(env: &mut JNIEnv) {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
}

fn jstring(env: &mut JNIEnv, obj: JObject) -> Result<String> {
    Ok(env.get_string(&JString::from(obj))?.into())
}

fn char_seq(env: &mut JNIEnv, cs: JObject) -> Result<String> {
    let s = env
        .call_method(&cs, "toString", "()Ljava/lang/String;", &[])?
        .l()?;
    jstring(env, s)
}

fn package_name(env: &mut JNIEnv, activity: &JObject) -> Result<String> {
    let s = env
        .call_method(activity, "getPackageName", "()Ljava/lang/String;", &[])?
        .l()?;
    jstring(env, s)
}

fn package_manager<'l>(env: &mut JNIEnv<'l>, activity: &JObject) -> Result<JObject<'l>> {
    env.call_method(
        activity,
        "getPackageManager",
        "()Landroid/content/pm/PackageManager;",
        &[],
    )?
    .l()
}

/// `getSystemService(name)`; nulo se a TV não tem o serviço
fn system_service<'l>(env: &mut JNIEnv<'l>, activity: &JObject, name: &str) -> Result<JObject<'l>> {
    let name = env.new_string(name)?;
    env.call_method(
        activity,
        "getSystemService",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        &[JValue::Object(&name)],
    )?
    .l()
}

fn new_intent<'l>(
    env: &mut JNIEnv<'l>,
    action: &str,
    data: Option<&JObject>,
) -> Result<JObject<'l>> {
    let action = env.new_string(action)?;
    match data {
        None => env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action)],
        ),
        Some(uri) => env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;Landroid/net/Uri;)V",
            &[JValue::Object(&action), JValue::Object(uri)],
        ),
    }
}

fn start_activity(env: &mut JNIEnv, activity: &JObject, intent: &JObject) -> Result<()> {
    env.call_method(
        intent,
        "addFlags",
        "(I)Landroid/content/Intent;",
        &[JValue::Int(LAUNCH_FLAGS)],
    )?;
    env.call_method(
        activity,
        "startActivity",
        "(Landroid/content/Intent;)V",
        &[JValue::Object(intent)],
    )?;
    Ok(())
}

fn list_size(env: &mut JNIEnv, list: &JObject) -> Result<i32> {
    env.call_method(list, "size", "()I", &[])?.i()
}

fn list_get<'l>(env: &mut JNIEnv<'l>, list: &JObject, i: i32) -> Result<JObject<'l>> {
    env.call_method(list, "get", "(I)Ljava/lang/Object;", &[JValue::Int(i)])?
        .l()
}
