use super::*;
use crate::ui::tide::Side;
use rune::{Haptic, ImpactStrength};

fn starts_and_middles_of_visible_hours(rt: &Runtime<State>) -> Vec<(UnixSeconds, f32)> {
    let clear_of_the_bottom_bar = 20.0..710.0;
    let first = rt.state.now / HOUR * HOUR;
    let times = (0..24).map(|ahead| first + ahead * HOUR);
    let middle = |time| Some(tops(rt, &format!("hour{time}")).first()? + design::classic::strip::ROW / 2.0);
    let visible = times.filter_map(|time| Some((time, middle(time)?)));
    visible.filter(|(_, y)| clear_of_the_bottom_bar.contains(y)).collect()
}

#[test]
fn the_bubble_turns_from_one_hour_to_the_next() {
    let mut rt = open("rain");
    rt.poll = Some(State::before_every_frame);
    rt.check_live_only(false);
    swipe(&mut rt, 180.0, 600.0, 300.0);
    wait(&mut rt, 120);
    let (_, y) = starts_and_middles_of_visible_hours(&rt)[0];
    rt.touch(1, TouchPhase::Started, 190.0, y, 0.0);
    wait(&mut rt, 45);
    assert_eq!(rt.state.classic.marks.share.get(), 1.0, "the first card has nothing to turn from");
    rt.touch(1, TouchPhase::Moved, 190.0, y + 100.0, 46.0 * FRAME);
    wait(&mut rt, 6);
    let share = rt.state.classic.marks.share.get();
    assert!(share > 0.0 && share < 1.0, "jumped to the next hour's card: {share}");
    wait(&mut rt, 30);
    assert_eq!(rt.state.classic.marks.share.get(), 1.0, "never arrived");
}

#[test]
fn a_bubble_follows_its_hour_and_leaves_with_it() {
    let mut rt = open("rain");
    for _ in 0..3 {
        swipe(&mut rt, 180.0, 600.0, 480.0);
        wait(&mut rt, 120);
    }
    let on_screen = starts_and_middles_of_visible_hours(&rt);
    let &(time, y) = on_screen.last().expect("an hour on screen");
    tap(&mut rt, 60.0, y);
    wait(&mut rt, 60);
    assert_eq!(rt.state.hour, Some(time));
    assert_eq!(starts_and_middles_of_visible_hours(&rt), on_screen, "the page moved");
    let (mut sides, mut frames) = (Vec::new(), 0);
    while let Some(picked) = rt.state.hour {
        swipe(&mut rt, 20.0, 400.0, 380.0);
        wait(&mut rt, 40);
        if rt.state.hour == Some(picked) {
            let bubble = tops(&rt, "bubble")[0];
            assert!((0.0..=600.0).contains(&bubble), "cut off at {bubble}, {:?}", rt.state.classic.side_of_the_bubble);
            sides.push(rt.state.classic.side_of_the_bubble);
        }
        frames += 1;
        assert!(frames < 100, "never closed");
    }
    sides.dedup();
    assert_eq!(sides, [Side::Above, Side::Below]);
    assert!(tops(&rt, &format!("hour{time}"))[0] < 0.0, "closed while its hour was on screen");
}

#[test]
fn a_bubble_glides_to_the_other_side() {
    let mut rt = open("rain");
    for _ in 0..3 {
        swipe(&mut rt, 180.0, 600.0, 480.0);
        wait(&mut rt, 120);
    }
    let &(time, y) = starts_and_middles_of_visible_hours(&rt).last().expect("an hour on screen");
    tap(&mut rt, 60.0, y);
    wait(&mut rt, 60);
    let start = tops(&open("rain"), "strip")[0];
    let no_room_left_above_the_hour = start - tops(&rt, "strip")[0] + tops(&rt, "bubble")[0] + 20.0;
    rt.update(move |_, tx| tx.scroll_to("forecast", 0.0, no_room_left_above_the_hour));
    let below_its_hour = |rt: &Runtime<State>| tops(rt, "bubble")[0] - tops(rt, &format!("hour{time}"))[0];
    let mut path = vec![below_its_hour(&rt)];
    for _ in 0..60 {
        rt.frame(FRAME);
        path.push(below_its_hour(&rt));
    }
    assert!(path[0] < -100.0 && path[path.len() - 1] > design::classic::strip::ROW, "never moved over: {path:?}");
    let steps: Vec<f32> = path.windows(2).map(|p| (p[1] - p[0]).abs()).collect();
    assert!(steps.iter().all(|&step| step < 40.0), "jumped: {steps:?}");
}

#[test]
fn a_bubble_replaces_nothing_in_the_hours() {
    let mut rt = open("rain");
    swipe(&mut rt, 180.0, 600.0, 300.0);
    wait(&mut rt, 120);
    let paths = |rt: &Runtime<State>| {
        let elements = rt.elements().into_iter().map(|e| e.path);
        elements.filter(|path| path.contains("strip/")).collect::<Vec<_>>()
    };
    let before = paths(&rt);
    assert!(!before.is_empty());
    let (_, y) = starts_and_middles_of_visible_hours(&rt)[1];
    tap(&mut rt, 60.0, y);
    wait(&mut rt, 60);
    assert!(rt.state.hour.is_some());
    let mut during = paths(&rt);
    during.retain(|path| !path.contains("/marks/"));
    assert_eq!(during, before, "an element with another path is a new one, and fades in");
}

