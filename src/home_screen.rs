//! What Kotlin calls to put the forecast on the home screen. The other half is
//! `android/src/Widgets.kt`. It works without the app being open, in a process where nothing but
//! this has run.

#![cfg(target_os = "android")]

use crate::ui::widget::{Widget, Zone};
use jni::JNIEnv;
use jni::objects::{JByteBuffer, JIntArray, JObject, JObjectArray, JString};
use jni::sys::{jboolean, jfloat, jstring};
use serde::Serialize;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// What Kotlin gets besides the pixels, as JSON.
#[derive(Serialize)]
struct Answer {
    /// Whether to download a newer forecast.
    due: bool,
    /// What can be tapped, for each size.
    zones: Vec<Vec<Zone>>,
}

/// `Widgets.draw`: fills each buffer with a picture of the size at the same place in `sizes`, which
/// has a width and a height for each. Null when that failed.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_bitmvk_weathernot_Widgets_draw(
    mut env: JNIEnv,
    _: JObject,
    files: JString,
    cache: JString,
    sizes: JIntArray,
    scale: jfloat,
    buffers: JObjectArray,
    rewrite: jboolean,
) -> jstring {
    let answer = guarded(|| {
        set_folders(&mut env, &files, &cache)?;
        let mut numbers = vec![0; env.get_array_length(&sizes).map_err(text)? as usize];
        env.get_int_array_region(&sizes, 0, &mut numbers).map_err(text)?;
        let sizes: Vec<[u32; 2]> =
            numbers.as_chunks::<2>().0.iter().map(|size| size.map(|v| v.max(1) as u32)).collect();

        let widget = Widget::load(rewrite != 0);
        let due = widget.is_due();
        let mut zones = Vec::new();
        for (i, picture) in widget.draw(&sizes, scale)?.into_iter().enumerate() {
            let buffer = JByteBuffer::from(env.get_object_array_element(&buffers, i as i32).map_err(text)?);
            let room = env.get_direct_buffer_capacity(&buffer).map_err(text)?;
            let to = env.get_direct_buffer_address(&buffer).map_err(text)?;
            if room != picture.pixels.len() {
                return Err(format!("{room} bytes for a picture of {}", picture.pixels.len()));
            }
            // SAFETY: the buffer holds exactly this many bytes, and Kotlin does not touch it until
            // this returns.
            unsafe { std::ptr::copy_nonoverlapping(picture.pixels.as_ptr(), to, room) };
            zones.push(picture.zones);
        }
        let json = serde_json::to_string(&Answer { due, zones }).map_err(text)?;
        env.new_string(json).map_err(text)
    });
    answer.map_or(std::ptr::null_mut(), |json| json.into_raw())
}

/// `Widgets.fetch`: downloads the forecast if it is due. Blocks.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_bitmvk_weathernot_Widgets_fetch(
    mut env: JNIEnv,
    _: JObject,
    files: JString,
    cache: JString,
) {
    guarded(|| {
        set_folders(&mut env, &files, &cache)?;
        Widget::load(false).fetch();
        Ok(())
    });
}

/// Where the app keeps its files, which is only known by itself once the app has been on screen.
fn set_folders(env: &mut JNIEnv, files: &JString, cache: &JString) -> Result<(), String> {
    let mut path = |string| env.get_string(string).map(String::from).map_err(text);
    let (files, cache) = (path(files)?, path(cache)?);
    if rune::android::set_app_dirs(files, cache) { Ok(()) } else { Err("no folder to read from".into()) }
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// A failure costs one drawing, and the last one stays up. It must not take the app down with it.
fn guarded<T>(work: impl FnOnce() -> Result<T, String>) -> Option<T> {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(value)) => Some(value),
        Ok(Err(error)) => {
            eprintln!("widget: {error}");
            None
        }
        // The panic has already been written to the log.
        Err(_) => None,
    }
}
