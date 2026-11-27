//! Configurações e serviços do sistema

use std::collections::HashMap;

use jni::JNIEnv;
use jni::objects::{JObject, JObjectArray, JValue};

use super::{guarded, jstring, package_name, system_service};

pub fn font_scale(env: &mut JNIEnv, activity: &JObject) -> f32 {
    guarded(env, "fontScale", 1.0, |env| {
        let res = env
            .call_method(
                activity,
                "getResources",
                "()Landroid/content/res/Resources;",
                &[],
            )?
            .l()?;
        let cfg = env
            .call_method(
                &res,
                "getConfiguration",
                "()Landroid/content/res/Configuration;",
                &[],
            )?
            .l()?;
        env.get_field(&cfg, "fontScale", "F")?.f()
    })
}

/// Escala de animação do sistema. 0 = "remover animações" (acessibilidade)
pub fn animation_scale(env: &mut JNIEnv, activity: &JObject) -> f32 {
    guarded(env, "escala de animação", 1.0, |env| {
        let cr = env
            .call_method(
                activity,
                "getContentResolver",
                "()Landroid/content/ContentResolver;",
                &[],
            )?
            .l()?;
        let key = env.new_string("animator_duration_scale")?;
        env.call_static_method(
            "android/provider/Settings$Global",
            "getFloat",
            "(Landroid/content/ContentResolver;Ljava/lang/String;F)F",
            &[
                JValue::Object(&cr),
                JValue::Object(&key),
                JValue::Float(1.0),
            ],
        )?
        .f()
    })
}

pub fn clock(env: &mut JNIEnv, activity: &JObject) -> String {
    guarded(env, "relógio", String::new(), |env| {
        let fmt = env
            .call_static_method(
                "android/text/format/DateFormat",
                "getTimeFormat",
                "(Landroid/content/Context;)Ljava/text/DateFormat;",
                &[JValue::Object(activity)],
            )?
            .l()?;
        let now = env.new_object("java/util/Date", "()V", &[])?;
        let s = env
            .call_method(
                &fmt,
                "format",
                "(Ljava/util/Date;)Ljava/lang/String;",
                &[JValue::Object(&now)],
            )?
            .l()?;
        jstring(env, s)
    })
}

/// Idioma do sistema ("pt", "en"...)
pub fn language(env: &mut JNIEnv) -> String {
    guarded(env, "idioma", "en".into(), |env| {
        let loc = env
            .call_static_method(
                "java/util/Locale",
                "getDefault",
                "()Ljava/util/Locale;",
                &[],
            )?
            .l()?;
        let s = env
            .call_method(&loc, "getLanguage", "()Ljava/lang/String;", &[])?
            .l()?;
        jstring(env, s)
    })
}

/// Último uso de cada app (ms), inclusive fora do launcher
/// Precisa da permissão de uso (o build.ps1 libera via adb); sem ela, vazio
pub fn usage(env: &mut JNIEnv, activity: &JObject) -> HashMap<String, i64> {
    guarded(env, "estatísticas de uso", HashMap::new(), |env| {
        let mut out = HashMap::new();
        let usm = system_service(env, activity, "usagestats")?;
        if usm.is_null() {
            return Ok(out);
        }
        let now = env
            .call_static_method("java/lang/System", "currentTimeMillis", "()J", &[])?
            .j()?;
        const DAYS_60: i64 = 60 * 24 * 3600 * 1000;
        let map = env
            .call_method(
                &usm,
                "queryAndAggregateUsageStats",
                "(JJ)Ljava/util/Map;",
                &[JValue::Long(now - DAYS_60), JValue::Long(now)],
            )?
            .l()?;
        let values = env
            .call_method(&map, "values", "()Ljava/util/Collection;", &[])?
            .l()?;
        let arr = JObjectArray::from(
            env.call_method(&values, "toArray", "()[Ljava/lang/Object;", &[])?
                .l()?,
        );
        for i in 0..env.get_array_length(&arr)? {
            env.with_local_frame(4, |env| -> jni::errors::Result<()> {
                let st = env.get_object_array_element(&arr, i)?;
                let t = env.call_method(&st, "getLastTimeUsed", "()J", &[])?.j()?;
                let pkg = env
                    .call_method(&st, "getPackageName", "()Ljava/lang/String;", &[])?
                    .l()?;
                out.insert(jstring(env, pkg)?, t);
                Ok(())
            })?;
        }
        Ok(out)
    })
}

/// Fala `text` no leitor de tela, se ligado (a tela é feita de pixels, ele não tem o que ler)
pub fn announce(env: &mut JNIEnv, activity: &JObject, text: &str) {
    guarded(env, "announce", (), |env| {
        let am = system_service(env, activity, "accessibility")?;
        if am.is_null() || !env.call_method(&am, "isEnabled", "()Z", &[])?.z()? {
            return Ok(());
        }
        const TYPE_ANNOUNCEMENT: i32 = 0x4000;
        let ev = env
            .call_static_method(
                "android/view/accessibility/AccessibilityEvent",
                "obtain",
                "(I)Landroid/view/accessibility/AccessibilityEvent;",
                &[JValue::Int(TYPE_ANNOUNCEMENT)],
            )?
            .l()?;
        let pkg = package_name(env, activity)?;
        for (setter, value) in [
            ("setPackageName", pkg.as_str()),
            ("setClassName", "android.app.NativeActivity"),
        ] {
            let v = env.new_string(value)?;
            env.call_method(
                &ev,
                setter,
                "(Ljava/lang/CharSequence;)V",
                &[JValue::Object(&v)],
            )?;
        }
        let list = env
            .call_method(&ev, "getText", "()Ljava/util/List;", &[])?
            .l()?;
        let t = env.new_string(text)?;
        env.call_method(&list, "add", "(Ljava/lang/Object;)Z", &[JValue::Object(&t)])?;
        env.call_method(
            &am,
            "sendAccessibilityEvent",
            "(Landroid/view/accessibility/AccessibilityEvent;)V",
            &[JValue::Object(&ev)],
        )?;
        Ok(())
    })
}

/// Liga o KeepAlive (`java/`), que impede o sistema de fechar o launcher
pub fn start_keep_alive(env: &mut JNIEnv, activity: &JObject) {
    guarded(env, "KeepAlive não ligou", (), |env| {
        let intent = env.new_object("android/content/Intent", "()V", &[])?;
        let class = env.new_string("dev.crutv.KeepAlive")?;
        env.call_method(
            &intent,
            "setClassName",
            "(Landroid/content/Context;Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(activity), JValue::Object(&class)],
        )?;
        env.call_method(
            activity,
            "startForegroundService",
            "(Landroid/content/Intent;)Landroid/content/ComponentName;",
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    })
}