fn x_of_the_temperature_line(rt: &Runtime<State>, y: f32) -> f32 {
    let elements = rt.elements();
    let threads = elements.iter().filter(|e| e.key.as_deref() == Some("thread"));
    let mut rects = threads.map(|e| e.rect).filter(|rect| (rect[1]..rect[1] + rect[3]).contains(&y));
    rects.next().map(|rect| rect[0] + rect[2] / 2.0).expect("a line in the row")
}

struct DragOnTheLine {
    opens_the_bubble_first: bool,
    rests_for_frames: usize,
}

struct Dragged {
    page_scrolled: f32,
    bubble_moved_hours: Option<i64>,
}

fn drag_the_line_up_200_points(rt: &mut Runtime<State>, drag: DragOnTheLine) -> Dragged {
    let DragOnTheLine { opens_the_bubble_first, rests_for_frames: rest } = drag;
    for _ in 0..3 {
        swipe(rt, 180.0, 600.0, 480.0);
        wait(rt, 120);
    }
    let &(time, y) =
        starts_and_middles_of_visible_hours(rt).iter().rfind(|(_, y)| *y < 600.0).expect("an hour on screen");
    let x = x_of_the_temperature_line(rt, y);
    if opens_the_bubble_first {
        tap(rt, 60.0, y);
        wait(rt, 60);
    }
    let page = tops(rt, "strip")[0];
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    wait(rt, rest);
    let mut row = tops(rt, "picked").first().copied();
    let mut bubble = tops(rt, "bubble").first().copied();
    let mut steps = Vec::new();
    for k in 0..40 {
        const TOUCHES_REPORTED_PER_FRAME: usize = 4;
        for part in 1..=TOUCHES_REPORTED_PER_FRAME {
            let moves = k as f64 + part as f64 / TOUCHES_REPORTED_PER_FRAME as f64;
            rt.touch(1, TouchPhase::Moved, x, y - 5.0 * moves as f32, (rest as f64 + moves) * FRAME);
        }
        rt.frame(FRAME);
        let side = tops(rt, "bubble").first().copied();
        if let (Some(was), Some(now)) = (bubble, side) {
            assert!((now - was).abs() < 40.0, "jumped from {was} to {now}, maybe while changing sides");
        }
        bubble = side;
        let now = tops(rt, "picked").first().copied();
        steps.extend(row.zip(now).map(|(was, now)| was - now));
        row = now;
    }
    let is_held = rest > 30;
    if is_held {
        let keeps_the_fingers_pace = steps.len() == 40 && steps.iter().all(|step| (step - 5.0).abs() < 0.1);
        assert!(keeps_the_fingers_pace, "stopped or leapt: {steps:?}");
    }
    rest_so_that_nothing_coasts(rt);
    rt.touch(1, TouchPhase::Ended, x, y - 200.0, (rest + 71) as f64 * FRAME);
    wait(rt, 60);
    assert!(rt.state.classic.held_at_scroll.is_none());
    Dragged {
        page_scrolled: page - tops(rt, "strip")[0],
        bubble_moved_hours: rt.state.hour.map(|picked| (picked - time) / HOUR),
    }
}

fn rest_so_that_nothing_coasts(rt: &mut Runtime<State>) {
    wait(rt, 30);
}

fn assert_only_the_bubble_moved(Dragged { page_scrolled, bubble_moved_hours: moved }: Dragged) {
    assert_eq!(page_scrolled, 0.0);
    assert!(moved.is_some_and(|hours| (-8..=-7).contains(&hours)), "moved {moved:?} hours");
}

#[test]
fn holding_the_line_moves_the_bubble_and_not_the_page() {
    for opens_the_bubble_first in [true, false] {
        let drag = DragOnTheLine { opens_the_bubble_first, rests_for_frames: 45 };
        assert_only_the_bubble_moved(drag_the_line_up_200_points(&mut open("rain"), drag));
    }
}

#[test]
fn a_held_finger_builds_only_the_bubble_again() {
    let mut rt = open("rain");
    let builds_the_page_to_look_for_mistakes = false;
    rt.check_live_only(builds_the_page_to_look_for_mistakes);
    swipe(&mut rt, 180.0, 600.0, 300.0);
    wait(&mut rt, 120);
    let (time, y) = starts_and_middles_of_visible_hours(&rt)[0];
    rt.touch(1, TouchPhase::Started, 190.0, y, 0.0);
    wait(&mut rt, 45);
    let commits = rt.stats.commits;
    for k in 1..=10 {
        rt.touch(1, TouchPhase::Moved, 190.0, y + k as f32, (45 + k) as f64 * FRAME);
        rt.frame(FRAME);
    }
    assert_eq!(rt.stats.commits, commits, "built something while the finger stayed within the hour");
    for k in 1..=4 {
        rt.touch(1, TouchPhase::Moved, 190.0, y + 25.0 * k as f32, (55 + k) as f64 * FRAME);
        rt.frame(FRAME);
        let picked = rt.state.hour.expect("an open bubble");
        assert!(picked > time);
        let hour = rt.state.forecast().unwrap().hours.iter().find(|hour| hour.time == picked).unwrap();
        let gust = rt.state.units().wind(hour.gust.unwrap());
        let says = |words: &str| {
            rt.elements().iter().any(|e| e.path.contains("/details/") && e.text.as_deref() == Some(words))
        };
        assert!(says(&gust), "the bubble does not say {gust}");
    }
    let regions = rt.retained_stats();
    assert_eq!((regions.fallbacks, regions.splices > 0), (0, true), "{regions:?}");
}

