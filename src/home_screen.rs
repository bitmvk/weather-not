#![cfg(target_os = "android")]

use crate::appearance;
use crate::ui::widget::{self, Kind, Phone, Picture, PictureSize, ToDraw, Wanted, Zone};
use jni::JNIEnv;
use jni::objects::{JBooleanArray, JFloatArray, JIntArray, JObject, JString};
use jni::sys::{jboolean, jfloat, jobject};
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
    is_dark_of_each_picture: JBooleanArray,
    is_wallpaper_light: jboolean,
    corner_of_widgets_or_zero: jfloat,
    tones: JIntArray,
    display: JObject,
) -> jobject {
    let seconds = or_throw(&mut env, |env| {
        set_folders(env, &files, &cache)?;
        let all = to_draw(
            &read_ints(env, &id_of_each_picture)?,
            &read_ints(env, &kind_of_each_picture)?,
            &read_ints(env, &width_and_height_of_each_picture)?,
            &read_floats(env, &pixels_per_point_of_each_picture)?,
            &read_booleans(env, &is_dark_of_each_picture)?,
        )?;
        let phone = Phone {
            has_a_light_wallpaper: is_wallpaper_light != 0,
            corner_of_widgets_from_android_12_on: (corner_of_widgets_or_zero > 0.0)
                .then_some(corner_of_widgets_or_zero),
            appearance: appearance::platform::read(env, false.into(), &tones).map_err(text)?,
        };
        let seconds = widget::draw_every_widget(&all, phone, |widget, pictures| show(env, &display, widget, pictures))?;
        let boxed = |seconds: i64| {
            let boxed = env.call_static_method("java/lang/Long", "valueOf", "(J)Ljava/lang/Long;", &[seconds.into()]);
            boxed.and_then(|value| value.l()).map_err(text)
        };
        seconds.map(boxed).transpose()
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

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_bitmvk_weathernot_Widgets_followThePhone(
    mut env: JNIEnv,
    _widgets: JObject,
    files: JString,
    cache: JString,
) -> jboolean {
    let answer = or_throw(&mut env, |env| {
        set_folders(env, &files, &cache)?;
        Ok(widget::follows_the_phone())
    });
    answer.unwrap_or(false).into()
}

fn to_draw(
    ids: &[i32],
    kinds: &[i32],
    edges: &[i32],
    pixels_per_point: &[f32],
    is_dark: &[bool],
) -> Result<Vec<ToDraw>, String> {
    let (sizes, _) = edges.as_chunks::<2>();
    assert!(kinds.len() == ids.len() && sizes.len() == ids.len() && pixels_per_point.len() == ids.len());
    assert!(is_dark.len() == ids.len());
    let mut all: Vec<ToDraw> = Vec::new();
    for (i, &id) in ids.iter().enumerate() {
        let pixels = sizes[i].map(|edge| edge.max(1) as u32);
        let size = PictureSize { pixels, pixels_per_point: pixels_per_point[i] };
        let wanted = Wanted { size, is_dark: is_dark[i] };
        match all.last_mut().filter(|widget| widget.id == id) {
            Some(widget) => widget.pictures.push(wanted),
            None => all.push(ToDraw { id, kind: Kind::at_its_place_in_kotlin(kinds[i])?, pictures: vec![wanted] }),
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
        for (i, (picture, Wanted { size, .. })) in pictures.iter_mut().zip(&widget.pictures).enumerate() {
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
        let would_keep_the_next_widget_from_being_shown = env.exception_check().unwrap_or(false);
        if would_keep_the_next_widget_from_being_shown {
            env.exception_describe().and_then(|()| env.exception_clear()).expect("both work while an exception waits");
        }
        text(error)
    })
}

fn read_ints(env: &JNIEnv, array: &JIntArray) -> Result<Vec<i32>, String> {
    let mut numbers = vec![0; env.get_array_length(array).map_err(text)? as usize];
    env.get_int_array_region(array, 0, &mut numbers).map_err(text)?;
    Ok(numbers)
}

fn read_booleans(env: &JNIEnv, array: &JBooleanArray) -> Result<Vec<bool>, String> {
    let mut answers = vec![0; env.get_array_length(array).map_err(text)? as usize];
    env.get_boolean_array_region(array, 0, &mut answers).map_err(text)?;
    Ok(answers.into_iter().map(|answer| answer != 0).collect())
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
    let result = catch_unwind(AssertUnwindSafe(|| work(env))).unwrap_or_else(|panic| {
        let literal = panic.downcast_ref::<&str>().map(|words| words.to_string());
        Err(literal.or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_else(|| "it panicked".to_owned()))
    });
    if let Err(error) = &result {
        let kotlin_threw_the_cause_itself = env.exception_check().unwrap_or(false);
        if !kotlin_threw_the_cause_itself {
            env.throw_new("java/lang/IllegalStateException", error).expect("a class every Android has");
        }
    }
    result.ok()
}
