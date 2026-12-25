//! What Kotlin calls to put the forecast on the home screen. The other half is
//! `android/src/Widgets.kt`. It works without the app being open, in a process where nothing but
//! this has run.

#![cfg(target_os = "android")]

use crate::ui::widget::{self, Kind, Painter, Placed, Widget, Zone};
use jni::JNIEnv;
use jni::objects::{JByteBuffer, JFloatArray, JIntArray, JObject, JObjectArray, JString};
use jni::sys::{jboolean, jstring};
use serde::Serialize;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// What Kotlin gets besides the pixels, as JSON.
#[derive(Serialize)]
struct Answer {
    /// In how many seconds to update the forecast, if one is wanted.
    wait: Option<i64>,
    /// What can be tapped on each picture.
    zones: Vec<Vec<Zone>>,
}

/// `Widgets.draw`: fills each buffer with a picture of the widget whose number is at the same place in
/// `ids`, in the size there in `sizes`, which has a width and a height for each. `kinds` says where in
/// `Kind::ALL` the one is that was taken from Android's list. A point is as many pixels as `scales`
/// says. `on_light` is whether the wallpaper is a light one. These have to be all
/// the widgets there are. Null when that failed.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_bitmvk_weathernot_Widgets_draw(
    mut env: JNIEnv,
    _: JObject,
    files: JString,
    cache: JString,
    ids: JIntArray,
    kinds: JIntArray,
    sizes: JIntArray,
    scales: JFloatArray,
    on_light: jboolean,
    buffers: JObjectArray,
) -> jstring {
    let answer = guarded(|| {
        set_folders(&mut env, &files, &cache)?;
        let count = env.get_array_length(&ids).map_err(text)? as usize;
        let (mut numbers, mut listed) = (vec![0; count], vec![0; count]);
        let (mut edges, mut points) = (vec![0; 2 * count], vec![0.0; count]);
        env.get_int_array_region(&ids, 0, &mut numbers).map_err(text)?;
        env.get_int_array_region(&kinds, 0, &mut listed).map_err(text)?;
        env.get_int_array_region(&sizes, 0, &mut edges).map_err(text)?;
        env.get_float_array_region(&scales, 0, &mut points).map_err(text)?;
        let sizes: Vec<[u32; 2]> = edges.as_chunks::<2>().0.iter().map(|size| size.map(|v| v.max(1) as u32)).collect();

        let pictures: Vec<Placed> = (0..count)
            .map(|i| Placed {
                id: numbers[i],
                kind: Kind::ALL.get(listed[i] as usize).copied().unwrap_or_default(),
                size_in_points: sizes[i].map(|pixels| pixels as f32 / points[i]),
            })
            .collect();
        // The first picture of each widget is the one for a phone held upright.
        let mut placed = pictures.clone();
        placed.dedup_by_key(|widget| widget.id);
        widget::set_placed(&placed);

        let (mut waits, mut zones) = (Vec::new(), Vec::new());
        if count > 0 {
            let mut painter = Painter::new()?;
            for i in 0..count {
                let mut widget = Widget::load(&pictures[i]);
                widget.on_light = on_light != 0;
                waits.extend(widget.due_in());
                let picture = widget.draw(&mut painter, sizes[i], points[i]);
                fill(&mut env, &buffers, i, &picture.pixels)?;
                zones.push(picture.zones);
            }
        }
        let wait = waits.into_iter().min();
        let json = serde_json::to_string(&Answer { wait, zones }).map_err(text)?;
        env.new_string(json).map_err(text)
    });
    answer.map_or(std::ptr::null_mut(), |json| json.into_raw())
}

/// Copies a picture to the buffer with that number.
fn fill(env: &mut JNIEnv, buffers: &JObjectArray, i: usize, pixels: &[u8]) -> Result<(), String> {
    let buffer = JByteBuffer::from(env.get_object_array_element(buffers, i as i32).map_err(text)?);
    let room = env.get_direct_buffer_capacity(&buffer).map_err(text)?;
    let to = env.get_direct_buffer_address(&buffer).map_err(text)?;
    if room != pixels.len() {
        return Err(format!("{room} bytes for a picture of {}", pixels.len()));
    }
    // SAFETY: the buffer holds exactly this many bytes, and Kotlin does not touch it until `draw`
    // returns.
    unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), to, room) };
    Ok(())
}

/// `Widgets.fetch`: updates every forecast that is due. Blocks.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_bitmvk_weathernot_Widgets_fetch(
    mut env: JNIEnv,
    _: JObject,
    files: JString,
    cache: JString,
) {
    guarded(|| {
        set_folders(&mut env, &files, &cache)?;
        widget::fetch();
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