#[test]
fn letting_go_in_the_frame_of_the_last_move_settles_on_the_hour() {
    let mut rt = open("rain");
    swipe(&mut rt, 180.0, 600.0, 300.0);
    wait(&mut rt, 120);
    let (_, y) = starts_and_middles_of_visible_hours(&rt)[1];
    tap(&mut rt, 60.0, y);
    wait(&mut rt, 60);
    rt.take_haptics();
    rt.touch(1, TouchPhase::Started, 190.0, y, 0.0);
    wait(&mut rt, 45);
    rt.touch(1, TouchPhase::Moved, 190.0, y + 60.0, 45.5 * FRAME);
    rt.touch(1, TouchPhase::Ended, 190.0, y + 60.0, 46.0 * FRAME);
    wait(&mut rt, 60);
    let picked = rt.state.hour.expect("an open bubble");
    assert_eq!(rt.state.classic.held_at_scroll, None);
    assert_eq!(tops(&rt, "picked"), tops(&rt, &format!("hour{picked}")));
    assert_eq!(rt.take_haptics(), [Haptic::Impact(ImpactStrength::Heavy), Haptic::Selection]);
}

#[test]
fn holding_the_line_still_closes_nothing() {
    let mut rt = open("rain");
    swipe(&mut rt, 180.0, 600.0, 300.0);
    wait(&mut rt, 120);
    let (time, y) = starts_and_middles_of_visible_hours(&rt)[1];
    tap(&mut rt, 60.0, y);
    wait(&mut rt, 60);
    rt.touch(1, TouchPhase::Started, 190.0, y, 0.0);
    wait(&mut rt, 45);
    rt.touch(1, TouchPhase::Ended, 190.0, y, 45.0 * FRAME);
    wait(&mut rt, 60);
    assert_eq!(rt.state.hour, Some(time));
    wait(&mut rt, 60);
    tap(&mut rt, 190.0, y);
    wait(&mut rt, 2);
    assert_eq!(rt.state.hour, None, "a tap there still closes it");
}

#[test]
fn an_open_bubble_goes_with_a_finger_on_the_line_at_once() {
    let mut rt = open("rain");
    let drag = DragOnTheLine { opens_the_bubble_first: true, rests_for_frames: 1 };
    assert_only_the_bubble_moved(drag_the_line_up_200_points(&mut rt, drag));
    assert_eq!(tops(&rt, "picked"), tops(&rt, &format!("hour{}", rt.state.hour.unwrap())));
    for x_beside_the_line in [60.0, 330.0] {
        let mut rt = open("rain");
        swipe(&mut rt, 180.0, 600.0, 300.0);
        wait(&mut rt, 120);
        let y = starts_and_middles_of_visible_hours(&rt)[2].1;
        tap(&mut rt, 60.0, y);
        wait(&mut rt, 60);
        let (page, picked) = (tops(&rt, "strip")[0], rt.state.hour.unwrap());
        swipe(&mut rt, x_beside_the_line, 500.0, 440.0);
        wait(&mut rt, 60);
        assert!(tops(&rt, "strip")[0] < page - 30.0, "did not scroll at {x_beside_the_line}");
        assert!(rt.state.hour.is_none_or(|hour| hour == picked));
    }
}

#[test]
fn other_drags_on_the_line_scroll() {
    let drag = DragOnTheLine { opens_the_bubble_first: false, rests_for_frames: 1 };
    let Dragged { page_scrolled, bubble_moved_hours } = drag_the_line_up_200_points(&mut open("rain"), drag);
    assert!(page_scrolled > 150.0, "scrolled {page_scrolled}");
    assert_eq!(bubble_moved_hours, None);
}

#[test]
fn a_bubble_closes_from_the_hour_itself_and_back() {
    let mut rt = open("rain");
    swipe(&mut rt, 180.0, 600.0, 400.0);
    wait(&mut rt, 120);
    let (time, y) = starts_and_middles_of_visible_hours(&rt)[0];
    tap(&mut rt, 60.0, y);
    assert_eq!(rt.state.hour, Some(time));
    tap(&mut rt, 60.0, y);
    assert_eq!(rt.state.hour, None);
    tap(&mut rt, 60.0, y);
    assert!(rt.state.back());
    assert_eq!(rt.state.hour, None);
    assert!(!rt.state.back());
}
