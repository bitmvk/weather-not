use super::*;
use crate::ui::tide::Side;
use rune::{Haptic, ImpactStrength};

pub const DESIGNS_WITH_A_BUBBLE: [&str; 8] =
    ["classic", "pixel", "material", "one-ui", "ascii", "split-flap", "shadow-box", "ink"];
const DESIGNS_THAT_TURN_ROWS_OVER_INSTEAD: [&str; 1] = ["split-flap"];
const DESIGNS_WHOSE_BUBBLE_GLIDES: [&str; 6] = ["classic", "pixel", "material", "one-ui", "shadow-box", "ink"];
const X_OF_THE_TIMES: f32 = 60.0;

fn open_with_the_hours_at(design: &str, y: f32) -> Runtime<State> {
    let mut rt = open_in(design, "rain");
    rt.poll = Some(State::before_every_frame);
    put_the_hours_at(&mut rt, y);
    rt
}

fn put_the_hours_at(rt: &mut Runtime<State>, y: f32) {
    let up = tops(rt, "strip")[0] - y;
    rt.update(move |_, tx| tx.scroll_to("forecast", 0.0, up));
    wait(rt, 60);
    assert!((tops(rt, "strip")[0] - y).abs() < 1.0, "the hours are at {}", tops(rt, "strip")[0]);
}

fn foot_of_a_bar_at_the_top(rt: &Runtime<State>) -> f32 {
    let bar = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("title"));
    bar.map_or(0.0, |bar| bar.rect[1] + bar.rect[3])
}

fn height_of_a_row(rt: &Runtime<State>) -> f32 {
    let is_an_hour = |key: &str| key.strip_prefix("hour").is_some_and(|time| time.parse::<UnixSeconds>().is_ok());
    let row = rt.elements().into_iter().find(|e| e.key.as_deref().is_some_and(is_an_hour));
    row.expect("an hour").rect[3]
}

fn starts_and_middles_of_visible_hours(rt: &Runtime<State>) -> Vec<(UnixSeconds, f32)> {
    let clear_of_the_bottom_bar = 20.0..710.0;
    let first = rt.state.now / HOUR * HOUR;
    let times = (0..24).map(|ahead| first + ahead * HOUR);
    let half_a_row = height_of_a_row(rt) / 2.0;
    let middle = |time| Some(tops(rt, &format!("hour{time}")).first()? + half_a_row);
    let visible = times.filter_map(|time| Some((time, middle(time)?)));
    visible.filter(|(_, y)| clear_of_the_bottom_bar.contains(y)).collect()
}

#[test]
fn an_open_hour_of_classic_turns_dark_with_the_phone() {
    let mut rt = open_with_the_hours_at("classic", 100.0);
    rt.poll = Some(State::before_every_frame);
    rt.update(|s, _| s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR));
    settle(&mut rt, 60);
    let is_a_dark_card = |rt: &Runtime<State>| rt.state.designs.classic.marks.arrow_color.get().luminance() < 0.2;
    assert!(!is_a_dark_card(&rt));
    rt.update(|s, _| s.appearance_of_the_phone.is_dark = true);
    settle(&mut rt, 60);
    assert!(is_a_dark_card(&rt));
}

#[test]
fn the_bubble_turns_from_one_hour_to_the_next() {
    let mut rt = open_with_the_hours_at("classic", 100.0);
    rt.check_live_only(false);
    let (_, y) = starts_and_middles_of_visible_hours(&rt)[0];
    let x = x_of_the_temperature_line(&rt, y);
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    wait(&mut rt, 45);
    assert_eq!(rt.state.designs.classic.marks.share.get(), 1.0, "the first card has nothing to turn from");
    rt.touch(1, TouchPhase::Moved, x, y + 100.0, 46.0 * FRAME);
    wait(&mut rt, 6);
    let share = rt.state.designs.classic.marks.share.get();
    assert!(share > 0.0 && share < 1.0, "jumped to the next hour's card: {share}");
    wait(&mut rt, 30);
    assert_eq!(rt.state.designs.classic.marks.share.get(), 1.0, "never arrived");
}

