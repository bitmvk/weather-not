use super::*;
use crate::map::{Kind, Layer, Lines, Style};
use crate::ui::map::Panel;
use rune::Haptic;

/// The middle of the city's mark on the map.
fn city(rt: &Runtime<State>) -> [f32; 2] {
    let mark = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("city")).expect("a city on the map");
    [mark.rect[0], mark.rect[1]]
}

/// Frames in which the map may move on by itself, as `State::before_every_frame` has it do in a window.
fn drift(rt: &mut Runtime<State>, frames: usize) {
    for _ in 0..frames {
        rt.update(|s, tx| {
            s.move_map(tx.clock(), tx);
        });
        rt.frame(FRAME);
    }
    assert!(!rt.state.map.camera.is_moving());
}

#[test]
fn the_map_follows_a_finger_and_then_coasts() {
    let mut rt = open("map");
    let before = what_a_stray_press_on_the_forecast_changes(&rt);
    let start = city(&rt);
    assert!((start[0] - 180.0).abs() < 1.0 && (start[1] - 400.0).abs() < 1.0, "{start:?}");
    rt.touch(1, TouchPhase::Started, 100.0, 500.0, 0.0);
    for k in 1..=10 {
        rt.touch(1, TouchPhase::Moved, 100.0 + 6.0 * k as f32, 500.0 - 4.0 * k as f32, k as f64 * FRAME);
        rt.frame(FRAME);
    }
    let held = city(&rt);
    assert!((held[0] - start[0] - 60.0).abs() < 1.0 && (held[1] - start[1] + 40.0).abs() < 1.0, "{held:?}");
    rt.touch(1, TouchPhase::Ended, 160.0, 460.0, 10.5 * FRAME);
    drift(&mut rt, 120);
    let end = city(&rt);
    assert!(end[0] > held[0] + 30.0 && end[1] < held[1] - 20.0, "did not coast: {held:?} to {end:?}");
    assert_eq!(what_a_stray_press_on_the_forecast_changes(&rt), before);
}

#[test]
fn two_fingers_zoom_the_map_around_themselves() {
    let mut rt = open("map");
    let ([x, y], zoom) = (city(&rt), rt.state.map.camera.view.zoom);
    // One finger lands first, as fingers do, and the city is right between them.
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
    // It is sharp again: painted for this very zoom.
    assert_eq!(rt.state.map.camera.scale.get(), 1.0);
}

/// Taps the map twice, as unsteadily as a thumb does. The second tap goes on to `drag` points
/// down before the finger lifts. Returns how much larger the map is after that.
fn double_tap(rt: &mut Runtime<State>, start: f64, drag: f32) -> f64 {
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
    drift(rt, 90);
    rt.state.map.camera.view.zoom / zoom
}

#[test]
fn a_double_tap_goes_closer_and_the_next_one_back() {
    let mut rt = open("map");
    assert!((double_tap(&mut rt, 0.0, 0.0) - 3.0).abs() < 0.01);
    assert!((double_tap(&mut rt, 3.0, 0.0) * 3.0 - 1.0).abs() < 0.01);
    assert!((double_tap(&mut rt, 6.0, 0.0) - 3.0).abs() < 0.01);
}

