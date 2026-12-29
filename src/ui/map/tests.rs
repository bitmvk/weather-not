use super::board::{Detail, Spot, nearest_zoom_that_is_drawn};
use super::*;
use crate::appearance::{Appearance, LightOrDark};
use crate::map::world::Canvas;
use crate::map::{
    Finish, Ground, STREETS_BY_DAY, STREETS_BY_NIGHT, Site, Source, TileId, Tiles,
    ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR,
};
use crate::map_choice::{DrawnLike, Surface};
use crate::store::Settings;
use crate::ui::design::DESIGNS;
use crate::ui::tests::{
    FRAME, for_each_at_the_same_time, open, open_in_a_window, swipe, tap, tap_the_one_called, tops, wait,
    what_a_stray_press_on_the_forecast_changes,
};
use crate::units::{Clock, SetOfUnits, UnitOfWind, Units, UnitsChosenOneByOne};
use crate::weather::{DAY, HOUR};
use rune::{ElementInfo, Haptic, Runtime, TouchPhase};
use std::time::{Duration, Instant};

const WIDTH: f32 = 360.0;
const HEIGHT: f32 = 800.0;

fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    let found = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key));
    found.unwrap_or_else(|| panic!("no {key}")).rect
}

fn middle_of(rt: &Runtime<State>, mark: &str) -> [f32; 2] {
    let [x, y, ..] = rect(rt, mark);
    [x, y]
}

fn city(rt: &Runtime<State>) -> [f32; 2] {
    middle_of(rt, "city")
}

fn press(rt: &mut Runtime<State>, key: &str) {
    let [x, y, width, height] = rect(rt, key);
    tap(rt, x + width / 2.0, y + height / 2.0);
    wait(rt, 30);
}

fn blow(rt: &mut Runtime<State>, frames: usize) {
    for _ in 0..frames {
        rt.update(|s, tx| {
            if s.move_map(tx.clock(), tx) {
                tx.retained_only(s.map.region.token());
            }
        });
        rt.frame(FRAME);
    }
}

fn settle(rt: &mut Runtime<State>) {
    const LONGEST_COAST_IN_FRAMES: usize = 200;
    let is_at_rest = |s: &State| !s.map.camera.is_moving() && !s.map.tape.is_moving_by_itself();
    let frames = (0..LONGEST_COAST_IN_FRAMES).take_while(|_| {
        blow(rt, 1);
        !is_at_rest(&rt.state)
    });
    assert!(frames.count() < LONGEST_COAST_IN_FRAMES, "it never comes to rest");
}

#[test]
fn the_map_follows_a_finger_and_then_coasts() {
    let mut rt = open("map");
    let before = what_a_stray_press_on_the_forecast_changes(&rt);
    let start = city(&rt);
    assert!((start[0] - WIDTH / 2.0).abs() < 1.0 && (start[1] - HEIGHT / 2.0).abs() < 1.0, "{start:?}");
    rt.touch(1, TouchPhase::Started, 100.0, 500.0, 0.0);
    for k in 1..=10 {
        rt.touch(1, TouchPhase::Moved, 100.0 + 6.0 * k as f32, 500.0 - 4.0 * k as f32, k as f64 * FRAME);
        rt.frame(FRAME);
    }
    let held = city(&rt);
    assert!((held[0] - start[0] - 60.0).abs() < 1.0 && (held[1] - start[1] + 40.0).abs() < 1.0, "{held:?}");
    rt.touch(1, TouchPhase::Ended, 160.0, 460.0, 10.5 * FRAME);
    settle(&mut rt);
    let end = city(&rt);
    assert!(end[0] > held[0] + 30.0 && end[1] < held[1] - 20.0, "did not coast: {held:?} to {end:?}");
    assert_eq!(what_a_stray_press_on_the_forecast_changes(&rt), before);
}

#[test]
fn two_fingers_zoom_the_map_around_themselves() {
    let mut rt = open("map");
    let ([x, y], zoom) = (city(&rt), rt.state.map.camera.view.zoom);
    rt.touch(1, TouchPhase::Started, x - 40.0, y, 0.0);
    rt.frame(FRAME);
    rt.touch(2, TouchPhase::Started, x + 40.0, y, FRAME);
    for k in 1..=30 {
        let apart = 40.0 + 2.0 * k as f32;
        rt.touch(1, TouchPhase::Moved, x - apart, y, (1 + k) as f64 * FRAME);
        rt.touch(2, TouchPhase::Moved, x + apart, y, (1 + k) as f64 * FRAME);
        rt.frame(FRAME);
    }
    rt.touch(2, TouchPhase::Ended, x + 100.0, y, 32.0 * FRAME);
    rt.touch(1, TouchPhase::Ended, x - 100.0, y, 33.0 * FRAME);
    wait(&mut rt, 60);
    let now = city(&rt);
    let grown = rt.state.map.camera.view.zoom / zoom;
    assert!((2.0..2.6).contains(&grown), "grew {grown}");
    assert!((now[0] - x).abs() < 6.0 && (now[1] - y).abs() < 6.0, "from {x}, {y} to {now:?}");
    assert_eq!(rt.state.map.camera.scale.get(), 1.0, "it is painted for this very zoom");
}

fn growth_by_an_unsteady_double_tap(rt: &mut Runtime<State>, start: f64, drag_down_before_lifting: f32) -> f64 {
    let drag = drag_down_before_lifting;
    let zoom = rt.state.map.camera.view.zoom;
    rt.touch(1, TouchPhase::Started, 120.0, 500.0, start);
    rt.touch(1, TouchPhase::Moved, 122.0, 503.0, start + 0.03);
    rt.touch(1, TouchPhase::Ended, 122.0, 503.0, start + 0.05);
    wait(rt, 9);
    let mut time = start + 0.15;
    rt.touch(1, TouchPhase::Started, 131.0, 492.0, time);
    wait(rt, 3);
    for k in 1..=20 {
        time += FRAME;
        rt.touch(1, TouchPhase::Moved, 131.0, 492.0 + drag * k as f32 / 20.0, time);
        rt.frame(FRAME);
    }
    rt.touch(1, TouchPhase::Ended, 131.0, 492.0 + drag, time + 0.01);
    settle(rt);
    rt.state.map.camera.view.zoom / zoom
}