#[test]
fn a_bubble_follows_its_hour_and_leaves_with_it() {
    let is_a_bubble_that_floats = |design: &&str| !DESIGNS_THAT_TURN_ROWS_OVER_INSTEAD.contains(design);
    let floating: Vec<_> = DESIGNS_WITH_A_BUBBLE.into_iter().filter(is_a_bubble_that_floats).collect();
    for_each_at_the_same_time(&floating, |&design| {
        let mut rt = open_with_the_hours_at(design, 100.0);
        let on_screen = starts_and_middles_of_visible_hours(&rt);
        let &(time, y) = on_screen.last().expect("an hour on screen");
        tap(&mut rt, X_OF_THE_TIMES, y);
        wait(&mut rt, 60);
        assert_eq!(rt.state.hour, Some(time));
        assert_eq!(starts_and_middles_of_visible_hours(&rt), on_screen, "the page moved");
        let (mut sides, mut frames) = (Vec::new(), 0);
        while let Some(picked) = rt.state.hour {
            swipe(&mut rt, 20.0, 400.0, 380.0);
            wait(&mut rt, 40);
            if rt.state.hour == Some(picked) {
                let bubble = tops(&rt, "bubble")[0];
                assert!((0.0..=600.0).contains(&bubble), "cut off at {bubble}, {:?}", rt.state.bubble.side_of_the_row);
                sides.push(rt.state.bubble.side_of_the_row);
            }
            frames += 1;
            assert!(frames < 100, "never closed");
        }
        sides.dedup();
        assert_eq!(sides, [Side::Above, Side::Below]);
        let left_at = tops(&rt, &format!("hour{time}"))[0];
        assert!(left_at < foot_of_a_bar_at_the_top(&rt), "closed while its hour was on screen, at {left_at}");
    });
}

#[test]
fn a_bubble_glides_to_the_other_side() {
    for design in DESIGNS_WHOSE_BUBBLE_GLIDES {
        let mut rt = open_with_the_hours_at(design, 0.0);
        let &(time, y) = starts_and_middles_of_visible_hours(&rt).last().expect("an hour on screen");
        tap(&mut rt, X_OF_THE_TIMES, y);
        wait(&mut rt, 60);
        let start = tops(&open_in(design, "rain"), "strip")[0];
        let no_room_left_above_the_hour = start - tops(&rt, "strip")[0] + tops(&rt, "bubble")[0] + 20.0;
        rt.update(move |_, tx| tx.scroll_to("forecast", 0.0, no_room_left_above_the_hour));
        let below_its_hour = |rt: &Runtime<State>| tops(rt, "bubble")[0] - tops(rt, &format!("hour{time}"))[0];
        let mut path = vec![below_its_hour(&rt)];
        for _ in 0..60 {
            rt.frame(FRAME);
            path.push(below_its_hour(&rt));
        }
        assert!(path[0] < -100.0 && path[path.len() - 1] > height_of_a_row(&rt), "never moved over: {path:?}");
        let steps: Vec<f32> = path.windows(2).map(|p| (p[1] - p[0]).abs()).collect();
        let most_in_a_frame = (0.17 * steps.iter().sum::<f32>()).max(40.0);
        assert!(steps.iter().all(|&step| step < most_in_a_frame), "{design} jumped: {steps:?}");
    }
}

#[test]
fn a_bubble_replaces_nothing_in_the_hours() {
    for design in DESIGNS_WITH_A_BUBBLE {
        let mut rt = open_with_the_hours_at(design, 100.0);
        let paths = |rt: &Runtime<State>| {
            let elements = rt.elements().into_iter().map(|e| e.path);
            elements.filter(|path| path.contains("strip/")).collect::<Vec<_>>()
        };
        let before = paths(&rt);
        assert!(!before.is_empty());
        let (_, y) = starts_and_middles_of_visible_hours(&rt)[1];
        tap(&mut rt, X_OF_THE_TIMES, y);
        wait(&mut rt, 60);
        assert!(rt.state.hour.is_some());
        let mut during = paths(&rt);
        during.retain(|path| !["/marks/", "/picked layer/"].iter().any(|layer| path.contains(layer)));
        assert_eq!(during, before, "an element with another path is a new one, and fades in");
    }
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
    rows_the_finger_crossed: i64,
    page_scrolled: f32,
    bubble_moved_hours: Option<i64>,
}

