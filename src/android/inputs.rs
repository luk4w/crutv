//! Entradas físicas da TV (HDMI etc.) pelo TV Input Framework

use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use super::{
    char_seq, clear_exception, guarded, jstring, list_get, list_size, new_intent, start_activity,
    system_service,
};
use crate::model::Input;

pub fn inputs(env: &mut JNIEnv, activity: &JObject) -> Vec<Input> {
    guarded(env, "entradas", Vec::new(), |env| {
        let tvm = system_service(env, activity, "tv_input")?;
        if tvm.is_null() {
            return Ok(Vec::new());
        }
        let list = env
            .call_method(&tvm, "getTvInputList", "()Ljava/util/List;", &[])?
            .l()?;
        let mut out = Vec::new();
        for i in 0..list_size(env, &list)? {
            let item = env.with_local_frame(16, |env| -> Result<Option<Input>> {
                let info = list_get(env, &list, i)?;
                input(env, activity, &info)
            });
            match item {
                Ok(Some(inp)) => out.push(inp),
                Ok(None) => {}
                Err(e) => {
                    clear_exception(env);
                    log::warn!("entrada {i} ignorada: {e}");
                }
            }
        }
        Ok(out)
    })
}

/// Lê um `TvInputInfo`. `None` = não é entrada física ou está oculta
fn input(env: &mut JNIEnv, activity: &JObject, info: &JObject) -> Result<Option<Input>> {
    if !env
        .call_method(info, "isPassthroughInput", "()Z", &[])?
        .z()?
    {
        return Ok(None);
    }
    let ctx = [JValue::Object(activity)];
    if env
        .call_method(info, "isHidden", "(Landroid/content/Context;)Z", &ctx)?
        .z()?
    {
        return Ok(None);
    }
    let id = env
        .call_method(info, "getId", "()Ljava/lang/String;", &[])?
        .l()?;
    let id = jstring(env, id)?;

    const CS_SIG: &str = "(Landroid/content/Context;)Ljava/lang/CharSequence;";
    let mut cs = env
        .call_method(info, "loadCustomLabel", CS_SIG, &ctx)?
        .l()?;
    if cs.is_null() {
        cs = env.call_method(info, "loadLabel", CS_SIG, &ctx)?.l()?;
    }
    let label = char_seq(env, cs)?;
    Ok(Some(Input { id, label }))
}

pub fn open_input(env: &mut JNIEnv, activity: &JObject, input: &Input) {
    guarded(
        env,
        &format!("não abriu a entrada {}", input.label),
        (),
        |env| {
            let id = env.new_string(&input.id)?;
            let uri = env
                .call_static_method(
                    "android/media/tv/TvContract",
                    "buildChannelUriForPassthroughInput",
                    "(Ljava/lang/String;)Landroid/net/Uri;",
                    &[JValue::Object(&id)],
                )?
                .l()?;
            let intent = new_intent(env, "android.intent.action.VIEW", Some(&uri))?;
            start_activity(env, activity, &intent)
        },
    )
}
