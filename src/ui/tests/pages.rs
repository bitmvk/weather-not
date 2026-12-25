use super::*;
use crate::weather::DAY;
use rune::{Haptic, ImpactStrength};

#[test]
fn pages_keep_touches_from_the_forecast() {
    for scene in ["settings", "lines", "about"] {
        let mut rt = open(scene);
        let (before, pages) = (what_a_stray_press_on_the_forecast_changes(&rt), rt.state.pages.clone());
        const LEFT_OF_EVERY_BUTTON: f32 = 8.0;
        for y in (70..790).step_by(24) {
            tap(&mut rt, LEFT_OF_EVERY_BUTTON, y as f32);
            swipe(&mut rt, LEFT_OF_EVERY_BUTTON, y as f32, y as f32 - 150.0);
            wait(&mut rt, 20);
            assert_eq!(what_a_stray_press_on_the_forecast_changes(&rt), before, "{scene} at {y}");
            assert_eq!(rt.state.pages, pages, "{scene} at {y}");
        }
    }
}

#[test]
fn swiping_the_lines_scrolls_and_opens_nothing() {
    let mut rt = open("lines");
    let before = what_a_stray_press_on_the_forecast_changes(&rt);
    for y in (120..780).step_by(33) {
        let list = tops(&rt, "group Rain")[0];
        swipe(&mut rt, 180.0, y as f32, y as f32 - 90.0);
        wait(&mut rt, 60);
        assert!(tops(&rt, "group Rain")[0] < list - 50.0, "did not scroll from {y}");
        assert_eq!(rt.state.pages, [Page::Settings, Page::Lines][1..], "opened something from {y}");
        assert_eq!(rt.state.scene_of_all_lines, None, "picked a filter from {y}");
        assert_eq!(what_a_stray_press_on_the_forecast_changes(&rt), before, "touched the forecast from {y}");
    }
}

#[test]
fn presses_can_be_felt() {
    let mut rt = open("rain");
    for [x, y] in [[180.0, 757.0], [180.0, 100.0], [42.0, 757.0], [30.0, 40.0]] {
        rt.take_haptics();
        tap(&mut rt, x, y);
        wait(&mut rt, 60);
        assert_eq!(rt.take_haptics(), [Haptic::Impact(ImpactStrength::Light)], "at {x}, {y}");
    }
}

#[test]
fn pulling_past_the_top_shows_more_sky() {
    for scene in ["mild", "mild-day"] {
        let mut rt = open(scene);
        let on_the_top_page = |rt: &Runtime<State>, key: &str| *tops(rt, key).last().unwrap();
        let (sky, strip) = (on_the_top_page(&rt, "sky"), on_the_top_page(&rt, "strip"));
        rt.touch(1, TouchPhase::Started, 180.0, 300.0, 0.0);
        for k in 1..=12 {
            rt.touch(1, TouchPhase::Moved, 180.0, 300.0 + 20.0 * k as f32, k as f64 * FRAME);
            rt.frame(FRAME);
        }
        assert!(on_the_top_page(&rt, "strip") > strip + 30.0, "{scene} did not stretch");
        assert_eq!(on_the_top_page(&rt, "sky"), sky, "{scene}");
    }
}

#[test]
fn a_day_opens_its_own_page_and_steps_to_others() {
    let mut rt = open("rain-day");
    let Some(Page::Day(thursday)) = rt.state.pages.last().cloned() else { panic!("no day page") };
    let before = what_a_stray_press_on_the_forecast_changes(&rt).1;
    swipe(&mut rt, 180.0, 600.0, 300.0);
    wait(&mut rt, 120);
    assert_eq!(what_a_stray_press_on_the_forecast_changes(&rt).1, before, "touched the forecast underneath");
    assert!(rt.state.classic.sky_hidden);
    let (last_day_in_the_calendar, back_arrow) = ([330.0, 34.0], [26.0, 34.0]);
    tap(&mut rt, last_day_in_the_calendar[0], last_day_in_the_calendar[1]);
    wait(&mut rt, 60);
    assert_eq!(rt.state.pages, [Page::Day(thursday + 4 * DAY)]);
    tap(&mut rt, back_arrow[0], back_arrow[1]);
    wait(&mut rt, 60);
    assert!(rt.state.pages.is_empty());
    assert!(tops(&rt, "day page").is_empty());
}

#[test]
fn swiping_the_forecast_presses_nothing() {
    for (x, from) in [(180.0, 200.0), (180.0, 420.0), (180.0, 757.0), (42.0, 757.0), (318.0, 757.0)] {
        let mut rt = open("rain");
        swipe(&mut rt, x, from, from - 200.0);
        wait(&mut rt, 60);
        let s = &rt.state;
        assert!(s.pages.is_empty() && !s.cities_open && s.desk.writing == 3, "pressed something at {x}, {from}");
    }
}