#[test]
fn a_double_tap_goes_closer_and_the_next_one_back() {
    let mut rt = open("map");
    assert!((growth_by_an_unsteady_double_tap(&mut rt, 0.0, 0.0) - 3.0).abs() < 0.01);
    assert!((growth_by_an_unsteady_double_tap(&mut rt, 3.0, 0.0) * 3.0 - 1.0).abs() < 0.01);
    assert!((growth_by_an_unsteady_double_tap(&mut rt, 6.0, 0.0) - 3.0).abs() < 0.01);
}

#[test]
fn a_double_tap_that_stays_down_zooms() {
    let mut rt = open("map");
    let mark = city(&rt);
    let grown = growth_by_an_unsteady_double_tap(&mut rt, 0.0, 100.0);
    assert!((1.9..2.2).contains(&grown), "grew {grown}");
    let now = city(&rt);
    assert!((now[0] - 131.0 - (mark[0] - 131.0) * grown as f32).abs() < 2.0, "{mark:?} {now:?}");
    assert!((now[1] - 492.0 - (mark[1] - 492.0) * grown as f32).abs() < 2.0, "{mark:?} {now:?}");
    assert_eq!(rt.state.map.camera.scale.get(), 1.0);
    let shrunk = growth_by_an_unsteady_double_tap(&mut rt, 3.0, -100.0);
    assert!((shrunk * grown - 1.0).abs() < 0.02, "{shrunk}");
}

#[test]
fn moving_the_map_builds_nothing() {
    let mut rt = open("map");
    rt.check_live_only(false);
    rt.touch(1, TouchPhase::Started, 100.0, 500.0, 0.0);
    rt.frame(FRAME);
    let commits = rt.stats.commits;
    for k in 1..=12 {
        rt.touch(1, TouchPhase::Moved, 100.0 + 3.0 * k as f32, 500.0, k as f64 * FRAME);
        rt.frame(FRAME);
    }
    assert_eq!(rt.stats.commits, commits);
}

fn details_on_screen(rt: &Runtime<State>) -> Vec<Option<Detail>> {
    let Map { camera, picture, .. } = &rt.state.map;
    let detail = |spot: Spot| {
        let square = picture.board.newest(spot.view())?;
        let is_drawn_in = |detail: &Detail| square.site.canvas.scale == detail.pixels_to_a_point();
        [Detail::Sketch, Detail::Full].into_iter().find(is_drawn_in)
    };
    Spot::covering(camera.view, camera.size).into_iter().map(detail).collect()
}

#[test]
fn a_map_at_rest_is_drawn_in_full_wherever_it_goes() {
    let mut rt = open("map");
    let is_drawn_in_full = |rt: &Runtime<State>| details_on_screen(rt).iter().all(|it| *it == Some(Detail::Full));
    assert!(is_drawn_in_full(&rt));
    for (right, down, zoom) in [(300.0, 0.0, 1.0), (-900.0, 500.0, 1.0), (0.0, 0.0, 1.9), (40.0, 9.0, 0.02)] {
        rt.update(|s, _| {
            let map = &mut s.map;
            map.camera.pan([right, down]);
            map.camera.zoom(zoom, [WIDTH / 2.0, HEIGHT / 2.0]);
            s.tend_map();
        });
        wait(&mut rt, 2);
        assert!(is_drawn_in_full(&rt), "after {right}, {down} and {zoom}: {:?}", details_on_screen(&rt));
    }
}

#[test]
fn no_part_of_the_screen_waits_for_detail_while_the_map_flies() {
    let mut rt = open("map");
    rt.update(|s, tx| s.map.camera.coast([-2400.0, 1500.0], tx.clock()));
    let mut has_sketches = false;
    while rt.state.map.camera.is_moving() {
        blow(&mut rt, 1);
        let details = details_on_screen(&rt);
        assert!(details.iter().all(Option::is_some), "{details:?}");
        has_sketches |= details.contains(&Some(Detail::Sketch));
    }
    assert!(has_sketches);
    settle(&mut rt);
    assert!(details_on_screen(&rt).iter().all(|detail| *detail == Some(Detail::Full)));
}

#[test]
fn new_squares_fade_in_over_what_was_there() {
    let mut rt = open("map");
    let least_there = |rt: &Runtime<State>| {
        let Map { camera, picture, .. } = &rt.state.map;
        let opacity = |spot: Spot| picture.board.newest(spot.view()).expect("a square").opacity;
        Spot::covering(camera.view, camera.size).into_iter().map(opacity).fold(1.0, f32::min)
    };
    blow(&mut rt, 2);
    assert_eq!(least_there(&rt), 1.0);
    rt.update(|s, tx| {
        s.map.camera.zoom(1.6, [WIDTH / 2.0, HEIGHT / 2.0]);
        s.tend_map();
        tx.wake_at(tx.clock());
    });
    blow(&mut rt, 3);
    let soon = least_there(&rt);
    assert!(soon > 0.0 && soon < 0.5, "{soon}");
    blow(&mut rt, 20);
    assert_eq!(least_there(&rt), 1.0);
    assert!(!rt.state.map.has_new_squares());
}

#[test]
fn numbers_beside_the_cities_leave_the_squares_as_they_are() {
    let mut rt = open("map");
    let has_temps = |s: &State| s.map.has_room_for_city_temps();
    rt.update(|s, _| {
        s.map.camera.zoom(0.5, [WIDTH / 2.0, HEIGHT / 2.0]);
        s.tend_map();
    });
    wait(&mut rt, 2);
    assert!(!has_temps(&rt.state));
    rt.update(|s, _| {
        let without_numbers = Spot::covering(s.map.camera.view, s.map.camera.size);
        s.map.camera.zoom(2.0, [WIDTH / 2.0, HEIGHT / 2.0]);
        s.tend_map();
        assert!(has_temps(s));
        let is_there = |spot: &Spot| s.map.picture.board.newest(spot.view()).is_some();
        assert!(without_numbers.iter().all(is_there), "squares of the same weather are hidden");
    });
}

#[test]
fn a_map_is_never_stretched_by_much_at_rest() {
    for zoom in (0..400).map(|i| 360.0 * 1.02_f64.powi(i)) {
        let stretched = zoom / nearest_zoom_that_is_drawn(zoom);
        assert!((0.91..1.1).contains(&stretched), "{zoom}: {stretched}");
    }
    assert_eq!(nearest_zoom_that_is_drawn(Camera::HOME_ZOOM), Camera::HOME_ZOOM);
}