fn drag_the_line_up_200_points(rt: &mut Runtime<State>, drag: DragOnTheLine) -> Dragged {
    let DragOnTheLine { opens_the_bubble_first, rests_for_frames: rest } = drag;
    let &(time, y) =
        starts_and_middles_of_visible_hours(rt).iter().rfind(|(_, y)| *y < 600.0).expect("an hour on screen");
    let x = x_of_the_temperature_line(rt, y);
    if opens_the_bubble_first {
        tap(rt, X_OF_THE_TIMES, y);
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
        assert!(keeps_the_fingers_pace, "{} stopped or leapt: {steps:?}", rt.state.design().id);
    }
    rest_so_that_nothing_coasts(rt);
    rt.touch(1, TouchPhase::Ended, x, y - 200.0, (rest + 71) as f64 * FRAME);
    wait(rt, 60);
    assert!(!rt.state.bubble.is_held);
    Dragged {
        rows_the_finger_crossed: (200.0 / height_of_a_row(rt)).round() as i64,
        page_scrolled: page - tops(rt, "strip")[0],
        bubble_moved_hours: rt.state.hour.map(|picked| (picked - time) / HOUR),
    }
}

fn rest_so_that_nothing_coasts(rt: &mut Runtime<State>) {
    wait(rt, 30);
}

fn assert_only_the_bubble_moved(dragged: Dragged) {
    let Dragged { rows_the_finger_crossed: rows, page_scrolled, bubble_moved_hours: moved } = dragged;
    assert_eq!(page_scrolled, 0.0);
    assert!(moved.is_some_and(|hours| (-rows..=1 - rows).contains(&hours)), "moved {moved:?} hours");
}

#[test]
fn holding_the_line_moves_the_bubble_and_not_the_page() {
    for design in DESIGNS_WHOSE_BUBBLE_GLIDES {
        for opens_the_bubble_first in [true, false] {
            let drag = DragOnTheLine { opens_the_bubble_first, rests_for_frames: 45 };
            assert_only_the_bubble_moved(drag_the_line_up_200_points(&mut open_with_the_hours_at(design, 0.0), drag));
        }
    }
}

#[test]
fn a_held_finger_builds_only_the_bubble_again() {
    for design in DESIGNS_WHOSE_BUBBLE_GLIDES {
        let mut rt = open_with_the_hours_at(design, 100.0);
        let builds_the_page_to_look_for_mistakes = false;
        rt.check_live_only(builds_the_page_to_look_for_mistakes);
        let (time, y) = starts_and_middles_of_visible_hours(&rt)[0];
        let x = x_of_the_temperature_line(&rt, y);
        rt.touch(1, TouchPhase::Started, x, y, 0.0);
        wait(&mut rt, 45);
        let (commits, row) = (rt.stats.commits, height_of_a_row(&rt));
        for k in 1..=10 {
            rt.touch(1, TouchPhase::Moved, x, y + k as f32, (45 + k) as f64 * FRAME);
            rt.frame(FRAME);
        }
        assert_eq!(rt.stats.commits, commits, "built something while the finger stayed within the hour");
        for k in 1..=4 {
            rt.touch(1, TouchPhase::Moved, x, y + row * k as f32, (55 + k) as f64 * FRAME);
            rt.frame(FRAME);
            let picked = rt.state.hour.expect("an open bubble");
            assert!(picked > time);
            let hour = rt.state.forecast().unwrap().hours.iter().find(|hour| hour.time == picked).unwrap();
            let (units, gust) = (rt.state.units(), hour.gust.unwrap());
            let ways_to_say_it = [units.wind(gust), units.wind_with_unit(gust)].map(Some);
            let is_said = |e: &rune::ElementInfo| e.path.contains("/details/") && ways_to_say_it.contains(&e.text);
            assert!(rt.elements().iter().any(is_said), "{design}: the bubble does not say {ways_to_say_it:?}");
        }
        let regions = rt.retained_stats();
        assert_eq!((regions.fallbacks, regions.splices > 0), (0, true), "{regions:?}");
    }
}

