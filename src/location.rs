//! Asks Android roughly where the phone is. The other half is
//! `android/src/MainActivity.kt`, which uses Android's own location service and never Google's.

use crate::ui::app::{Locating, State};
use rune::AppHandle;
use std::sync::Mutex;

/// Who is waiting for an answer, and whether they asked by tapping a button.
static WAITING: Mutex<Option<(AppHandle<State>, bool)>> = Mutex::new(None);

/// Finds the phone, asking for permission if needed. The answer goes to `State::located`.
pub fn find(handle: AppHandle<State>) {
    ask(handle, true);
}

/// Checks whether the phone has moved, without ever showing a permission question. The answer
/// goes to `State::followed`; failures are ignored.
pub fn follow(handle: AppHandle<State>) {
    ask(handle, false);
}

fn ask(handle: AppHandle<State>, tapped: bool) {
    {
        let mut waiting = WAITING.lock().unwrap_or_else(|e| e.into_inner());
        // A background check must not swallow the answer to a tap.
        if !tapped && waiting.as_ref().is_some_and(|(_, tapped)| *tapped) {
            return;
        }
        *waiting = Some((handle, tapped));
    }
    if !platform::ask(tapped) {
        answer(Err(Locating::Unavailable));
    }
}

fn answer(found: Result<(f64, f64), Locating>) {
    let waiting = WAITING.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some((handle, tapped)) = waiting else { return };
    handle.update(move |s: &mut State, tx| match found {
        found if tapped => s.located(found, tx),
        Ok(found) => s.followed(found),
        Err(_) => {}
    });
}

#[cfg(target_os = "android")]
mod platform {
    use super::{Locating, answer};
    use jni::objects::{GlobalRef, JObject};
    use jni::sys::{jdouble, jint};
    use jni::{JNIEnv, JavaVM};
    use std::sync::Mutex;

    /// The activity on screen. Android can replace it, for example after low memory.
    static ACTIVITY: Mutex<Option<(JavaVM, GlobalRef)>> = Mutex::new(None);

    /// `MainActivity.nativeReady`
    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_bitmvk_weathernot_MainActivity_nativeReady(env: JNIEnv, activity: JObject) {
        if let (Ok(vm), Ok(activity)) = (env.get_java_vm(), env.new_global_ref(activity)) {
            *ACTIVITY.lock().unwrap_or_else(|e| e.into_inner()) = Some((vm, activity));
        }
    }

    /// `MainActivity.nativeLocated`: status 0 is found, 1 is refused, anything else is no fix.
    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_bitmvk_weathernot_MainActivity_nativeLocated(
        _env: JNIEnv,
        _activity: JObject,
        status: jint,
        lat: jdouble,
        lon: jdouble,
    ) {
        answer(match status {
            0 => Ok((lat, lon)),
            1 => Err(Locating::Denied),
            _ => Err(Locating::Unavailable),
        });
    }

    /// Calls `MainActivity.locate`. False when it could not be called.
    pub fn ask(may_prompt: bool) -> bool {
        let activity = ACTIVITY.lock().unwrap_or_else(|e| e.into_inner());
        let Some((vm, activity)) = &*activity else { return false };
        let Ok(mut env) = vm.attach_current_thread() else { return false };
        let called = env.call_method(activity, "locate", "(Z)V", &[may_prompt.into()]).is_ok();
        if !called {
            let _ = env.exception_clear();
        }
        called
    }
}

#[cfg(not(target_os = "android"))]
mod platform {
    pub fn ask(_may_prompt: bool) -> bool {
        false
    }
}