#[test]
fn a_double_tap_that_stays_down_zooms() {
    let mut rt = open("map");
    let mark = city(&rt);
    let grown = double_tap(&mut rt, 0.0, 100.0);
    assert!((1.9..2.2).contains(&grown), "grew {grown}");
    // Around the place it was on.
    let now = city(&rt);
    assert!((now[0] - 131.0 - (mark[0] - 131.0) * grown as f32).abs() < 2.0, "{mark:?} {now:?}");
    assert!((now[1] - 492.0 - (mark[1] - 492.0) * grown as f32).abs() < 2.0, "{mark:?} {now:?}");
    assert_eq!(rt.state.map.camera.scale.get(), 1.0);
    let shrunk = double_tap(&mut rt, 3.0, -100.0);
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

#[test]
fn the_tape_runs_under_its_head() {
    let mut rt = open("map");
    rt.take_haptics();
    let scale = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("times")).unwrap().rect;
    let (x, middle) = (scale[0] + 30.0, scale[1] + scale[3] / 2.0);
    let (tape, head) = (|rt: &Runtime<State>| tops(rt, "tape")[0], |rt: &Runtime<State>| tops(rt, "time")[0]);
    let (from, still, latest) = (tape(&rt), head(&rt), rt.state.map.key(rt.state.now).1);
    assert!(rt.state.map.time.is_none());
    // Down, and into the past.
    rt.touch(1, TouchPhase::Started, x, middle, 0.0);
    for k in 1..=30 {
        rt.touch(1, TouchPhase::Moved, x, middle + 4.0 * k as f32, k as f64 * FRAME);
        rt.frame(FRAME);
        assert!(k < 4 || (tape(&rt) - from - 4.0 * k as f32).abs() < 0.5, "{} at {k}", tape(&rt) - from);
        assert_eq!(head(&rt), still);
    }
    // A finger that rests first does not flick.
    for k in 31..=45 {
        rt.touch(1, TouchPhase::Moved, x, middle + 120.0, k as f64 * FRAME);
        rt.frame(FRAME);
    }
    rt.touch(1, TouchPhase::Ended, x, middle + 120.0, 46.0 * FRAME);
    drift(&mut rt, 60);
    let steps = rt.take_haptics();
    assert!((8..=12).contains(&steps.len()), "{steps:?}");
    assert!(steps.iter().all(|haptic| *haptic == Haptic::Selection));
    // Ten hours, to the nearest picture.
    let time = rt.state.map.time.expect("an earlier time");
    assert!((time - latest + 10 * 3600).abs() <= 1800 && time % 3600 == 0, "{}", time - latest);
    // A tap goes to the hour under the finger.
    tap(&mut rt, x, middle + 48.0);
    drift(&mut rt, 90);
    assert_eq!(rt.state.map.time, Some(time + 4 * 3600));
    // Another map keeps the time. The ground has not moved.
    rt.update(|s, tx| s.pick_map(Kind::Temperature, tx));
    drift(&mut rt, 60);
    assert_eq!((rt.state.map.kind, rt.state.map.time), (Kind::Temperature, Some(time + 4 * 3600)));
    assert!((city(&rt)[0] - 180.0).abs() < 1.0);
    press(&mut rt, "Now");
    drift(&mut rt, 90);
    assert!(rt.state.map.time.is_none() && tops(&rt, "Now").is_empty());
    assert!(rt.state.back() && rt.state.pages.is_empty());
}

#[test]
fn a_flick_takes_the_tape_to_the_end() {
    let mut rt = open("map-wind");
    let scale = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("times")).unwrap().rect;
    for _ in 0..12 {
        swipe(&mut rt, scale[0] + 30.0, scale[1] + 40.0, scale[1] + scale[3] - 20.0);
        drift(&mut rt, 120);
    }
    let now = rt.state.now;
    let [first, _] = rt.state.map.index.reach(rt.state.map.kind, now);
    assert_eq!(rt.state.map.time, Some(first));
    assert!(now - first >= 7 * 86_400);
}

#[test]
fn the_wind_blows() {
    let mut rt = open("map-wind");
    let drops = |rt: &Runtime<State>| rt.state.map.drops();
    drift(&mut rt, 1);
    rt.update(|s, tx| assert!(!s.move_map(tx.clock(), tx), "it builds the page again"));
    rt.frame(FRAME);
    let before = drops(&rt);
    rt.update(|s, tx| assert!(!s.move_map(tx.clock(), tx)));
    assert!(!before.is_empty() && drops(&rt) != before);
    // It can stand still, and goes with its map.
    rt.update(|s, _| (0..2).for_each(|_| s.switch_layer(Layer::Wind)));
    assert_eq!(rt.state.map.layers.over_wind.lines, Lines::Still);
    drift(&mut rt, 30);
    let still = drops(&rt);
    drift(&mut rt, 30);
    assert!(!still.is_empty() && drops(&rt) == still);
    rt.update(|s, tx| s.pick_map(Kind::Temperature, tx));
    drift(&mut rt, 30);
    assert!(drops(&rt).is_empty());
    // On its own map, the picture is the same with it and without it.
    rt.update(|s, tx| s.pick_map(Kind::Wind, tx));
    for lines in [Lines::Moving, Lines::Off, Lines::Still] {
        rt.update(|s, _| s.switch_layer(Layer::Wind));
        drift(&mut rt, 30);
        assert_eq!(rt.state.settings.map_layers.over_wind.lines, lines);
        assert_eq!(drops(&rt).is_empty(), lines == Lines::Off, "{lines:?}");
    }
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
    // It neither waits for the next picture nor holds at it.
    let steps: Vec<i64> = heads.windows(2).skip(2).map(|pair| pair[1] - pair[0]).collect();
    let (least, most) = (steps.iter().min().unwrap(), steps.iter().max().unwrap());
    assert!(*least > 0 && most - least < most / 3, "{steps:?}");
    assert!(shapes.windows(2).skip(2).all(|pair| pair[0] != pair[1]));
    rt.update(|s, _| s.switch_layer(Layer::Night));
    assert!(rt.state.map.night.shape.get().is_empty());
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
        drift(&mut rt, 90);
    }
    assert!(city(&rt)[1] < 100.0);
    let y = button(&rt).expect("a way back");
    tap(&mut rt, 325.0, y + 19.0);
    drift(&mut rt, 120);
    assert!((city(&rt)[1] - 400.0).abs() < 1.0);
    assert_eq!(button(&rt), None);
}

