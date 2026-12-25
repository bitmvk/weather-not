use super::*;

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

fn speaks_of_now(rt: &Runtime<State>) -> bool {
    let words = rt.state.desk.script.head.join(" ");
    labels(rt).iter().any(|label| label.starts_with(&words))
}

#[test]
fn a_finger_on_the_bars_shows_another_hour_until_it_lets_go() {
    let mut rt = open_and_moving("rain");
    let y = middle_of_the_bars(&rt);
    put_a_finger_down(&mut rt, y);
    assert!(rt.state.pixel.hour_under_the_finger.is_none(), "it may be about to scroll");
    move_the_finger_right(&mut rt, y);
    let hour = rt.state.pixel.hour_under_the_finger.expect("an hour");
    let hours_ahead = hour / HOUR - rt.state.now / HOUR;
    let two_thirds_along_the_bars = 17..=19;
    assert!(two_thirds_along_the_bars.contains(&hours_ahead), "{hours_ahead} hours ahead");
    assert!(!speaks_of_now(&rt), "Barry goes on about now");
    let said = labels(&rt);
    wait(&mut rt, 60);
    assert_eq!(labels(&rt), said, "he changes his mind under the finger");
    rt.touch(1, TouchPhase::Ended, X_OF_THE_FIRST_TOUCH + 200.0, y, 2.0);
    wait(&mut rt, 2);
    assert!(rt.state.pixel.hour_under_the_finger.is_none() && speaks_of_now(&rt));
}

#[test]
fn a_finger_that_moves_up_from_the_bars_scrolls_the_page() {
    let mut rt = open_and_moving("rain");
    let y = middle_of_the_bars(&rt);
    swipe(&mut rt, 180.0, y, y - 300.0);
    assert!(rt.state.pixel.hour_under_the_finger.is_none());
    assert!(middle_of_the_bars(&rt) < y - 100.0);
}

#[test]
fn an_hour_that_has_begun_is_shown_as_now() {
    let mut rt = open_and_moving("pixel-peek");
    assert!(!speaks_of_now(&rt));
    rt.update(|s, _| s.now = s.pixel.hour_under_the_finger.expect("a peek"));
    wait(&mut rt, 2);
    assert!(speaks_of_now(&rt));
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
