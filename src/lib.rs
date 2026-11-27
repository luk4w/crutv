//! Cru TV: launcher minimalista para Android TV
//!
//! NativeActivity em Rust, desenho por software em 1280x720

#![cfg(target_os = "android")]

mod android;
mod draw;
mod font;
mod history;
mod icon;
mod launcher;
mod model;
mod text;
mod ui;

use android_activity::AndroidApp;
use jni::JavaVM;
use jni::objects::JObject;

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("crutv"),
    );

    // SAFETY: ponteiros vêm do android-activity e valem pela vida do processo
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }.expect("JavaVM");
    let env = vm.attach_current_thread_permanently().expect("attach JNI");
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };

    launcher::Launcher::new(app, env, activity).run();
}
