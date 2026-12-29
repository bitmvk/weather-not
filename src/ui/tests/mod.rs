mod ascii;
mod bubble;
mod clock_of_the_phone;
mod from_the_home_screen;
mod grouped;
mod large_letters;
mod moving_pictures;
mod moving_shaders;
mod pages;
mod pixel;
mod split_flap;
mod teletext;
mod units;
mod what_is_shown;

use super::demo::{Scene, Shows};
use super::design::DESIGNS;
use super::*;
use crate::weather::HOUR;
use rune::{Env, Runtime, TouchPhase};
use std::sync::atomic::{AtomicUsize, Ordering};

pub const FRAMES_A_SECOND: usize = 60;
pub const FRAME: f64 = 1.0 / FRAMES_A_SECOND as f64;
const FRAMES_TO_OPEN: usize = 90;
const FRAMES_TO_FOLLOW_A_TAP: usize = 60;
pub const PHONE: (f32, f32) = (360.0, 800.0);

pub fn open(scene: &str) -> Runtime<State> {
    open_in("classic", scene)
}

fn open_in(design: &str, scene: &str) -> Runtime<State> {
    open_in_a_window(design, scene, PHONE)
}

pub fn open_in_a_window(design: &str, scene: &str, size: (f32, f32)) -> Runtime<State> {
    let mut rt = unopened(design, scene, size);
    settle(&mut rt, FRAMES_TO_OPEN);
    rt
}

pub fn settle(rt: &mut Runtime<State>, most_frames: usize) {
    let is_at_rest = |rt: &Runtime<State>| !rt.animating() && rt.next_wake().is_none();
    for _ in 0..most_frames {
        rt.step_headless(FRAME);
        if is_at_rest(rt) {
            return;
        }
    }
}

fn unopened(design: &str, scene: &str, size: (f32, f32)) -> Runtime<State> {
    let scene = demo::scene(scene).unwrap_or_else(|| panic!("no scene is called {scene}"));
    runtime_of(scene.state(Settings { design_id: design.into(), ..Settings::default() }), size)
}

pub fn runtime_of(state: State, size: (f32, f32)) -> Runtime<State> {
    let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
    for font in fonts::FILES {
        rt.add_static_font(font);
    }
    rt.core_mut().enable_motion_needs_cause();
    rt
}

fn theme_on_screen(rt: &Runtime<State>) -> theme::Theme {
    (rt.state.design().theme)(&rt.state)
}

pub fn wait(rt: &mut Runtime<State>, frames: usize) {
    for _ in 0..frames {
        rt.step_headless(FRAME);
    }
}

pub fn swipe(rt: &mut Runtime<State>, x: f32, from: f32, to: f32) {
    rt.touch(1, TouchPhase::Started, x, from, 0.0);
    rt.step_headless(FRAME);
    for k in 1..=12 {
        let t = k as f32 / 12.0;
        rt.touch(1, TouchPhase::Moved, x, from + (to - from) * t, k as f64 * FRAME);
        rt.step_headless(FRAME);
    }
    rt.touch(1, TouchPhase::Ended, x, to, 13.0 * FRAME);
    rt.step_headless(FRAME);
}

pub fn tap(rt: &mut Runtime<State>, x: f32, y: f32) {
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    rt.step_headless(FRAME);
    rt.touch(1, TouchPhase::Ended, x, y, 0.05);
    rt.step_headless(FRAME);
}

pub fn tops(rt: &Runtime<State>, key: &str) -> Vec<f32> {
    rt.elements().iter().filter(|e| e.key.as_deref() == Some(key)).map(|e| e.rect[1]).collect()
}

pub fn tap_the_one_called(rt: &mut Runtime<State>, label: &str) {
    let all = rt.elements();
    let is_called = |name: &str| name == label || name.strip_prefix(label).is_some_and(|rest| rest.starts_with(", "));
    let one = all.iter().rfind(|e| e.label.as_deref().or(e.text.as_deref()).is_some_and(is_called));
    let [x, y, wide, tall] = one.unwrap_or_else(|| panic!("nothing is called {label}")).rect;
    tap(rt, x + wide / 2.0, y + tall / 2.0);
    settle(rt, FRAMES_TO_FOLLOW_A_TAP);
}

fn tap_on_the_home_screen(rt: &mut Runtime<State>, tap: widget::Tap) {
    rt.poll = Some(State::before_every_frame);
    rt.update(move |s, tx| s.on_link(&tap.link(), tx));
    settle(rt, FRAMES_TO_FOLLOW_A_TAP);
}

pub fn labels(rt: &Runtime<State>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.label).collect()
}

pub fn what_a_stray_press_on_the_forecast_changes(rt: &Runtime<State>) -> (Option<i64>, u64, bool, Vec<f32>) {
    let s = &rt.state;
    (s.hour, s.desk.writing, s.cities_open, tops(rt, "strip"))
}

#[test]
fn every_design_has_an_id_of_its_own() {
    for design in DESIGNS {
        assert!(DESIGNS.iter().filter(|other| other.id == design.id).count() == 1);
    }
}

