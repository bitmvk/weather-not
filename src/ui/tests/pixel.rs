use super::*;
use crate::ui::parts::family;
use crate::weather::Forecast;

const X_OF_THE_FIRST_TOUCH: f32 = 60.0;

fn open_and_moving(scene: &str) -> Runtime<State> {
    let mut rt = open_in("pixel", scene);
    rt.poll = Some(State::before_every_frame);
    wait(&mut rt, 10);
    rt
}

fn put_a_finger_down(rt: &mut Runtime<State>, y: f32) {
    rt.touch(1, TouchPhase::Started, X_OF_THE_FIRST_TOUCH, y, 0.0);
    rt.frame(FRAME);
}

fn move_the_finger_right(rt: &mut Runtime<State>, y: f32) {
    for k in 1..=20 {
        rt.touch(1, TouchPhase::Moved, X_OF_THE_FIRST_TOUCH + 10.0 * k as f32, y, k as f64 * FRAME);
        rt.frame(FRAME);
    }
}

fn middle_of_the_bars(rt: &Runtime<State>) -> f32 {
    let is_bars = |label: &String| label.contains("Drag along");
    let bars = rt.elements().into_iter().find(|e| e.label.as_ref().is_some_and(is_bars));
    bars.expect("bars").rect[1] + 60.0
}

fn hour_held(rt: &Runtime<State>) -> Option<i64> {
    rt.state.pixel.held.map(|held| held.time)
}

fn what_barry_says(rt: &Runtime<State>) -> Option<String> {
    let above_the_bars = labels(rt).into_iter().take_while(|label| !label.contains("Drag along"));
    above_the_bars.last()
}

fn a_new_forecast_arrives(rt: &mut Runtime<State>, seconds_later: i64, change: fn(&mut Forecast)) {
    rt.update(|s, _| {
        let place = s.place().expect("a place").clone();
        let mut forecast = (**s.forecast().expect("a forecast")).clone();
        change(&mut forecast);
        s.show_sample(place, forecast, s.now + seconds_later, 2);
    });
    wait(rt, 30);
}

fn speaks_of_now(rt: &Runtime<State>) -> bool {
    let words = rt.state.desk.script.head.join(" ");
    labels(rt).iter().any(|label| label.starts_with(&words))
}

#[test]
fn a_finger_on_the_bars_shows_another_hour_until_it_lets_go() {
    let mut rt = open_and_moving("rain");
    let y = middle_of_the_bars(&rt);
    put_a_finger_down(&mut rt, y);
    assert!(hour_held(&rt).is_none(), "it may be about to scroll");
    move_the_finger_right(&mut rt, y);
    let hour = hour_held(&rt).expect("an hour");
    let hours_ahead = hour / HOUR - rt.state.now / HOUR;
    let two_thirds_along_the_bars = 17..=19;
    assert!(two_thirds_along_the_bars.contains(&hours_ahead), "{hours_ahead} hours ahead");
    assert!(!speaks_of_now(&rt), "Barry goes on about now");
    let said = labels(&rt);
    wait(&mut rt, 60);
    assert_eq!(labels(&rt), said, "he changes his mind under the finger");
    rt.touch(1, TouchPhase::Ended, X_OF_THE_FIRST_TOUCH + 200.0, y, 2.0);
    wait(&mut rt, 2);
    assert!(hour_held(&rt).is_none() && speaks_of_now(&rt));
}

#[test]
fn a_finger_that_moves_up_from_the_bars_scrolls_the_page() {
    let mut rt = open_and_moving("rain");
    let y = middle_of_the_bars(&rt);
    swipe(&mut rt, 180.0, y, y - 300.0);
    assert!(hour_held(&rt).is_none());
    assert!(middle_of_the_bars(&rt) < y - 100.0);
}

#[test]
fn an_hour_that_has_begun_is_shown_as_now() {
    let mut rt = open_and_moving("pixel-peek");
    assert!(!speaks_of_now(&rt));
    rt.update(|s, _| s.now = s.pixel.held.expect("a held hour").time);
    wait(&mut rt, 2);
    assert!(speaks_of_now(&rt));
}

#[test]
fn a_held_hour_and_what_barry_says_of_it_stay_as_the_clock_passes_another() {
    let mut rt = open_and_moving("rain");
    let y = middle_of_the_bars(&rt);
    put_a_finger_down(&mut rt, y);
    move_the_finger_right(&mut rt, y);
    let (hour, words) = (hour_held(&rt), what_barry_says(&rt));
    for _ in 0..3 {
        a_new_forecast_arrives(&mut rt, HOUR, |_| ());
        assert_eq!((hour_held(&rt), what_barry_says(&rt)), (hour, words.clone()));
    }
    rt.touch(1, TouchPhase::Ended, X_OF_THE_FIRST_TOUCH + 200.0, y, 3.0);
    wait(&mut rt, 2);
    assert!(hour_held(&rt).is_none() && speaks_of_now(&rt));
}