#[test]
fn the_tape_runs_under_its_head() {
    let mut rt = open("map");
    rt.take_haptics();
    let scale = rect(&rt, "times");
    let (x, middle) = (scale[0] + 30.0, scale[1] + scale[3] / 2.0);
    let (tape, head) = (|rt: &Runtime<State>| tops(rt, "tape")[0], |rt: &Runtime<State>| tops(rt, "time")[0]);
    let (from, still, latest) = (tape(&rt), head(&rt), rt.state.map.time_shown(rt.state.now));
    assert!(rt.state.map.time_unless_latest.is_none());
    rt.touch(1, TouchPhase::Started, x, middle, 0.0);
    for k in 1..=30 {
        rt.touch(1, TouchPhase::Moved, x, middle + 4.0 * k as f32, k as f64 * FRAME);
        rt.frame(FRAME);
        assert!(k < 4 || (tape(&rt) - from - 4.0 * k as f32).abs() < 0.5, "{} at {k}", tape(&rt) - from);
        assert_eq!(head(&rt), still);
    }
    let rests_so_it_does_not_flick = 31..=45;
    for k in rests_so_it_does_not_flick {
        rt.touch(1, TouchPhase::Moved, x, middle + 120.0, k as f64 * FRAME);
        rt.frame(FRAME);
    }
    rt.touch(1, TouchPhase::Ended, x, middle + 120.0, 46.0 * FRAME);
    settle(&mut rt);
    let steps = rt.take_haptics();
    assert!((8..=12).contains(&steps.len()), "{steps:?}");
    assert!(steps.iter().all(|haptic| *haptic == Haptic::Selection));
    let time = rt.state.map.time_unless_latest.expect("an earlier time");
    assert!((time - latest + 10 * HOUR).abs() <= HOUR / 2 && time % HOUR == 0, "{}", time - latest);

    let four_hours_down = middle + 48.0;
    tap(&mut rt, x, four_hours_down);
    settle(&mut rt);
    assert_eq!(rt.state.map.time_unless_latest, Some(time + 4 * HOUR));

    rt.update(|s, tx| s.pick_topic(Topic::Temperature, tx));
    settle(&mut rt);
    assert_eq!((rt.state.map.kind, rt.state.map.time_unless_latest), (Kind::Temperature, Some(time + 4 * HOUR)));
    assert!((city(&rt)[0] - WIDTH / 2.0).abs() < 1.0, "another map moves the ground");
    press(&mut rt, "Now");
    settle(&mut rt);
    wait(&mut rt, 30);
    assert!(rt.state.map.time_unless_latest.is_none() && tops(&rt, "Now").is_empty());
    assert!(rt.state.back() && rt.state.pages.is_empty());
}

#[test]
fn a_flick_takes_the_tape_to_the_end() {
    let mut rt = open("map-wind");
    let scale = rect(&rt, "times");
    for _ in 0..12 {
        swipe(&mut rt, scale[0] + 30.0, scale[1] + 40.0, scale[1] + scale[3] - 20.0);
        settle(&mut rt);
    }
    let now = rt.state.now;
    let [first, _] = rt.state.map.times().first_and_last(now);
    assert_eq!(rt.state.map.time_unless_latest, Some(first));
    assert!(now - first >= 7 * DAY);
}

#[test]
fn the_wind_blows() {
    let mut rt = open("map-wind");
    let drops = |rt: &Runtime<State>| rt.state.map.breeze.places().collect::<Vec<_>>();
    blow(&mut rt, 1);
    rt.update(|s, tx| assert!(!s.move_map(tx.clock(), tx), "it builds the page again"));
    rt.frame(FRAME);
    let before = drops(&rt);
    rt.update(|s, tx| assert!(!s.move_map(tx.clock(), tx)));
    assert!(!before.is_empty() && drops(&rt) != before);

    rt.update(|s, _| (0..2).for_each(|_| s.switch_layer(Layer::Wind)));
    assert_eq!(rt.state.settings.map_layers.over_wind.lines, Lines::Still);
    blow(&mut rt, 30);
    let still = drops(&rt);
    blow(&mut rt, 30);
    assert!(!still.is_empty() && drops(&rt) == still);
    rt.update(|s, tx| s.pick_topic(Topic::Temperature, tx));
    blow(&mut rt, 30);
    assert!(drops(&rt).is_empty());

    rt.update(|s, tx| s.pick_topic(Topic::Wind, tx));
    for lines in [Lines::Moving, Lines::Off, Lines::Still] {
        rt.update(|s, _| s.switch_layer(Layer::Wind));
        blow(&mut rt, 30);
        assert_eq!(rt.state.settings.map_layers.over_wind.lines, lines);
        assert_eq!(drops(&rt).is_empty(), lines == Lines::Off, "{lines:?}");
    }
}

#[test]
fn wind_lines_that_stand_stand_again_after_a_new_scene() {
    let mut rt = open("map-wind");
    rt.update(|s, _| (0..2).for_each(|_| s.switch_layer(Layer::Wind)));
    assert_eq!(rt.state.settings.map_layers.over_wind.lines, Lines::Still);
    blow(&mut rt, 30);
    let scene = |rt: &Runtime<State>| rt.state.map.picture.shown.as_ref().expect("a map").scene.clone();
    let drops = |rt: &Runtime<State>| rt.state.map.breeze.places().collect::<Vec<_>>();
    let (scene_before, before) = (scene(&rt), drops(&rt));
    rt.update(|s, _| {
        s.map.camera.jump(View { center: [0.2, 0.4], ..s.map.camera.view });
        s.tend_map();
    });
    blow(&mut rt, 30);
    let after = drops(&rt);
    assert!(scene(&rt) != scene_before && !after.is_empty() && after != before);
    rt.update(|s, _| s.map.breeze.clear());
    blow(&mut rt, 1);
    assert_eq!(after, drops(&rt), "they stand as if they stood for the first time");
}