#[test]
fn letting_go_in_the_frame_of_the_last_move_settles_on_the_hour() {
    for design in DESIGNS_WHOSE_BUBBLE_GLIDES {
        let mut rt = open_with_the_hours_at(design, 100.0);
        let (_, y) = starts_and_middles_of_visible_hours(&rt)[1];
        let x = x_of_the_temperature_line(&rt, y);
        tap(&mut rt, X_OF_THE_TIMES, y);
        wait(&mut rt, 60);
        rt.take_haptics();
        rt.touch(1, TouchPhase::Started, x, y, 0.0);
        wait(&mut rt, 45);
        rt.touch(1, TouchPhase::Moved, x, y + 60.0, 45.5 * FRAME);
        rt.touch(1, TouchPhase::Ended, x, y + 60.0, 46.0 * FRAME);
        wait(&mut rt, 60);
        let picked = rt.state.hour.expect("an open bubble");
        assert!(!rt.state.bubble.is_held);
        assert_eq!(tops(&rt, "picked"), tops(&rt, &format!("hour{picked}")));
        assert_eq!(rt.take_haptics(), [Haptic::Impact(ImpactStrength::Heavy), Haptic::Selection]);
    }
}

#[test]
fn holding_the_line_still_closes_nothing() {
    for design in DESIGNS_WITH_A_BUBBLE {
        let mut rt = open_with_the_hours_at(design, 100.0);
        let (time, y) = starts_and_middles_of_visible_hours(&rt)[1];
        let x = x_of_the_temperature_line(&rt, y);
        tap(&mut rt, X_OF_THE_TIMES, y);
        wait(&mut rt, 60);
        rt.touch(1, TouchPhase::Started, x, y, 0.0);
        wait(&mut rt, 45);
        rt.touch(1, TouchPhase::Ended, x, y, 45.0 * FRAME);
        wait(&mut rt, 60);
        assert_eq!(rt.state.hour, Some(time));
        wait(&mut rt, 60);
        tap(&mut rt, x, y);
        wait(&mut rt, 2);
        assert_eq!(rt.state.hour, None, "a tap there still closes it");
    }
}

#[test]
fn an_open_bubble_goes_with_a_finger_on_the_line_at_once() {
    for design in DESIGNS_WHOSE_BUBBLE_GLIDES {
        let mut rt = open_with_the_hours_at(design, 0.0);
        let drag = DragOnTheLine { opens_the_bubble_first: true, rests_for_frames: 1 };
        assert_only_the_bubble_moved(drag_the_line_up_200_points(&mut rt, drag));
        assert_eq!(tops(&rt, "picked"), tops(&rt, &format!("hour{}", rt.state.hour.unwrap())));
        for x_beside_the_line in [X_OF_THE_TIMES, 330.0] {
            let mut rt = open_with_the_hours_at(design, 100.0);
            let y = starts_and_middles_of_visible_hours(&rt)[2].1;
            tap(&mut rt, X_OF_THE_TIMES, y);
            wait(&mut rt, 60);
            let (page, picked) = (tops(&rt, "strip")[0], rt.state.hour.unwrap());
            swipe(&mut rt, x_beside_the_line, 500.0, 440.0);
            wait(&mut rt, 60);
            assert!(tops(&rt, "strip")[0] < page - 30.0, "did not scroll at {x_beside_the_line}");
            assert!(rt.state.hour.is_none_or(|hour| hour == picked));
        }
    }
}

#[test]
fn other_drags_on_the_line_scroll() {
    for design in DESIGNS_WITH_A_BUBBLE {
        let drag = DragOnTheLine { opens_the_bubble_first: false, rests_for_frames: 1 };
        let Dragged { page_scrolled, bubble_moved_hours, .. } =
            drag_the_line_up_200_points(&mut open_with_the_hours_at(design, 0.0), drag);
        assert!(page_scrolled > 150.0, "scrolled {page_scrolled}");
        assert_eq!(bubble_moved_hours, None);
    }
}