pub fn overlap([ax, ay, aw, ah]: [f32; 4], [bx, by, bw, bh]: [f32; 4]) -> bool {
    const SPACE_AROUND_LETTERS: f32 = 1.0;
    let share = |a: f32, wide: f32, b: f32, other: f32| (a + wide).min(b + other) - a.max(b);
    share(ax, aw, bx, bw) > SPACE_AROUND_LETTERS && share(ay, ah, by, bh) > SPACE_AROUND_LETTERS
}

pub fn for_each_at_the_same_time<T: Sync>(all: &[T], check: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    let take_the_next = || all.get(next.fetch_add(1, Ordering::Relaxed));
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..cores.min(all.len()) {
            scope.spawn(|| std::iter::from_fn(take_the_next).for_each(&check));
        }
    });
}

fn every_design_with<'a>(scenes: impl Fn(&str) -> Vec<&'a str>) -> Vec<(&'static str, &'a str)> {
    DESIGNS.iter().flat_map(|design| scenes(design.id).into_iter().map(|scene| (design.id, scene))).collect()
}

#[test]
fn every_design_draws_every_scene() {
    let is_checked_in =
        |design: &str, scene: &Scene| scene.is_drawn_in(design) && scene.shows == Shows::AScreenOfTheApp;
    let scenes_of = |design: &str| {
        demo::SCENES.iter().filter(|scene| is_checked_in(design, scene)).map(|scene| scene.name).collect()
    };
    for_each_at_the_same_time(&every_design_with(scenes_of), |&(design, scene)| {
        let mut rt = open_in(design, scene);
        rt.frame(FRAME);
        let words = rt.state.desk.script.head.join(" ");
        let s = &rt.state;
        let is_home = s.pages.is_empty() && s.step.is_none() && s.ad.is_none();
        if is_home && !s.is_serious() {
            let is_said = labels(&rt).iter().any(|label| label.contains(&words));
            assert!(is_said, "{design} {scene} does not say {words}");
        }
        swipe(&mut rt, 180.0, 700.0, 100.0);
        wait(&mut rt, 30);
        rt.frame(FRAME);
        assert!(rt.elements().len() > 10, "{design} {scene}");
    });
}

#[test]
fn a_step_without_paint_lays_out_what_a_painted_frame_does() {
    let scenes = |_: &str| vec!["rain", "rain-day", "settings", "cities", "map"];
    for_each_at_the_same_time(&every_design_with(scenes), |&(design, scene)| {
        let mut painted = unopened(design, scene, PHONE);
        for _ in 0..FRAMES_TO_OPEN {
            painted.frame(FRAME);
        }
        let stepped = open_in(design, scene);
        assert_eq!(format!("{:?}", painted.elements()), format!("{:?}", stepped.elements()), "{design} {scene}");
    });
}

#[test]
fn no_window_is_too_narrow() {
    for design in DESIGNS {
        for width in [1.0, 60.0, 100.0, 123.0, 124.0, 180.0] {
            assert!(open_in_a_window(design.id, "rain", (width, 800.0)).elements().len() > 10, "{} {width}", design.id);
        }
    }
}

#[test]
fn every_design_opens_an_hour_and_a_day() {
    for design in DESIGNS {
        for scene in ["rain", "settings", "rain-day"] {
            let mut rt = open_in(design.id, scene);
            let time = rt.state.now / HOUR * HOUR + 12 * HOUR;
            tap_on_the_home_screen(&mut rt, widget::Tap::Hour(time));
            assert_eq!((rt.state.hour, rt.state.pages.len()), (Some(time), 0), "{} {scene}", design.id);
            let row = tops(&rt, &format!("hour{time}"))[0];
            assert!((0.0..700.0).contains(&row), "{} {scene}: the hour is out of sight, at {row}", design.id);
            rt.update(|s, _| assert!(s.back() && s.hour.is_none(), "back closes the hour first"));
        }
    }
}

#[test]
fn the_last_hour_of_today_opens_when_the_source_gives_no_earlier_one() {
    for_each_at_the_same_time(DESIGNS, |design| {
        let rt = open_in(design.id, &format!("{}-last-hour", design.id));
        assert_eq!(rt.state.report().unwrap().days[0].hours.len(), 1);
        let row = tops(&rt, &format!("hour{}", rt.state.hour.unwrap()));
        assert!(row.iter().all(|top| top.is_finite()) && !row.is_empty(), "{}: {row:?}", design.id);
    });
}

#[test]
fn a_design_is_picked_and_an_unknown_one_costs_nothing() {
    let mut rt = open("rain");
    rt.update(|s, _| s.settings.design_id = "teletext".into());
    wait(&mut rt, 10);
    assert_eq!((rt.state.design().id, theme_on_screen(&rt).corner(18.0)), ("teletext", 0.0));
    let old: Settings = serde_json::from_str(r#"{"design":"from the future","always_print":true}"#).unwrap();
    assert!(old.always_print);
    assert_eq!(design::find_or_first(&old.design_id).id, "classic");
    assert_eq!(design::find_or_first("").id, "classic");
}