#[test]
fn night_moves_with_every_frame() {
    let mut rt = open("map");
    rt.update(|s, tx| {
        s.switch_layer(Layer::Night);
        s.toggle_play(tx);
    });
    let mut heads = Vec::new();
    let mut shapes = Vec::new();
    for _ in 0..40 {
        rt.update(|s, tx| {
            s.move_map(tx.clock(), tx);
        });
        rt.frame(FRAME);
        heads.push(rt.state.map.head(rt.state.now));
        shapes.push(rt.state.map.night.shape.get());
    }
    let steps: Vec<i64> = heads.windows(2).skip(2).map(|pair| pair[1] - pair[0]).collect();
    let (least, most) = (steps.iter().min().unwrap(), steps.iter().max().unwrap());
    assert!(*least > 0 && most - least < most / 3, "it waits for a picture or holds at it: {steps:?}");
    assert!(shapes.windows(2).skip(2).all(|pair| pair[0] != pair[1]));
    rt.update(|s, _| s.switch_layer(Layer::Night));
    assert!(rt.state.map.night.shape.get().is_empty());
}

#[test]
fn a_map_that_plays_moves_its_weather_and_its_tape_with_every_frame() {
    const TWO_DAYS_OF_FORECAST_IN_FRAMES: usize = 400;
    let mut rt = open("map");
    rt.update(|s, tx| {
        s.map.time_unless_latest = Some(s.now + 6 * HOUR);
        s.toggle_play(tx);
    });
    blow(&mut rt, 2);
    let look = |rt: &Runtime<State>| {
        let map = &rt.state.map;
        let weather = map.picture.shown.as_ref().and_then(|shown| shown.weather_at(map.head(rt.state.now)));
        let weather = weather.expect("weather");
        (weather.first.weather.time(), weather.part_of_the_next, tops(rt, "tape")[0])
    };
    let mut before = look(&rt);
    let mut pages = 0;
    for frame in 0..TWO_DAYS_OF_FORECAST_IN_FRAMES {
        rt.update(|s, tx| {
            if s.move_map(tx.clock(), tx) {
                pages += 1;
                tx.retained_only(s.map.region.token());
            }
        });
        rt.frame(FRAME);
        let now = look(&rt);
        assert!((now.0, now.1) > (before.0, before.1) && now.2 < before.2, "{frame}: {before:?} {now:?}");
        before = now;
    }
    assert!(pages < TWO_DAYS_OF_FORECAST_IN_FRAMES / 3, "{pages} pages");
}

#[test]
fn the_forecast_waits_under_the_map() {
    let mut rt = open("rain");
    swipe(&mut rt, 180.0, 700.0, 300.0);
    wait(&mut rt, 120);
    let before = tops(&rt, "strip");
    assert!(!before.is_empty());
    rt.update(|s, _| s.show_map(Kind::Wind));
    wait(&mut rt, 30);
    assert!(tops(&rt, "tape").len() == 1);
    rt.update(|s, _| assert!(s.back()));
    wait(&mut rt, 30);
    assert_eq!(tops(&rt, "strip"), before);
}

#[test]
fn the_way_back_to_the_city() {
    let mut rt = open("map-wind");
    let button = |rt: &Runtime<State>| tops(rt, "Back to your city").first().copied();
    assert_eq!(button(&rt), None);
    for _ in 0..3 {
        swipe(&mut rt, 120.0, 620.0, 320.0);
        settle(&mut rt);
    }
    assert!(city(&rt)[1] < 100.0);
    let y = button(&rt).expect("a way back");
    tap(&mut rt, 325.0, y + 19.0);
    settle(&mut rt);
    assert!((city(&rt)[1] - HEIGHT / 2.0).abs() < 1.0);
    assert_eq!(button(&rt), None);
}

#[test]
fn the_map_plays_through_its_times() {
    let mut rt = open("map");
    let play = tops(&rt, "play")[0];
    let is_playing = |rt: &Runtime<State>| rt.state.map.tape.is_playing();
    tap(&mut rt, 330.0, play + 19.0);
    assert!(is_playing(&rt));
    let time_after = |rt: &mut Runtime<State>, frames: usize| {
        blow(rt, frames);
        rt.state.map.time_unless_latest.expect("a time")
    };
    let first = time_after(&mut rt, 30);
    let second = time_after(&mut rt, 60);
    assert!(second > first && first > rt.state.now - HOUR, "{first} {second}");
    tap(&mut rt, 330.0, play + 19.0);
    assert!(!is_playing(&rt));

    let close_to_the_end = rt.state.now + 117 * HOUR;
    rt.update(|s, _| s.map.time_unless_latest = Some(close_to_the_end));
    tap(&mut rt, 330.0, play + 19.0);
    let times: Vec<i64> = (0..12).map(|_| time_after(&mut rt, 20)).collect();
    let starts_over = times.windows(2).any(|pair| pair[1] < pair[0]);
    assert!(starts_over && times.iter().all(|&time| time >= close_to_the_end - 3 * HOUR / 2), "{times:?}");
    tap(&mut rt, 330.0, play + 19.0);
    settle(&mut rt);
    assert!(!is_playing(&rt));
    let is_a_time_of_the_tape = rt.state.map.time_unless_latest.unwrap_or(0) % 600 == 0;
    assert!(is_a_time_of_the_tape);
}

fn words_of_the_scale(rt: &Runtime<State>) -> Vec<(String, [f32; 4])> {
    let elements = rt.elements();
    let row = elements.iter().find(|e| e.key.as_deref() == Some("words of the scale")).expect("the words of the scale");
    let is_in_it = |e: &&ElementInfo| e.path.strip_prefix(&row.path).is_some_and(|rest| rest.starts_with('/'));
    elements.iter().filter(is_in_it).filter_map(|e| Some((e.text.clone()?, e.rect))).collect()
}

