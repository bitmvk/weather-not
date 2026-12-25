use crate::ui::app::{Locating, State};
use rune::AppHandle;
use std::sync::Mutex;

struct Waiting {
    handle: AppHandle<State>,
    by_tap: bool,
}

static WAITING: Mutex<Option<Waiting>> = Mutex::new(None);

pub fn find(handle: AppHandle<State>) {
    ask(handle, true);
}

pub fn follow(handle: AppHandle<State>) {
    ask(handle, false);
}

fn ask(handle: AppHandle<State>, by_tap: bool) {
    {
        let mut waiting = WAITING.lock().unwrap_or_else(|e| e.into_inner());
        let would_swallow_the_answer_to_a_tap = !by_tap && waiting.as_ref().is_some_and(|other| other.by_tap);
        if would_swallow_the_answer_to_a_tap {
            return;
        }
        *waiting = Some(Waiting { handle, by_tap });
    }
    if !platform::ask(by_tap) {
        answer(Err(Locating::Unavailable));
    }
}

fn answer(found: Result<(f64, f64), Locating>) {
    let waiting = WAITING.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some(Waiting { handle, by_tap }) = waiting else { return };
    handle.update(move |s: &mut State, tx| match found {
        found if by_tap => s.on_located(found, tx),
        Ok(found) => s.on_followed(found),
        Err(_) => {}
    });
}

impl From<i32> for Locating {
    fn from(status_from_main_activity: i32) -> Locating {
        const REFUSED: i32 = 1;
        if status_from_main_activity == REFUSED { Locating::Denied } else { Locating::Unavailable }
    }
}

#[cfg(target_os = "android")]
mod platform {
    use super::{Locating, answer};
    use jni::objects::{GlobalRef, JObject};
    use jni::sys::{jdouble, jint};
    use jni::{JNIEnv, JavaVM};
    use std::sync::Mutex;

    static ACTIVITY_ON_SCREEN: Mutex<Option<(JavaVM, GlobalRef)>> = Mutex::new(None);

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_bitmvk_weathernot_MainActivity_nativeReady(env: JNIEnv, activity: JObject) {
        if let (Ok(vm), Ok(activity)) = (env.get_java_vm(), env.new_global_ref(activity)) {
            *ACTIVITY_ON_SCREEN.lock().unwrap_or_else(|e| e.into_inner()) = Some((vm, activity));
        }
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_bitmvk_weathernot_MainActivity_nativeLocated(
        _env: JNIEnv,
        _activity: JObject,
        status: jint,
        lat: jdouble,
        lon: jdouble,
    ) {
        const FOUND: jint = 0;
        answer(if status == FOUND { Ok((lat, lon)) } else { Err(Locating::from(status)) });
    }

    pub fn ask(may_prompt: bool) -> bool {
        let activity = ACTIVITY_ON_SCREEN.lock().unwrap_or_else(|e| e.into_inner());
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