#[test]
fn a_bubble_closes_from_the_hour_itself_and_back() {
    for design in DESIGNS_WITH_A_BUBBLE {
        let mut rt = open_with_the_hours_at(design, 100.0);
        let (time, y) = starts_and_middles_of_visible_hours(&rt)[0];
        tap(&mut rt, X_OF_THE_TIMES, y);
        assert_eq!(rt.state.hour, Some(time));
        tap(&mut rt, X_OF_THE_TIMES, y);
        assert_eq!(rt.state.hour, None);
        tap(&mut rt, X_OF_THE_TIMES, y);
        assert!(rt.state.back());
        assert_eq!(rt.state.hour, None);
        assert!(!rt.state.back());
    }
}

#[test]
fn a_bubble_opens_and_follows_a_finger_on_the_page_of_a_day() {
    const INDEX_OF_THE_DAY_IN_THE_SCENE: usize = 2;
    for design in DESIGNS_WITH_A_BUBBLE {
        let mut rt = open_in(design, "rain-day");
        rt.poll = Some(State::before_every_frame);
        let day = rt.state.report().expect("a report").days[INDEX_OF_THE_DAY_IN_THE_SCENE].start;
        let middle = |rt: &Runtime<State>, time: UnixSeconds| {
            let on_the_page_on_top = tops(rt, &format!("hour{time}")).pop();
            on_the_page_on_top.expect("an hour of the day") + height_of_a_row(rt) / 2.0
        };
        let up = middle(&rt, day + 8 * HOUR) - 400.0;
        rt.update(move |_, tx| tx.scroll_to("day", 0.0, up));
        wait(&mut rt, 60);
        let y = middle(&rt, day + 8 * HOUR);
        tap(&mut rt, X_OF_THE_TIMES, y);
        wait(&mut rt, 60);
        assert_eq!(rt.state.hour, Some(day + 8 * HOUR), "{design}");
        let two_hours_earlier = middle(&rt, day + 6 * HOUR);
        let x = x_of_the_temperature_line(&rt, y);
        swipe(&mut rt, x, y, two_hours_earlier);
        wait(&mut rt, 60);
        assert_eq!(rt.state.hour, Some(day + 6 * HOUR), "{design}");
        assert_eq!(tops(&rt, "bubble").len(), 1, "{design}");
        assert_eq!(middle(&rt, day + 8 * HOUR), y, "{design} scrolled");
    }
}

#[test]
fn todays_last_hour_opens_clear_of_the_title_and_of_the_names_of_the_columns() {
    const TITLE: &str = "Hour by hour";
    let names_above_the_hours: [(&str, &[&str]); 5] = [
        ("classic", &[TITLE, "Temp", "Feels", "km/h"]),
        ("material", &[TITLE]),
        ("one-ui", &[TITLE]),
        ("ink", &["Temp", "Feels", "km/h"]),
        ("shadow-box", &["Temp", "Feels", "km/h"]),
    ];
    for (design, names) in names_above_the_hours {
        let mut rt = open_in(design, &format!("{design}-last-hour"));
        let bubble = |rt: &Runtime<State>| {
            let bubbles = rt.elements().into_iter().filter(|e| e.key.as_deref() == Some("bubble"));
            bubbles.map(|e| e.rect).next_back()
        };
        let time = rt.state.hour.expect("the last hour is open");
        rt.update(|s, _| s.hour = None);
        wait(&mut rt, 60);
        assert_eq!(bubble(&rt), None);
        let row = tops(&rt, &format!("hour{time}")).pop().expect("the row of the last hour");
        tap(&mut rt, X_OF_THE_TIMES, row + 10.0);
        wait(&mut rt, 90);
        let [left, top, wide, tall] = bubble(&rt).unwrap_or_else(|| panic!("{design}: nothing opened"));
        let all = rt.elements();
        for name in names {
            let words = all
                .iter()
                .rfind(|e| e.text.as_deref() == Some(*name))
                .unwrap_or_else(|| panic!("{design} says no {name}"));
            let [x, y, w, h] = words.rect;
            let is_covered = x < left + wide && x + w > left && y < top + tall && y + h > top;
            assert!(!is_covered, "{design}: the card at {top} to {} covers {name} at {y}", top + tall);
        }
    }
}