#[test]
fn no_two_words_of_the_key_touch_in_any_design() {
    const LEAST_GAP: f32 = 8.0;
    const KINDS: [Kind; 7] =
        [Kind::Rain, Kind::Temperature, Kind::FeelsLike, Kind::Wind, Kind::Gusts, Kind::Humidity, Kind::DewPoint];
    let of_a_sailor = Units { wind: UnitOfWind::Knots, clock: Clock::OfTwelveHours, ..SetOfUnits::Metric.units() };
    let units = SetOfUnits::ALL.map(SetOfUnits::units).into_iter().chain([of_a_sailor]).collect::<Vec<_>>();
    for_each_at_the_same_time(DESIGNS, |design| {
        for (width, shows_every_word) in [(200.0, false), (320.0, true), (360.0, true)] {
            for times_the_letters in [1.0, 2.0] {
                let mut rt = open_in_a_window(design.id, "map", (width, HEIGHT));
                rt.set_system_text_scale(times_the_letters);
                for (kind, units) in KINDS.iter().flat_map(|kind| units.iter().map(move |units| (*kind, units))) {
                    for hours_from_now in [-30, 30] {
                        rt.update(|s, tx| {
                            s.settings.units_chosen_one_by_one =
                                UnitsChosenOneByOne::that_turn(s.settings.set_of_units, *units);
                            s.pick_kind(kind, tx);
                            s.map.time_unless_latest = Some(s.now + hours_from_now * HOUR);
                        });
                        wait(&mut rt, 2);
                        let words = words_of_the_scale(&rt);
                        let what = format!("{} {kind:?} at {width}, letters times {times_the_letters}", design.id);
                        assert!(words.len() == 3 || !shows_every_word, "{what}: {words:?}");
                        for pair in words.windows(2) {
                            let [(_, [left, _, wide, _]), (_, [next, ..])] = pair else { unreachable!("a pair") };
                            assert!(next - (left + wide) >= LEAST_GAP, "{what}: {pair:?}");
                        }
                    }
                }
            }
        }
    });
}

#[test]
fn every_map_has_its_own_choices() {
    let mut rt = open("map");
    assert!(tops(&rt, "sheet").is_empty());
    press(&mut rt, "Maps and layers");
    assert_eq!(rt.state.map.open, Some(Panel::Sheet));
    assert!(tops(&rt, "clock").is_empty(), "the tape makes room for it");
    press(&mut rt, "Maps and layers");
    assert_eq!((tops(&rt, "sheet").len(), tops(&rt, "clock").len()), (0, 1));
    press(&mut rt, "Maps and layers");
    press(&mut rt, "switch Grid");
    press(&mut rt, "switch Labels");
    press(&mut rt, "switch Clouds");
    assert_eq!((tops(&rt, "grid").len(), tops(&rt, "Type").len()), (1, 0));

    rt.update(|s, tx| s.pick_topic(Topic::Temperature, tx));
    rt.update(|s, tx| s.pick_kind(Kind::FeelsLike, tx));
    wait(&mut rt, 30);
    assert_eq!((tops(&rt, "grid").len(), tops(&rt, "Type").len()), (1, 1));
    let extras = |rt: &Runtime<State>| {
        let (map, layers) = (&rt.state.map, rt.state.settings.map_layers);
        map.extras(painter::On::Picture, map.kind, layers, rt.state.now).count()
    };
    assert_eq!(extras(&rt), 0, "clouds of the rain map");
    press(&mut rt, "switch Clouds");
    press(&mut rt, "switch Wind");
    assert_eq!(extras(&rt), 2);

    for topic in [Topic::Rain, Topic::Temperature] {
        rt.update(|s, tx| s.pick_topic(topic, tx));
        wait(&mut rt, 30);
    }
    assert_eq!(rt.state.map.kind, Kind::FeelsLike);
    let kept = rt.state.settings.map_layers;
    assert!(kept.grid && !kept.labels && kept.temp == Kind::FeelsLike);
    assert!(kept.over_rain.clouds && kept.over_rain.lines == Lines::Off && kept.over_temp.lines == Lines::Still);

    press(&mut rt, "Back");
    assert!(rt.state.map.open.is_none() && rt.state.pages.len() == 1);
    press(&mut rt, "Maps and layers");
    tap(&mut rt, 180.0, 200.0);
    assert!(rt.state.map.open.is_none() && tops(&rt, "sheet").len() == 1);
    wait(&mut rt, 30);
    assert!(tops(&rt, "sheet").is_empty());
    press(&mut rt, "Back");
    assert!(rt.state.pages.is_empty());
}

#[test]
fn old_settings_still_open() {
    let old = r#"{"map_layers": {"clouds": true, "labels": false, "flow": true, "flow_style": "Arrows"}}"#;
    let kept = serde_json::from_str::<Settings>(old).unwrap().map_layers;
    assert!(!kept.labels && kept.temps && kept.over_wind.lines == Lines::Moving);
}

#[test]
fn a_storm_shows_its_card() {
    let mut rt = open("map-storms");
    let id = rt.state.map.stock.index.storms[0].id.clone();
    press(&mut rt, &format!("row {id}"));
    settle(&mut rt);
    wait(&mut rt, 30);
    assert_eq!(rt.state.map.storm_on_card().map(|storm| &storm.id), Some(&id));
    assert_eq!((tops(&rt, "storm card").len(), tops(&rt, "track").len()), (1, 1));

    press(&mut rt, "Close");
    assert!(rt.state.map.open.is_none());
    press(&mut rt, "Tropical systems");
    assert_eq!((&rt.state.map.open, tops(&rt, "storm list").len()), (&Some(Panel::AllStorms), 1));
    press(&mut rt, "Close");
    rt.update(|s, _| s.switch_layer(Layer::Tropical));
    wait(&mut rt, 30);
    assert!(tops(&rt, "Tropical systems").is_empty());
    rt.update(|s, _| s.switch_layer(Layer::Tropical));
    wait(&mut rt, 30);

    let [x, y] = middle_of(&rt, &format!("storm {id}"));
    tap(&mut rt, x, y);
    wait(&mut rt, 30);
    assert_eq!(rt.state.map.storm_on_card().map(|storm| &storm.id), Some(&id));

    let [nothing_x, nothing_y] = [x - 110.0, y - 150.0];
    tap(&mut rt, nothing_x, nothing_y);
    wait(&mut rt, 30);
    assert!(rt.state.map.open.is_none() && tops(&rt, "track").is_empty());
}

#[test]
fn the_map_changes_its_style() {
    let mut rt = open("map");
    let deepest = |style: Style| style.deepest_zoom();
    rt.update(|s, _| s.draw_the_map_like(DrawnLike::Dark));
    rt.state.map.camera.zoom(1e6, [180.0, 400.0]);
    assert_eq!(rt.state.map.camera.view.zoom, deepest(Style::Night));
    for (surface, style, zoom) in
        [(Surface::Street, Style::Street(&STREETS_BY_DAY), 1.5e6), (Surface::Drawing, Style::Night, 1e5)]
    {
        rt.update(|s, _| s.show_the_map_on(surface));
        assert_eq!(rt.state.map_style(), style);
        rt.state.map.camera.zoom(15.0, [180.0, 400.0]);
        wait(&mut rt, 5);
        assert!((rt.state.map.camera.view.zoom / zoom - 1.0).abs() < 0.01, "{style:?}");
    }
}