#[test]
fn the_map_plays_through_its_times() {
    let mut rt = open("map");
    let play = tops(&rt, "play")[0];
    let is_playing = |rt: &Runtime<State>| rt.state.map.playing.is_some();
    tap(&mut rt, 330.0, play + 19.0);
    assert!(is_playing(&rt));
    let step = |rt: &mut Runtime<State>, frames: usize| {
        for _ in 0..frames {
            rt.update(|s, tx| {
                if s.move_map(tx.clock(), tx) {
                    tx.retained_only(s.map.region.token());
                }
            });
            rt.frame(FRAME);
        }
        rt.state.map.time.expect("a time")
    };
    let first = step(&mut rt, 30);
    let second = step(&mut rt, 60);
    assert!(second > first && first > rt.state.now - 3600, "{first} {second}");
    // Close to the end, after which it starts over from where it was.
    tap(&mut rt, 330.0, play + 19.0);
    assert!(!is_playing(&rt));
    let now = rt.state.now;
    let start = now + 117 * 3600;
    rt.update(|s, _| s.map.time = Some(start));
    tap(&mut rt, 330.0, play + 19.0);
    let times: Vec<i64> = (0..12).map(|_| step(&mut rt, 20)).collect();
    assert!(times.windows(2).any(|pair| pair[1] < pair[0]) && times.iter().all(|&time| time >= start - 5400));
    tap(&mut rt, 330.0, play + 19.0);
    drift(&mut rt, 90);
    assert!(!is_playing(&rt));
    // It stops on a time that the scale has.
    assert_eq!(rt.state.map.time.unwrap_or(0) % 600, 0);
}

/// Presses the middle of the element with this key.
fn press(rt: &mut Runtime<State>, key: &str) {
    let found = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key));
    let [x, y, width, height] = found.unwrap_or_else(|| panic!("no {key}")).rect;
    tap(rt, x + width / 2.0, y + height / 2.0);
    wait(rt, 30);
}

