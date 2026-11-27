//! Apps instalados (PackageManager): listar, abrir, informações e desinstalar

use jni::JNIEnv;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use super::{
    char_seq, clear_exception, guarded, jstring, list_get, list_size, new_intent, package_manager,
    package_name, start_activity,
};
use crate::model::{App, Component, Kind};
use crate::ui::{BANNER_H, BANNER_W};

const ACTION_MAIN: &str = "android.intent.action.MAIN";
const ACTION_GLOBAL_SEARCH: &str = "android.search.action.GLOBAL_SEARCH";

const CATEGORIES: [&str; 2] = [
    "android.intent.category.LEANBACK_LAUNCHER", // apps de TV primeiro
    "android.intent.category.LAUNCHER",          // depois apps de celular instalados por sideload
];

/// Launchers do Google perdem pra outro app que atenda a mesma ação  (ex.: painel de entradas da fabricante)
///  Também evita a janela "Abrir com"
const STOCK_LAUNCHERS: [&str; 2] = [
    "com.google.android.tvlauncher",
    "com.google.android.leanbacklauncher",
];

const ICON_CARD_BG: i32 = 0xFF26262Cu32 as i32;

/// Apps em ordem alfabética, reaproveitando os banners de `old`
pub fn load(env: &mut JNIEnv, activity: &JObject, old: Vec<App>) -> Vec<App> {
    guarded(env, "listar apps", Vec::new(), |env| {
        load_inner(env, activity, old)
    })
}

fn load_inner(env: &mut JNIEnv, activity: &JObject, mut old: Vec<App>) -> Result<Vec<App>> {
    let pm = package_manager(env, activity)?;
    let self_pkg = package_name(env, activity)?;

    let mut out: Vec<App> = Vec::new();
    for (cat_idx, cat) in CATEGORIES.into_iter().enumerate() {
        let tv = cat_idx == 0;
        let list = query_activities(env, &pm, ACTION_MAIN, Some(cat), 0)?;
        for i in 0..list_size(env, &list)? {
            // Frame por item: não acumula referências JNI
            let item = env.with_local_frame(32, |env| -> Result<Option<App>> {
                let ri = list_get(env, &list, i)?;
                let ai = activity_info(env, &ri)?;
                let (package, class) = component(env, &ai)?;
                if package == self_pkg || out.iter().any(|a| a.package == package) {
                    return Ok(None);
                }
                let cs = env
                    .call_method(
                        &ri,
                        "loadLabel",
                        "(Landroid/content/pm/PackageManager;)Ljava/lang/CharSequence;",
                        &[JValue::Object(&pm)],
                    )?
                    .l()?;
                let label = char_seq(env, cs)?;
                let banner = match old
                    .iter()
                    .position(|a| a.package == package && a.class == class)
                {
                    Some(pos) => old.swap_remove(pos).banner,
                    None => render_banner(env, &pm, &ai, &ri).unwrap_or_else(|e| {
                        clear_exception(env);
                        log::warn!("sem banner para {package}: {e}");
                        None
                    }),
                };
                let system = is_system(env, &ai)?;
                Ok(Some(App {
                    label,
                    package,
                    class,
                    kind: Kind::Activity,
                    tv,
                    system,
                    banner,
                }))
            });
            match item {
                Ok(Some(app)) => out.push(app),
                Ok(None) => {}
                Err(e) => {
                    clear_exception(env);
                    log::warn!("item {i} ignorado: {e}");
                }
            }
        }
    }

    out.sort_by_key(|a| a.label.to_lowercase());
    Ok(out)
}

fn query_activities<'l>(
    env: &mut JNIEnv<'l>,
    pm: &JObject,
    action: &str,
    category: Option<&str>,
    flags: i32,
) -> Result<JObject<'l>> {
    let intent = new_intent(env, action, None)?;
    if let Some(cat) = category {
        let cat = env.new_string(cat)?;
        env.call_method(
            &intent,
            "addCategory",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&cat)],
        )?;
    }
    env.call_method(
        pm,
        "queryIntentActivities",
        "(Landroid/content/Intent;I)Ljava/util/List;",
        &[JValue::Object(&intent), JValue::Int(flags)],
    )?
    .l()
}