#[test]
fn photos_and_back_again_keep_the_theme() {
    let mut rt = open("map");
    for theme in [DrawnLike::TheDesign, DrawnLike::Dark, DrawnLike::Always("ink".into())] {
        rt.update(|s, _| s.draw_the_map_like(theme.clone()));
        let before = rt.state.map_style();
        rt.update(|s, _| s.show_the_map_on(Surface::Satellite));
        assert_eq!(rt.state.map_style(), Style::Satellite);
        rt.update(|s, _| s.show_the_map_on(Surface::Drawing));
        assert_eq!((rt.state.map_style(), &rt.state.settings.map_drawn_like), (before, &theme));
    }
}

#[test]
fn the_makers_of_the_streets_are_named_while_their_streets_are_asked_for() {
    let mut rt = open("map");
    let credit = Some(Source::Streets.credit_owed_on_the_map());
    let is_named = |rt: &Runtime<State>| rt.elements().iter().any(|e| e.text.as_deref() == credit);
    for (theme, zoom, expected) in [
        (DrawnLike::TheDesign, Camera::HOME_ZOOM, false),
        (DrawnLike::TheDesign, 900_000.0, true),
        (DrawnLike::Dark, 900_000.0, false),
    ] {
        rt.update(|s, _| {
            s.draw_the_map_like(theme.clone());
            s.look_at_the_map_from(zoom);
        });
        wait(&mut rt, 5);
        assert_eq!(is_named(&rt), expected, "{theme:?} from {zoom}");
    }
}

#[test]
fn a_street_that_fails_to_come_matters_only_where_it_is_wanted() {
    let mut rt = open("map");
    rt.update(|s, _| s.look_at_the_map_from(900_000.0));
    let streets_of_the_city = rt.state.map.tiles_wanted(Style::Street(&STREETS_BY_DAY));
    let map = &mut rt.state.map;
    let offline = || Err(Error::Offline("no network".into()));
    map.take_in(streets_of_the_city[0], offline(), Style::Night);
    assert!(map.failed.is_none(), "the dark map wants no streets");
    map.take_in(streets_of_the_city[0], offline(), Style::Street(&STREETS_BY_DAY));
    assert!(map.failed.is_some());
}

#[test]
fn a_map_that_follows_the_design_changes_with_it_and_with_the_light() {
    let mut rt = open("map");
    for design in DESIGNS {
        for is_dark in [false, true] {
            rt.update(|s, _| {
                s.the_phone_changes_to(Appearance { is_dark, ..s.appearance_of_the_phone });
                s.set_design(design.id);
            });
            assert_eq!(rt.state.map.picture.shown.as_ref().unwrap().scene.style, Style::Designed(design.map(is_dark)));
        }
    }
    rt.update(|s, _| s.draw_the_map_like(DrawnLike::Always("material".into())));
    let kept = rt.state.map_style();
    rt.update(|s, _| s.set_design("teletext"));
    assert_eq!(rt.state.map_style(), kept);
}

#[test]
fn light_or_dark_chosen_in_the_app_goes_before_the_phone_in_the_app_and_on_the_map() {
    let mut rt = open("map-street");
    for (chosen, is_dark_on_a_phone_that_is) in [
        (LightOrDark::LikeThePhone, [false, true]),
        (LightOrDark::Light, [false, false]),
        (LightOrDark::Dark, [true, true]),
    ] {
        for (phone_is_dark, is_dark) in [false, true].into_iter().zip(is_dark_on_a_phone_that_is) {
            rt.update(|s, _| {
                s.the_phone_changes_to(Appearance { is_dark: phone_is_dark, ..s.appearance_of_the_phone });
                s.set_light_or_dark(chosen);
            });
            let s = &rt.state;
            let streets = Style::Street(if is_dark { &STREETS_BY_NIGHT } else { &STREETS_BY_DAY });
            assert_eq!((s.appearance().is_dark, s.map_style()), (is_dark, streets), "{chosen:?}");
            assert_eq!(s.appearance_of_the_phone.is_dark, phone_is_dark, "widgets go with the phone");
        }
    }
}

fn check_each_way_of(rt: &mut Runtime<State>, choose: impl Fn(&mut Runtime<State>, &str)) {
    for chosen in [LightOrDark::Dark, LightOrDark::Light, LightOrDark::LikeThePhone] {
        choose(rt, chosen.name());
        assert_eq!(rt.state.settings.light_or_dark, chosen);
    }
}

#[test]
fn the_panel_of_the_map_switches_between_light_and_dark() {
    let mut rt = open("map-street");
    press(&mut rt, "Maps and layers");
    check_each_way_of(&mut rt, press);
}

#[test]
fn the_settings_switch_between_light_and_dark() {
    check_each_way_of(&mut open("settings"), tap_the_one_called);
}

#[test]
fn figures_of_the_grid_stay_on_screen_under_a_finger_and_build_nothing() {
    let mut rt = open("map-layers");
    rt.update(|s, _| s.map.open = None);
    wait(&mut rt, 30);
    rt.touch(1, TouchPhase::Started, 100.0, 500.0, 0.0);
    rt.frame(FRAME);
    let commits = rt.stats.commits;
    for k in 1..=12 {
        rt.touch(1, TouchPhase::Moved, 100.0 + 3.0 * k as f32, 500.0, k as f64 * FRAME);
        rt.frame(FRAME);
        assert!(rt.state.map.grid.has_figures_on_screen(), "{k}");
    }
    assert_eq!(rt.stats.commits, commits);
}

#[test]
fn a_theme_that_a_later_version_removed_becomes_the_one_of_the_design() {
    let mut rt = open("map");
    rt.update(|s, _| s.draw_the_map_like(DrawnLike::Always("a design that is gone".into())));
    let expected = rt.state.style_of_a_map_drawn_like(&DrawnLike::TheDesign);
    assert_eq!(rt.state.map_style(), expected);
    assert!(rt.state.is_map_drawn_like(&DrawnLike::TheDesign), "the page shows what is drawn");
}

#[test]
fn a_tag_leads_to_a_storm_that_is_off_the_screen() {
    let mut rt = open("map");
    press(&mut rt, "tag 09L");
    settle(&mut rt);
    let [x, y] = middle_of(&rt, "storm 09L");
    assert!((x - WIDTH / 2.0).abs() < 1.0 && (y - HEIGHT / 2.0).abs() < 1.0, "{x} {y}");
}