#[test]
fn every_map_has_its_own_choices() {
    let mut rt = open("map");
    assert!(tops(&rt, "sheet").is_empty());
    press(&mut rt, "Maps and layers");
    assert_eq!(rt.state.map.open, Some(Panel::Sheet));
    // The time makes room for it, and comes back.
    assert!(tops(&rt, "clock").is_empty());
    press(&mut rt, "Maps and layers");
    assert_eq!((tops(&rt, "sheet").len(), tops(&rt, "clock").len()), (0, 1));
    press(&mut rt, "Maps and layers");
    press(&mut rt, "switch Grid");
    press(&mut rt, "switch Labels");
    press(&mut rt, "switch Clouds");
    assert_eq!((tops(&rt, "grid").len(), tops(&rt, "Type").len()), (1, 0));
    rt.update(|s, tx| s.pick_map(Kind::Temperature, tx));
    rt.update(|s, tx| s.pick_type(Kind::FeelsLike, tx));
    wait(&mut rt, 30);
    // Every map has its own clouds and wind. The grid is for all.
    assert_eq!((tops(&rt, "grid").len(), tops(&rt, "Type").len()), (1, 1));
    let extras = |rt: &Runtime<State>| rt.state.map.extras((Kind::FeelsLike, rt.state.now)).len();
    assert_eq!(extras(&rt), 0);
    press(&mut rt, "switch Clouds");
    press(&mut rt, "switch Wind");
    assert_eq!(extras(&rt), 2);
    // It comes back as it was left.
    for map in [Kind::Rain, Kind::Temperature] {
        rt.update(|s, tx| s.pick_map(map, tx));
        wait(&mut rt, 30);
    }
    assert_eq!(rt.state.map.kind, Kind::FeelsLike);
    let kept = rt.state.settings.map_layers;
    assert!(kept.grid && !kept.labels && kept.temp == Kind::FeelsLike);
    assert!(kept.over_rain.clouds && kept.over_rain.lines == Lines::Off && kept.over_temp.lines == Lines::Still);
    // Back closes what is open, and then the map. So does a tap on the map, and it slides away.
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
    let middle = |rt: &Runtime<State>, id: &str| {
        let key = format!("storm {id}");
        let mark = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(&key)).expect("a storm on the map");
        [mark.rect[0], mark.rect[1]]
    };
    let id = rt.state.map.index.storms[0].id.clone();
    press(&mut rt, &format!("row {id}"));
    drift(&mut rt, 200);
    assert_eq!(rt.state.map.picked().map(|storm| &storm.id), Some(&id));
    assert_eq!((tops(&rt, "storm card").len(), tops(&rt, "track").len()), (1, 1));
    // Closed from its cross, and open again from the list, which has a button while the layer is on.
    press(&mut rt, "Close");
    assert!(rt.state.map.open.is_none());
    press(&mut rt, "Tropical systems");
    assert_eq!((&rt.state.map.open, tops(&rt, "storm list").len()), (&Some(Panel::Storms(None)), 1));
    press(&mut rt, "Close");
    rt.update(|s, _| s.switch_layer(Layer::Tropical));
    wait(&mut rt, 30);
    assert!(tops(&rt, "Tropical systems").is_empty());
    rt.update(|s, _| s.switch_layer(Layer::Tropical));
    wait(&mut rt, 30);
    // Or from its mark.
    let [x, y] = middle(&rt, &id);
    tap(&mut rt, x, y);
    wait(&mut rt, 30);
    assert_eq!(rt.state.map.picked().map(|storm| &storm.id), Some(&id));
    // A tap on nothing closes it.
    tap(&mut rt, x - 110.0, y - 150.0);
    wait(&mut rt, 30);
    assert!(rt.state.map.open.is_none() && tops(&rt, "track").is_empty());
}

#[test]
fn the_map_changes_its_style() {
    let mut rt = open("map");
    rt.state.map.camera.zoom(1e6, [180.0, 400.0]);
    assert_eq!(rt.state.map.camera.view.zoom, Style::Night.deepest());
    for (style, zoom) in [(Style::Street, 1.5e6), (Style::Night, Style::Night.deepest())] {
        rt.update(|s, _| s.pick_style(style));
        rt.state.map.camera.zoom(15.0, [180.0, 400.0]);
        wait(&mut rt, 5);
        assert!((rt.state.map.camera.view.zoom / zoom - 1.0).abs() < 0.01, "{style:?}");
    }
}

/// `cargo test time_map -- --ignored --nocapture`
#[test]
#[ignore = "prints how long things take"]
fn time_map() {
    for scene in ["map", "map-wind", "rain"] {
        let mut rt = open(scene);
        let started = std::time::Instant::now();
        for _ in 0..50 {
            rt.update(|_, tx| tx.instant());
            rt.frame(FRAME);
        }
        println!("{scene}: {:?} to build", started.elapsed() / 50);
        if scene == "rain" {
            continue;
        }
        let started = std::time::Instant::now();
        for _ in 0..50 {
            rt.update(|s, tx| {
                tx.instant();
                tx.retained_only(s.map.region.token());
            });
            rt.frame(FRAME);
        }
        println!("{scene}: {:?} for the map alone, {:?}", started.elapsed() / 50, rt.retained_stats());
        let step = |rt: &mut Runtime<State>, pan: f32| {
            let mut taken = [std::time::Duration::ZERO; 2];
            for _ in 0..50 {
                let started = std::time::Instant::now();
                rt.frame(FRAME);
                taken[1] += started.elapsed();
                rt.update(|s, tx| {
                    let started = std::time::Instant::now();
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