#[test]
fn a_finger_keeps_its_hour_as_an_advisory_goes_and_comes() {
    let mut rt = open_and_moving("advisory");
    let y = middle_of_the_bars(&rt);
    put_a_finger_down(&mut rt, y);
    move_the_finger_right(&mut rt, y);
    let hour = hour_held(&rt);
    assert!(hour.is_some());
    let is_there = |rt: &Runtime<State>| labels(rt).iter().any(|label| label == "Winter Weather Advisory");
    assert!(is_there(&rt));
    a_new_forecast_arrives(&mut rt, 0, |forecast| forecast.alerts.clear());
    assert_eq!((is_there(&rt), hour_held(&rt)), (false, hour));
    rt.update(|s, _| demo::warn(s, false));
    wait(&mut rt, 30);
    assert_eq!((is_there(&rt), hour_held(&rt)), (true, hour));
}

#[test]
fn barrys_line_is_typed_a_few_letters_at_a_time() {
    let mut rt = open_in("pixel", "rain");
    rt.poll = Some(|s, clock, tx| (s.design().step)(s, clock, tx));
    let line = rt.state.desk.script.head.join("");
    let letters_on_screen = |rt: &Runtime<State>| {
        let typed = |text: &String| !text.is_empty() && line.contains(text.as_str());
        rt.elements().into_iter().filter_map(|e| e.text).filter(typed).map(|text| text.len()).sum::<usize>()
    };
    assert_eq!(letters_on_screen(&rt), line.len(), "a picture of a scene has the whole line");
    rt.update(|s, _| {
        s.frozen = false;
        s.pixel = design::pixel::Own::default();
    });
    let mut typed = Vec::new();
    for _ in 0..3 {
        wait(&mut rt, 12);
        typed.push(letters_on_screen(&rt));
    }
    assert!(typed.is_sorted_by(|before, after| before < after) && typed[2] < line.len(), "{typed:?} of {line}");
    wait(&mut rt, 300);
    assert_eq!(letters_on_screen(&rt), line.len());
}

#[test]
fn a_severe_warning_is_in_plain_print_on_every_page() {
    let mut rt = open_in("pixel", "warning");
    for font in FONTS {
        rt.add_static_font(font);
    }
    let family_of_the_title = |rt: &Runtime<State>| {
        let is_title = |e: &rune::ElementInfo| e.text.as_deref() == Some("Winter Storm Warning");
        let mut titles = rt.elements().into_iter().filter(is_title);
        titles.next_back().and_then(|title| title.text_style).and_then(|style| style.family)
    };
    wait(&mut rt, 2);
    assert_eq!(family_of_the_title(&rt).as_deref(), Some(family::PRINT), "on the forecast");
    rt.update(|s, _| s.open(Page::Alerts));
    wait(&mut rt, 60);
    assert_eq!(family_of_the_title(&rt).as_deref(), Some(family::PRINT), "on the page of the warnings");
}

fn pictures_in_a_second(rt: &mut Runtime<State>) -> u32 {
    wait(rt, 40);
    let before = rt.state.pixel.beats();
    wait(rt, 60);
    rt.state.pixel.beats() - before
}

#[test]
fn dots_move_only_where_they_are_seen() {
    let mut rt = open_and_moving("rain");
    let pictures = pictures_in_a_second(&mut rt);
    assert!((9..=13).contains(&pictures), "{pictures} pictures in a second");
    rt.update(|s, _| s.open(Page::Settings));
    assert_eq!(pictures_in_a_second(&mut rt), 0, "under the settings");
    rt.update(|s, _| assert!(s.back()));
    assert!(pictures_in_a_second(&mut rt) > 0, "never starts again");
    for _ in 0..3 {
        swipe(&mut rt, 180.0, 700.0, 100.0);
    }
    wait(&mut rt, 120);
    assert_eq!(pictures_in_a_second(&mut rt), 0, "scrolled out of sight");
    for _ in 0..8 {
        swipe(&mut rt, 180.0, 100.0, 700.0);
    }
    wait(&mut rt, 120);
    assert!(pictures_in_a_second(&mut rt) > 0, "never starts again");
}