fn activity_info<'l>(env: &mut JNIEnv<'l>, ri: &JObject) -> Result<JObject<'l>> {
    env.get_field(ri, "activityInfo", "Landroid/content/pm/ActivityInfo;")?
        .l()
}

fn component(env: &mut JNIEnv, ai: &JObject) -> Result<Component> {
    let pkg = env
        .get_field(ai, "packageName", "Ljava/lang/String;")?
        .l()?;
    let cls = env.get_field(ai, "name", "Ljava/lang/String;")?.l()?;
    Ok((jstring(env, pkg)?, jstring(env, cls)?))
}

fn is_system(env: &mut JNIEnv, ai: &JObject) -> Result<bool> {
    const FLAG_SYSTEM: i32 = 1;
    let info = env
        .get_field(
            ai,
            "applicationInfo",
            "Landroid/content/pm/ApplicationInfo;",
        )?
        .l()?;
    Ok(env.get_field(&info, "flags", "I")?.i()? & FLAG_SYSTEM != 0)
}

/// Banner do app, ou o ícone num card neutro, no tamanho do card
fn render_banner(
    env: &mut JNIEnv,
    pm: &JObject,
    ai: &JObject,
    ri: &JObject,
) -> Result<Option<Vec<u32>>> {
    const DRAWABLE_SIG: &str =
        "(Landroid/content/pm/PackageManager;)Landroid/graphics/drawable/Drawable;";
    let (w, h) = (BANNER_W, BANNER_H);

    let banner = env
        .call_method(ai, "loadBanner", DRAWABLE_SIG, &[JValue::Object(pm)])?
        .l()?;
    if !banner.is_null() {
        return drawable_pixels(env, &banner, w, h, None, (0, 0, w, h)).map(Some);
    }

    let icon = env
        .call_method(ri, "loadIcon", DRAWABLE_SIG, &[JValue::Object(pm)])?
        .l()?;
    if icon.is_null() {
        return Ok(None);
    }
    let s = h * 3 / 5;
    let (x, y) = ((w - s) / 2, (h - s) / 2);
    drawable_pixels(env, &icon, w, h, Some(ICON_CARD_BG), (x, y, x + s, y + s)).map(Some)
}

/// Desenha um Drawable num Bitmap w x h e copia os pixels. O Bitmap é reciclado na hora
fn drawable_pixels(
    env: &mut JNIEnv,
    drawable: &JObject,
    w: i32,
    h: i32,
    bg: Option<i32>,
    (x0, y0, x1, y1): (i32, i32, i32, i32),
) -> Result<Vec<u32>> {
    let config = env
        .get_static_field(
            "android/graphics/Bitmap$Config",
            "ARGB_8888",
            "Landroid/graphics/Bitmap$Config;",
        )?
        .l()?;
    let bmp = env
        .call_static_method(
            "android/graphics/Bitmap",
            "createBitmap",
            "(IILandroid/graphics/Bitmap$Config;)Landroid/graphics/Bitmap;",
            &[JValue::Int(w), JValue::Int(h), JValue::Object(&config)],
        )?
        .l()?;
    let canvas = env.new_object(
        "android/graphics/Canvas",
        "(Landroid/graphics/Bitmap;)V",
        &[JValue::Object(&bmp)],
    )?;
    if let Some(color) = bg {
        env.call_method(&canvas, "drawColor", "(I)V", &[JValue::Int(color)])?;
    }
    env.call_method(
        drawable,
        "setBounds",
        "(IIII)V",
        &[
            JValue::Int(x0),
            JValue::Int(y0),
            JValue::Int(x1),
            JValue::Int(y1),
        ],
    )?;
    env.call_method(
        drawable,
        "draw",
        "(Landroid/graphics/Canvas;)V",
        &[JValue::Object(&canvas)],
    )?;

    let arr = env.new_int_array(w * h)?;
    env.call_method(
        &bmp,
        "getPixels",
        "([IIIIIII)V",
        &[
            JValue::Object(&arr),
            JValue::Int(0),
            JValue::Int(w),
            JValue::Int(0),
            JValue::Int(0),
            JValue::Int(w),
            JValue::Int(h),
        ],
    )?;
    env.call_method(&bmp, "recycle", "()V", &[])?;

    let mut px = vec![0i32; (w * h) as usize];
    env.get_int_array_region(&arr, 0, &mut px)?;
    Ok(px.into_iter().map(|p| p as u32).collect())
}