fn resize(rt: &mut Runtime<State>, width: f32, height: f32) {
    rt.core_mut().viewport = (width, height);
    rt.update(|_, tx| tx.instant());
    wait(rt, 30);
    assert_eq!(rt.state.map.camera.size, [width, height]);
}

#[test]
fn a_very_short_screen_still_shows_the_way_to_a_storm() {
    let mut rt = open("map");
    for height in [500.0, 240.0, 150.0] {
        resize(&mut rt, WIDTH, height);
        rt.update(|s, _| {
            let [x, y] = s.map.storms(s.now)[0].1.at();
            let zoom = Camera::HOME_ZOOM;
            let just_off_the_left_edge = f64::from(WIDTH / 2.0 + 100.0) / zoom;
            s.map.camera.jump(View { center: [x + just_off_the_left_edge, y], zoom });
            s.tend_map();
        });
        wait(&mut rt, 30);
        assert_eq!(tops(&rt, "tag 09L").len(), 1, "no way to a storm on a screen {height} tall");
    }
}

#[test]
fn turning_the_phone_keeps_the_place_and_the_zoom() {
    let mut rt = open("map");
    let place = [0.52, 0.33];
    rt.update(|s, _| s.map.camera.jump(View { center: place, zoom: 20_000.0 }));
    resize(&mut rt, HEIGHT, WIDTH);
    assert_eq!(rt.state.map.camera.view, View { center: place, zoom: 20_000.0 });
}

#[test]
fn a_map_that_opens_again_has_forgotten_the_double_tap() {
    let mut rt = open("map");
    growth_by_an_unsteady_double_tap(&mut rt, 0.0, 0.0);
    rt.update(|s, _| {
        s.back();
        s.open_map();
    });
    wait(&mut rt, 30);
    rt.update(|s, _| s.map.camera.zoom(1.5, [WIDTH / 2.0, HEIGHT / 2.0]));
    assert!((growth_by_an_unsteady_double_tap(&mut rt, 5.0, 0.0) - 3.0).abs() < 0.01);
}

#[test]
fn the_weather_of_the_whole_world_plays_along_while_the_map_moves() {
    for drawn_like in [DrawnLike::Always("pixel".into()), DrawnLike::Dark] {
        let mut rt = open("map");
        rt.update(|s, _| s.draw_the_map_like(drawn_like.clone()));
        rt.update(|s, tx| s.toggle_play(tx));
        let mut times = Vec::new();
        for _ in 0..40 {
            rt.update(|s, tx| {
                s.map.camera.coast([-3_000.0, 0.0], tx.clock());
                tx.wake_at(tx.clock());
            });
            blow(&mut rt, 1);
            let [of_the_picture, of_the_world] = rt.state.map.times_painted();
            assert!(
                !of_the_picture.is_empty() && of_the_picture == of_the_world,
                "{of_the_picture:?} {of_the_world:?}"
            );
            times.push(of_the_world);
        }
        assert!(times.first() != times.last(), "it plays on");
    }
}

#[test]
#[ignore = "prints how long things take: cargo test time_map -- --ignored --nocapture"]
fn time_map() {
    for scene in ["map", "map-wind", "rain"] {
        let mut rt = open(scene);
        let started = Instant::now();
        for _ in 0..50 {
            rt.update(|_, tx| tx.instant());
            rt.frame(FRAME);
        }
        println!("{scene}: {:?} to build", started.elapsed() / 50);
        if scene == "rain" {
            continue;
        }
        let started = Instant::now();
        for _ in 0..50 {
            rt.update(|s, tx| {
                tx.instant();
                tx.retained_only(s.map.region.token());
            });
            rt.frame(FRAME);
        }
        println!("{scene}: {:?} for the map alone, {:?}", started.elapsed() / 50, rt.retained_stats());
        let step = |rt: &mut Runtime<State>, pan: f32| {
            let mut taken = [Duration::ZERO; 2];
            for _ in 0..50 {
                let started = Instant::now();
                rt.frame(FRAME);
                taken[1] += started.elapsed();
                rt.update(|s, tx| {
                    let started = Instant::now();
                    if pan != 0.0 {
                        s.map.camera.pan([pan, 0.0]);
                        s.tend_map();
                    }
                    s.move_map(tx.clock(), tx);
                    taken[0] += started.elapsed();
                    tx.live_only();
                });
            }
            taken.map(|taken| taken / 50)
        };
        println!(
            "{scene}: a frame takes {:?} at rest, and {:?} under a finger",
            step(&mut rt, 0.0),
            step(&mut rt, 0.2)
        );
    }
}

fn median_of_the_time_it_takes(times: usize, mut work: impl FnMut()) -> Duration {
    let mut taken: Vec<Duration> = (0..times)
        .map(|_| {
            let started = Instant::now();
            work();
            started.elapsed()
        })
        .collect();
    taken.sort();
    taken[times / 2]
}

struct MapToTime {
    name: String,
    surface: Surface,
    drawn_like: DrawnLike,
    is_dark: bool,
}

impl MapToTime {
    fn put_up(&self, s: &mut State) {
        s.appearance_of_the_phone.is_dark = self.is_dark;
        s.settings.map_surface = self.surface;
        s.settings.map_drawn_like = self.drawn_like.clone();
    }
}

fn every_map() -> Vec<MapToTime> {
    let map = |name: &str, surface: Surface, drawn_like: DrawnLike, is_dark: bool| MapToTime {
        name: format!("{name}{}", if is_dark { " dark" } else { "" }),
        surface,
        drawn_like,
        is_dark,
    };
    let own = [
        map("the dark map", Surface::Drawing, DrawnLike::Dark, false),
        map("streets", Surface::Street, DrawnLike::Dark, false),
    ];
    let designed = DESIGNS.iter().flat_map(|design| {
        let in_light = |is_dark| map(design.id, Surface::Drawing, DrawnLike::Always(design.id.into()), is_dark);
        [false, true].map(in_light)
    });
    own.into_iter().chain(designed).collect()
}