#[test]
fn a_card_beside_the_hours_covers_no_time_no_temperature_and_no_name_of_a_column() {
    for design in ["ascii", "shadow-box", "ink"] {
        let mut rt = open_with_the_hours_at(design, 100.0);
        let is_a_time_or_a_temperature = |text: &str| {
            let is_a_number = |text: &str| text.parse::<u8>().is_ok();
            text.starts_with("Sun")
                || text.contains(['°', ':'])
                    && text.trim_end_matches('°').trim_start_matches('−').split(':').all(is_a_number)
        };
        let mut sides = Vec::new();
        for (time, y) in starts_and_middles_of_visible_hours(&rt) {
            tap(&mut rt, X_OF_THE_TIMES, y);
            wait(&mut rt, 60);
            sides.push(rt.state.bubble.side_of_the_row);
            let elements = rt.elements();
            let [left, top, _, tall] =
                elements.iter().find(|e| e.key.as_deref() == Some("bubble")).expect("a card").rect;
            let first_hour = tops(&rt, &format!("hour{}", rt.state.now / HOUR * HOUR))[0];
            assert!(top >= first_hour, "{design}: the card of {time} covers the names of the columns");
            let is_beside_the_card = |e: &&rune::ElementInfo| {
                !e.path.contains("/marks/")
                    && !e.path.contains("/bubble/")
                    && e.rect[1] < top + tall
                    && e.rect[1] + e.rect[3] > top
            };
            let temperatures =
                elements.iter().filter(is_beside_the_card).filter_map(|e| Some((e.text.as_ref()?, e.rect)));
            for (text, [x, _, wide, _]) in temperatures.filter(|(text, _)| is_a_time_or_a_temperature(text)) {
                assert!(x + wide <= left + 0.5, "{design}: the card of {time} covers {text}");
            }
            tap(&mut rt, X_OF_THE_TIMES, y);
            wait(&mut rt, 60);
        }
        assert!(sides.contains(&Side::Above) && sides.contains(&Side::Below), "{design}: {sides:?}");
    }
}

#[test]
fn a_card_of_shadow_box_and_ink_covers_whole_lines_in_large_letters() {
    for design in ["shadow-box", "ink"] {
        let mut rt = open_in(design, "rain");
        rt.poll = Some(State::before_every_frame);
        rt.set_system_text_scale(2.0);
        wait(&mut rt, 2);
        put_the_hours_at(&mut rt, 60.0);
        let mut sides = Vec::new();
        for (time, y) in starts_and_middles_of_visible_hours(&rt) {
            tap(&mut rt, X_OF_THE_TIMES, y);
            wait(&mut rt, 60);
            sides.push(rt.state.bubble.side_of_the_row);
            let elements = rt.elements();
            let is_the_card = |e: &&rune::ElementInfo| e.key.as_deref() == Some("bubble");
            let [left, top, wide, tall] = elements.iter().find(is_the_card).expect("a card").rect;
            let in_the_hours = elements.iter().filter(|e| e.path.contains("/strip/") && e.text.is_some());
            for line in in_the_hours {
                let [x, y, w, h] = line.rect;
                let is_beside_it = y + h <= top + 0.5 || y >= top + tall - 0.5;
                let is_under_it = y >= top - 0.5 && y + h <= top + tall + 0.5 && x >= left && x + w <= left + wide;
                assert!(is_beside_it || is_under_it, "{design}: the card of {time} cuts {:?}", line.text);
            }
            tap(&mut rt, X_OF_THE_TIMES, y);
            wait(&mut rt, 60);
        }
        assert!(sides.contains(&Side::Above) && sides.contains(&Side::Below), "{design}: {sides:?}");
    }
}

struct RowOfPixel {
    top: f32,
    opacity_of_its_wind: f32,
}