/// Abre o app ou atalho. Retorna false se nada abriu
pub fn launch(env: &mut JNIEnv, activity: &JObject, app: &App) -> bool {
    match app.kind {
        Kind::Activity => guarded(env, &format!("não abriu {}", app.label), false, |env| {
            start(env, activity, ACTION_MAIN, (&app.package, &app.class)).map(|()| true)
        }),
        Kind::Actions(actions) => {
            let opened = actions.iter().any(|&action| {
                guarded(env, action, false, |env| {
                    match resolve(env, activity, action)? {
                        Some((pkg, cls)) => {
                            start(env, activity, action, (&pkg, &cls)).map(|()| true)
                        }
                        None => Ok(false),
                    }
                })
            });
            if !opened {
                log::warn!("nenhuma ação abriu {}", app.label);
            }
            opened
        }
    }
}

/// Quem abre `action` nesta TV (`None` = ninguém)
fn resolve(env: &mut JNIEnv, activity: &JObject, action: &str) -> Result<Option<Component>> {
    const MATCH_DEFAULT_ONLY: i32 = 0x0001_0000;
    let pm = package_manager(env, activity)?;
    let list = query_activities(env, &pm, action, None, MATCH_DEFAULT_ONLY)?;
    let mut found = Vec::new();
    for i in 0..list_size(env, &list)? {
        let ri = list_get(env, &list, i)?;
        let ai = activity_info(env, &ri)?;
        found.push(component(env, &ai)?);
    }
    let pick = found
        .iter()
        .position(|(p, _)| !STOCK_LAUNCHERS.contains(&p.as_str()))
        .unwrap_or(0);
    Ok((!found.is_empty()).then(|| found.swap_remove(pick)))
}

fn start(
    env: &mut JNIEnv,
    activity: &JObject,
    action: &str,
    (pkg, cls): (&str, &str),
) -> Result<()> {
    let intent = new_intent(env, action, None)?;
    let (pkg, cls) = (env.new_string(pkg)?, env.new_string(cls)?);
    env.call_method(
        &intent,
        "setClassName",
        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&pkg), JValue::Object(&cls)],
    )?;
    if action == ACTION_GLOBAL_SEARCH {
        // Pesquisa do Google TV no modo teclado (1 = voz, 2 = teclado)
        let key = env.new_string("search_type")?;
        env.call_method(
            &intent,
            "putExtra",
            "(Ljava/lang/String;I)Landroid/content/Intent;",
            &[JValue::Object(&key), JValue::Int(2)],
        )?;
    }
    start_activity(env, activity, &intent)
}

pub fn open_app_info(env: &mut JNIEnv, activity: &JObject, package: &str) {
    package_screen(
        env,
        activity,
        "android.settings.APPLICATION_DETAILS_SETTINGS",
        package,
    );
}

pub fn uninstall(env: &mut JNIEnv, activity: &JObject, package: &str) {
    package_screen(env, activity, "android.intent.action.DELETE", package);
}

fn package_screen(env: &mut JNIEnv, activity: &JObject, action: &str, package: &str) {
    guarded(env, &format!("{action} {package}"), (), |env| {
        let u = env.new_string(format!("package:{package}"))?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&u)],
            )?
            .l()?;
        let intent = new_intent(env, action, Some(&uri))?;
        start_activity(env, activity, &intent)
    })
}
