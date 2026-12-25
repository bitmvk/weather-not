#![cfg(target_os = "android")]

use crate::ui::widget::{self, Kind, Picture, PictureSize, ToDraw, Zone};
use jni::JNIEnv;
use jni::objects::{JFloatArray, JIntArray, JObject, JString};
use jni::sys::{jboolean, jobject};
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

const BYTES_PER_PIXEL: usize = 4;

const _: () =
    assert!(cfg!(panic = "unwind"), "a widget that panics has to unwind up to Kotlin instead of ending the app");

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_bitmvk_weathernot_Widgets_draw(
    mut env: JNIEnv,
    _widgets: JObject,
    files: JString,
    cache: JString,
    id_of_each_picture: JIntArray,
    kind_of_each_picture: JIntArray,
    width_and_height_of_each_picture: JIntArray,
    pixels_per_point_of_each_picture: JFloatArray,
    is_wallpaper_light: jboolean,
    display: JObject,
) -> jobject {
    let seconds = or_throw(&mut env, |env| {
        set_folders(env, &files, &cache)?;
        let all = to_draw(
            &read_ints(env, &id_of_each_picture)?,
            &read_ints(env, &kind_of_each_picture)?,
            &read_ints(env, &width_and_height_of_each_picture)?,
            &read_floats(env, &pixels_per_point_of_each_picture)?,
        )?;
        let seconds = widget::draw_every_widget(&all, is_wallpaper_light != 0, |widget, pictures| {
            show(env, &display, widget, pictures)
        })?;
        seconds.map(|seconds| boxed(env, seconds)).transpose()
    });
    seconds.flatten().map_or(std::ptr::null_mut(), JObject::into_raw)
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_bitmvk_weathernot_Widgets_fetch(
    mut env: JNIEnv,
    _widgets: JObject,
    files: JString,
    cache: JString,
) {
    or_throw(&mut env, |env| {
        set_folders(env, &files, &cache)?;
        widget::fetch_what_is_due_blocking();
        Ok(())
    });
}

fn to_draw(ids: &[i32], kinds: &[i32], edges: &[i32], pixels_per_point: &[f32]) -> Result<Vec<ToDraw>, String> {
    let (sizes, _) = edges.as_chunks::<2>();
    assert!(kinds.len() == ids.len() && sizes.len() == ids.len() && pixels_per_point.len() == ids.len());
    let mut all: Vec<ToDraw> = Vec::new();
    for (i, &id) in ids.iter().enumerate() {
        let pixels = sizes[i].map(|edge| edge.max(1) as u32);
        let size = PictureSize { pixels, pixels_per_point: pixels_per_point[i] };
        match all.last_mut().filter(|widget| widget.id == id) {
            Some(widget) => widget.sizes.push(size),
            None => all.push(ToDraw { id, kind: Kind::at_its_place_in_kotlin(kinds[i])?, sizes: vec![size] }),
        }
    }
    Ok(all)
}

fn show(env: &mut JNIEnv, display: &JObject, widget: &ToDraw, mut pictures: Vec<Picture>) -> Result<(), String> {
    let zones: Vec<&[Zone]> = pictures.iter().map(|picture| &picture.zones_from_the_lowest_up[..]).collect();
    let zones = serde_json::to_string(&zones).map_err(text)?;
    let references_to_the_array_the_words_and_every_picture = pictures.len() as i32 + 8;
    env.with_local_frame(references_to_the_array_the_words_and_every_picture, |env| {
        let buffers = env.new_object_array(pictures.len() as i32, "java/nio/ByteBuffer", JObject::null())?;
        for (i, (picture, size)) in pictures.iter_mut().zip(&widget.sizes).enumerate() {
            let [width, height] = size.pixels.map(|edge| edge as usize);
            let pixels = &mut picture.premultiplied_rgba;
            assert_eq!(pixels.len(), width * height * BYTES_PER_PIXEL, "Kotlin's bitmap has another size");
            let buffer = unsafe { env.new_direct_byte_buffer(pixels.as_mut_ptr(), pixels.len()) }?;
            env.set_object_array_element(&buffers, i as i32, buffer)?;
        }
        let zones = env.new_string(zones)?;
        let copies_the_pixels_before_it_returns = "show";
        env.call_method(
            display,
            copies_the_pixels_before_it_returns,
            "(I[Ljava/nio/ByteBuffer;Ljava/lang/String;)V",
            &[widget.id.into(), (&buffers).into(), (&zones).into()],
        )?;
        jni::errors::Result::Ok(())
    })
    .map_err(|error| {
        log_and_forget_what_kotlin_threw_so_that_the_next_widget_can_be_shown(env);
        text(error)
    })
}

fn log_and_forget_what_kotlin_threw_so_that_the_next_widget_can_be_shown(env: &mut JNIEnv) {
    if env.exception_check().unwrap_or(false) {
        env.exception_describe().and_then(|()| env.exception_clear()).expect("both work while an exception waits");
    }
}

fn boxed<'local>(env: &mut JNIEnv<'local>, number: i64) -> Result<JObject<'local>, String> {
    let boxed = env.call_static_method("java/lang/Long", "valueOf", "(J)Ljava/lang/Long;", &[number.into()]);
    boxed.and_then(|value| value.l()).map_err(text)
}

fn read_ints(env: &JNIEnv, array: &JIntArray) -> Result<Vec<i32>, String> {
    let mut numbers = vec![0; env.get_array_length(array).map_err(text)? as usize];
    env.get_int_array_region(array, 0, &mut numbers).map_err(text)?;
    Ok(numbers)
}

fn read_floats(env: &JNIEnv, array: &JFloatArray) -> Result<Vec<f32>, String> {
    let mut numbers = vec![0.0; env.get_array_length(array).map_err(text)? as usize];
    env.get_float_array_region(array, 0, &mut numbers).map_err(text)?;
    Ok(numbers)
}

fn set_folders(env: &mut JNIEnv, files: &JString, cache: &JString) -> Result<(), String> {
    let mut path = |string| env.get_string(string).map(String::from).map_err(text);
    let (files, cache) = (path(files)?, path(cache)?);
    if rune::android::set_app_dirs(files, cache) { Ok(()) } else { Err("no folder to read from".into()) }
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn or_throw<'local, T>(
    env: &mut JNIEnv<'local>,
    work: impl FnOnce(&mut JNIEnv<'local>) -> Result<T, String>,
) -> Option<T> {
    let result = catch_unwind(AssertUnwindSafe(|| work(env))).unwrap_or_else(|panic| Err(message_of(&*panic)));
    result.map_err(|error| throw(env, &error)).ok()
}

fn throw(env: &mut JNIEnv, error: &str) {
    let kotlin_threw_the_cause_itself = env.exception_check().unwrap_or(false);
    if !kotlin_threw_the_cause_itself {
        env.throw_new("java/lang/IllegalStateException", error).expect("a class every Android has");
    }
}

fn message_of(panic: &(dyn Any + Send)) -> String {
    let literal = panic.downcast_ref::<&str>().map(|words| words.to_string());
    literal.or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_else(|| "it panicked".to_owned())
}