fn rows_of_pixel(rt: &Runtime<State>) -> Vec<(UnixSeconds, RowOfPixel)> {
    let elements = rt.elements();
    let hours = starts_and_middles_of_visible_hours(rt);
    let row = |(time, _)| {
        let key = format!("hour{time}");
        let top = tops(rt, &key)[0];
        let inside = elements.iter().filter(|e| e.path.contains(&format!("{key}/")) && e.text.is_some());
        let wind = inside.max_by(|a, b| a.rect[0].total_cmp(&b.rect[0])).expect("words");
        (time, RowOfPixel { top, opacity_of_its_wind: wind.opacity })
    };
    hours.into_iter().map(row).collect()
}

#[test]
fn the_card_of_pixel_covers_whole_numbers_and_never_the_names_of_the_columns() {
    const HEIGHT_OF_THE_NAMES: f32 = 34.0;
    const NUMBERS_IN_A_ROW: [f32; 2] = [10.0, 24.0];
    let mut rt = open_with_the_hours_at("pixel", 100.0);
    let mut sides = Vec::new();
    for (time, y) in starts_and_middles_of_visible_hours(&rt) {
        tap(&mut rt, X_OF_THE_TIMES, y);
        wait(&mut rt, 60);
        assert_eq!(rt.state.hour, Some(time));
        sides.push(rt.state.bubble.side_of_the_row);
        let is_bubble = |e: &rune::ElementInfo| e.key.as_deref() == Some("bubble");
        let [_, top, _, tall] = rt.elements().into_iter().find(is_bubble).expect("a card").rect;
        assert!(top >= tops(&rt, "strip")[0] + HEIGHT_OF_THE_NAMES, "covers the names of the columns");
        for (other, row) in rows_of_pixel(&rt).into_iter().filter(|(other, _)| *other != time) {
            let [from, to] = NUMBERS_IN_A_ROW.map(|below| row.top + below);
            let is_whole = to <= top || from >= top + tall;
            let is_covered = from >= top && to <= top + tall;
            assert!(is_whole || is_covered, "the card of {time} cuts through the numbers of {other}");
            assert_eq!(row.opacity_of_its_wind, if is_covered { 0.0 } else { 1.0 }, "{other} beside {time}");
        }
        tap(&mut rt, X_OF_THE_TIMES, y);
        wait(&mut rt, 60);
        assert!(rows_of_pixel(&rt).iter().all(|(_, row)| row.opacity_of_its_wind == 1.0), "stays hidden");
    }
    assert!(sides.contains(&Side::Above) && sides.contains(&Side::Below));
}

#[test]
fn the_card_of_pixel_hides_only_the_numbers_it_reaches_in_a_wide_window() {
    let mut rt = open_in_a_window("pixel", "rain", (900.0, 800.0));
    rt.poll = Some(State::before_every_frame);
    put_the_hours_at(&mut rt, 100.0);
    let (_, y) = starts_and_middles_of_visible_hours(&rt)[8];
    tap(&mut rt, X_OF_THE_TIMES, y);
    wait(&mut rt, 60);
    let is_bubble = |e: &rune::ElementInfo| e.key.as_deref() == Some("bubble");
    let [left, top, wide, tall] = rt.elements().into_iter().find(is_bubble).expect("a card").rect;
    let rows = rows_of_pixel(&rt);
    let beside: Vec<_> = rows.iter().filter(|(_, row)| row.top >= top && row.top + 34.0 <= top + tall).collect();
    assert!(!beside.is_empty() && left + wide < 900.0 - 116.0, "the card reaches the rain and the wind");
    assert!(beside.iter().all(|(_, row)| row.opacity_of_its_wind == 1.0), "hides a wind it does not reach");
}

#[test]
fn a_tap_on_the_card_closes_it_in_pixel() {
    let mut rt = open_with_the_hours_at("pixel", 100.0);
    let (_, y) = starts_and_middles_of_visible_hours(&rt)[8];
    tap(&mut rt, X_OF_THE_TIMES, y);
    wait(&mut rt, 60);
    let middle_of_the_card = tops(&rt, "bubble")[0] + 50.0;
    tap(&mut rt, 230.0, middle_of_the_card);
    assert_eq!(rt.state.hour, None);
}