#[test]
#[ignore = "downloads streets and prints how long a new area takes: cargo test --release time_every_ground -- --ignored --nocapture"]
fn time_every_ground() {
    let mut rt = open("map");
    for (place, zoom) in [("continent", 2_600.0), ("country", 9_000.0), ("city", 900_000.0)] {
        let view = View { center: world(-4.25, 55.86), zoom };
        let canvas = Canvas { view, size: [540.0, 1040.0], scale: 2.0 };
        for map in every_map() {
            rt.update(|s, _| map.put_up(s));
            let style = rt.state.map_style();
            let (tiles, failed) = Tiles::fetch_the_best(style, &canvas);
            assert!(failed.is_empty(), "a network: {failed:?}");
            let ids: Vec<TileId> = tiles.iter().map(|(id, _)| *id).collect();
            let draw = |size: [f32; 2], detail: Detail| {
                let spots = Spot::covering(view, size);
                let site = |spot: &Spot| Site {
                    canvas: spot.canvas(detail),
                    style,
                    tiles: ids.clone(),
                    finish: Finish::PictureWithOutlines,
                };
                let work = || drop(Ground::drawn_at_once(spots.iter().map(site).collect(), &tiles));
                median_of_the_time_it_takes(5, work).as_secs_f64() * 1e3
            };
            let [sketch, full, edge] =
                [([WIDTH, HEIGHT], Detail::Sketch), ([WIDTH, HEIGHT], Detail::Full), ([WIDTH, 1.0], Detail::Full)]
                    .map(|(size, detail)| draw(size, detail));
            println!("{place};{};{sketch:.1};{full:.1};{edge:.1}", map.name);
        }
    }
}

#[test]
#[ignore = "prints how long a frame takes under a finger: cargo test --release time_a_drag_on_every_map -- --ignored --nocapture"]
fn time_a_drag_on_every_map() {
    let mut rt = open("map-feels");
    let maps = every_map();
    for order in [maps.iter().collect::<Vec<_>>(), maps.iter().rev().collect()] {
        for map in order {
            rt.update(|s, _| {
                s.map.picture = Print::default();
                map.put_up(s);
                s.tend_map();
            });
            let style = rt.state.map_style();
            wait(&mut rt, 90);
            let shown = rt.state.map.picture.shown.as_ref().expect("a painted map");
            assert_eq!(shown.scene.style, style);
            let mut goes_right = false;
            let frame = || {
                goes_right = !goes_right;
                rt.update(|s, tx| {
                    s.map.camera.pan([if goes_right { 0.4 } else { -0.4 }, 0.0]);
                    s.tend_map();
                    s.move_map(tx.clock(), tx);
                    tx.live_only();
                });
                rt.frame(FRAME);
            };
            println!("{};{:.3}", map.name, median_of_the_time_it_takes(200, frame).as_secs_f64() * 1e3);
        }
    }
}

#[test]
fn a_map_like_a_design_asks_for_streets_before_they_show_and_from_further_away() {
    let mut rt = open("map");
    let depths_asked_for = |rt: &mut Runtime<State>, zoom: f64| {
        rt.state.map.camera.jump(View { zoom, ..rt.state.map.camera.view });
        let ids = rt.state.map.tiles_wanted(rt.state.map_style());
        let mut depths: Vec<u8> = ids.iter().map(|id| id.depth).collect();
        depths.dedup();
        depths
    };
    let streets_appear_from = ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR.start;
    assert!(depths_asked_for(&mut rt, Camera::HOME_ZOOM).is_empty());
    let soon = depths_asked_for(&mut rt, streets_appear_from * 0.6);
    assert_eq!(soon, depths_asked_for(&mut rt, streets_appear_from), "what comes soon is what shows first");
    assert!(!soon.is_empty());
    let [near, further] = depths_asked_for(&mut rt, 900_000.0)[..] else { panic!("only one depth is asked for") };
    assert!(further < near);
}

fn asks_for_the_next_frame(rt: &Runtime<State>) -> bool {
    rt.next_wake().is_some_and(|wake| wake.as_secs_f64() < FRAME)
}

type Cover = (&'static str, fn(&mut State), fn(&mut State));

const COVERS: [Cover; 5] = [
    ("the options", |s| s.map.open = Some(Panel::Sheet), |s| s.map.open = None),
    ("the key", |s| s.map.open = Some(Panel::Key), |s| s.map.open = None),
    ("the storms", |s| s.map.open = Some(Panel::AllStorms), |s| s.map.open = None),
    ("the cities", |s| s.cities_open = true, |s| s.cities_open = false),
    ("another app", |s| s.on_focus(false, &mut Tx::default()), |s| s.on_focus(true, &mut Tx::default())),
];

#[test]
fn the_wind_blows_on_under_whatever_covers_the_map() {
    let mut rt = open("map-wind");
    let drops = |rt: &Runtime<State>| rt.state.map.breeze.places().collect::<Vec<_>>();
    for (name, cover, uncover) in COVERS {
        blow(&mut rt, 60);
        rt.update(|s, _| cover(s));
        let before = drops(&rt);
        blow(&mut rt, 1);
        assert!(!before.is_empty() && drops(&rt) != before, "it stops under {name}");
        assert!(asks_for_the_next_frame(&rt), "{name}");
        rt.update(|s, _| uncover(s));
    }
}

#[test]
fn time_that_plays_pauses_under_whatever_covers_the_map_and_then_plays_on() {
    let mut rt = open("map");
    rt.update(|s, tx| s.toggle_play(tx));
    let time = |rt: &Runtime<State>| rt.state.map.time_unless_latest;
    for (name, cover, uncover) in COVERS {
        blow(&mut rt, 10);
        let before = time(&rt);
        rt.update(|s, _| cover(s));
        blow(&mut rt, 30);
        assert_eq!(time(&rt), before, "it plays under {name}");
        assert!(!asks_for_the_next_frame(&rt), "{name}");
        rt.update(|s, _| uncover(s));
        blow(&mut rt, 10);
        assert!(time(&rt) > before && rt.state.map.tape.is_playing(), "{name}");
    }
}

#[test]
fn play_closes_what_covers_the_map() {
    let mut rt = open("map");
    rt.update(|s, tx| {
        s.map.open = Some(Panel::AllStorms);
        s.toggle_play(tx);
    });
    assert!(rt.state.map.open.is_none() && rt.state.map.tape.is_playing());
}

#[test]
fn a_flick_still_comes_to_rest_under_the_options() {
    let mut rt = open("map");
    swipe(&mut rt, 120.0, 620.0, 320.0);
    rt.update(|s, _| s.map.open = Some(Panel::Sheet));
    settle(&mut rt);
}
