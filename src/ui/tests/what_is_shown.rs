use super::*;
use crate::report::name_of_a_fact;
use crate::shown::{Fact, FactsToShow, PlaceForFacts};

const TALL_ENOUGH_FOR_EVERY_ROW: (f32, f32) = (360.0, 1600.0);

fn choosing_the_hours() -> Runtime<State> {
    open_in_a_window("classic", "classic-choose-hours", TALL_ENOUGH_FOR_EVERY_ROW)
}

fn in_the_hours(rt: &Runtime<State>) -> FactsToShow {
    rt.state.settings.shown.in_the_hours.clone()
}

#[test]
fn a_tap_adds_a_fact_at_the_end_or_takes_it_away_and_one_button_brings_the_usual_back() {
    let mut rt = choosing_the_hours();
    tap_the_one_called(&mut rt, "Humidity");
    let with_humidity = [Fact::FeelsLike, Fact::ChanceOfRain, Fact::Wind, Fact::Humidity];
    assert_eq!(in_the_hours(&rt), FactsToShow::Chosen(with_humidity.to_vec()));
    tap_the_one_called(&mut rt, "Cloud");
    assert_eq!(in_the_hours(&rt), FactsToShow::Chosen(with_humidity.to_vec()), "a fifth fact came in");
    tap_the_one_called(&mut rt, "Chance of rain");
    let without_the_rain = [Fact::FeelsLike, Fact::Wind, Fact::Humidity];
    assert_eq!(in_the_hours(&rt), FactsToShow::Chosen(without_the_rain.to_vec()));
    swipe(&mut rt, 180.0, 1400.0, 1000.0);
    wait(&mut rt, 60);
    let button = rt.elements().into_iter().rfind(|e| e.text.as_deref() == Some("Back to the usual")).unwrap().rect;
    tap(&mut rt, button[0] + 20.0, button[1] + 10.0);
    wait(&mut rt, 60);
    assert_eq!(in_the_hours(&rt), FactsToShow::TheUsual);
}

#[test]
fn a_tap_on_its_handle_moves_a_fact_so_nobody_has_to_drag() {
    let mut rt = choosing_the_hours();
    tap_the_one_called(&mut rt, "Move Wind up");
    let moved = [Fact::FeelsLike, Fact::Wind, Fact::ChanceOfRain];
    assert_eq!(in_the_hours(&rt), FactsToShow::Chosen(moved.to_vec()));
    tap_the_one_called(&mut rt, "Move Feels like down");
    let moved = [Fact::Wind, Fact::FeelsLike, Fact::ChanceOfRain];
    assert_eq!(in_the_hours(&rt), FactsToShow::Chosen(moved.to_vec()));
}

#[test]
fn dragging_its_handle_takes_a_fact_along_and_scrolls_nothing() {
    let mut rt = choosing_the_hours();
    let place_of = |rt: &Runtime<State>, label: &str| {
        rt.elements().into_iter().rfind(|e| e.label.as_deref() == Some(label)).unwrap().rect
    };
    let [x, first, wide, tall] = place_of(&rt, "Move Feels like down");
    let [_, last, ..] = place_of(&rt, "Move Wind up");
    let (x, middle) = (x + wide / 2.0, tall / 2.0);
    swipe(&mut rt, x, first + middle, last + middle);
    wait(&mut rt, 60);
    let moved = [Fact::ChanceOfRain, Fact::Wind, Fact::FeelsLike];
    assert_eq!(in_the_hours(&rt), FactsToShow::Chosen(moved.to_vec()));
    assert_eq!(place_of(&rt, "Move Feels like up")[1], last, "the page scrolled");
    swipe(&mut rt, x, last + middle, first - 200.0);
    wait(&mut rt, 60);
    assert_eq!(in_the_hours(&rt), FactsToShow::Chosen([Fact::FeelsLike, Fact::ChanceOfRain, Fact::Wind].to_vec()));
}

#[test]
fn a_drag_that_comes_back_or_is_cancelled_chooses_nothing() {
    for ending in [TouchPhase::Ended, TouchPhase::Cancelled] {
        let mut rt = choosing_the_hours();
        let handle = rt.elements().into_iter().rfind(|e| e.label.as_deref() == Some("Move Feels like down")).unwrap();
        let [x, y, wide, tall] = handle.rect;
        let (x, y) = (x + wide / 2.0, y + tall / 2.0);
        rt.touch(1, TouchPhase::Started, x, y, 0.0);
        rt.frame(FRAME);
        let away = 2.0 * tall;
        for (i, way) in [0.3, 0.6, 1.0].into_iter().enumerate() {
            rt.touch(1, TouchPhase::Moved, x, y + away * way, (i + 1) as f64 * FRAME);
            rt.frame(FRAME);
        }
        assert_ne!(in_the_hours(&rt), FactsToShow::TheUsual, "{ending:?} moved nothing");
        let last = if ending == TouchPhase::Ended { y } else { y + away };
        rt.touch(1, TouchPhase::Moved, x, last, 5.0 * FRAME);
        rt.frame(FRAME);
        rt.touch(1, ending, x, last, 6.0 * FRAME);
        wait(&mut rt, 10);
        assert_eq!(in_the_hours(&rt), FactsToShow::TheUsual, "{ending:?}");
    }
}

struct Finger {
    at: [f32; 2],
    frames: usize,
}

impl Finger {
    fn on_the_handle(rt: &mut Runtime<State>, label: &str) -> Finger {
        let handle = rt.elements().into_iter().rfind(|e| e.label.as_deref() == Some(label)).unwrap();
        let [x, y, wide, tall] = handle.rect;
        let finger = Finger { at: [x + wide / 2.0, y + tall / 2.0], frames: 0 };
        rt.touch(1, TouchPhase::Started, finger.at[0], finger.at[1], 0.0);
        rt.frame(FRAME);
        finger
    }

    fn feel(&mut self, rt: &mut Runtime<State>, phase: TouchPhase, down_by: f32) {
        self.at[1] += down_by;
        self.frames += 1;
        rt.touch(1, phase, self.at[0], self.at[1], self.frames as f64 * FRAME);
        rt.frame(FRAME);
    }
}

fn top_on_screen(rt: &Runtime<State>, fact: Fact) -> f32 {
    let key = format!("{fact:?}");
    rt.elements().into_iter().rfind(|e| e.key.as_deref() == Some(&key)).unwrap().rect[1]
}

#[test]
fn a_held_fact_stays_under_the_finger_and_no_other_jumps_out_of_its_way() {
    const FURTHEST_IN_A_FRAME: f32 = 20.0;
    const MOVES_THAT_MAY_STILL_BE_A_TAP: usize = 4;
    for design in ["classic", "ink", "material", "one-ui"] {
        let mut rt = open_in_a_window(design, "classic-choose-hours", TALL_ENOUGH_FOR_EVERY_ROW);
        let (rain, wind) = (top_on_screen(&rt, Fact::ChanceOfRain), top_on_screen(&rt, Fact::Wind));
        let mut finger = Finger::on_the_handle(&mut rt, "Move Wind up");
        let mut rain_was_at = rain;
        let there_and_back = [-3.0; 20].into_iter().chain([3.0; 20]);
        for (i, step) in there_and_back.enumerate() {
            finger.feel(&mut rt, TouchPhase::Moved, step);
            let moved_by = -3.0 * if i < 20 { i as f32 + 1.0 } else { 39.0 - i as f32 };
            let held_at = (wind + moved_by).max(rain - (wind - rain));
            let wind_is_at = top_on_screen(&rt, Fact::Wind);
            let is_where_the_finger_is = (wind_is_at - held_at).abs() < 1.0;
            assert!(
                is_where_the_finger_is || i < MOVES_THAT_MAY_STILL_BE_A_TAP,
                "{design}, move {i}: Wind is at {wind_is_at}, not {held_at}"
            );
            let rain_is_at = top_on_screen(&rt, Fact::ChanceOfRain);
            assert!((rain_is_at - rain_was_at).abs() < FURTHEST_IN_A_FRAME, "{design}: the rain jumped");
            rain_was_at = rain_is_at;
        }
        finger.feel(&mut rt, TouchPhase::Ended, 0.0);
        assert_eq!(in_the_hours(&rt), FactsToShow::TheUsual, "{design}");
    }
}

#[test]
fn a_dropped_fact_glides_to_its_place_and_nothing_else_moves() {
    const FURTHEST_IN_A_FRAME: f32 = 12.0;
    let mut rt = choosing_the_hours();
    let (rain, wind) = (top_on_screen(&rt, Fact::ChanceOfRain), top_on_screen(&rt, Fact::Wind));
    let mut finger = Finger::on_the_handle(&mut rt, "Move Wind up");
    for _ in 0..45 {
        finger.feel(&mut rt, TouchPhase::Moved, -1.0);
    }
    wait(&mut rt, 60);
    let mut was_at = top_on_screen(&rt, Fact::Wind);
    finger.feel(&mut rt, TouchPhase::Ended, 0.0);
    for _ in 0..60 {
        let is_at = top_on_screen(&rt, Fact::Wind);
        assert!((is_at - was_at).abs() < FURTHEST_IN_A_FRAME, "Wind jumped from {was_at} to {is_at}");
        assert!((top_on_screen(&rt, Fact::ChanceOfRain) - wind).abs() < 1.0, "the rain moved after the drop");
        was_at = is_at;
        rt.frame(FRAME);
    }
    assert!((was_at - rain).abs() < 1.0);
    assert_eq!(in_the_hours(&rt), FactsToShow::Chosen([Fact::FeelsLike, Fact::Wind, Fact::ChanceOfRain].to_vec()));
}

#[test]
fn a_finger_that_trembles_halfway_moves_a_fact_only_once() {
    let mut rt = choosing_the_hours();
    let apart = top_on_screen(&rt, Fact::Wind) - top_on_screen(&rt, Fact::ChanceOfRain);
    let mut finger = Finger::on_the_handle(&mut rt, "Move Wind up");
    finger.feel(&mut rt, TouchPhase::Moved, -0.62 * apart);
    let moved = in_the_hours(&rt);
    assert_ne!(moved, FactsToShow::TheUsual);
    for tremble in [8.0, -8.0].repeat(10) {
        finger.feel(&mut rt, TouchPhase::Moved, tremble);
        assert_eq!(in_the_hours(&rt), moved);
    }
}

#[test]
fn a_page_that_closes_under_the_finger_lets_go_of_the_fact() {
    let mut rt = choosing_the_hours();
    let mut finger = Finger::on_the_handle(&mut rt, "Move Wind up");
    finger.feel(&mut rt, TouchPhase::Moved, -50.0);
    rt.update(|s, _| s.pages.clear());
    wait(&mut rt, 60);
    finger.feel(&mut rt, TouchPhase::Moved, -10.0);
    finger.feel(&mut rt, TouchPhase::Ended, 0.0);
    wait(&mut rt, 60);
    assert!(rt.state.held_fact.is_none());
}

#[test]
fn a_screen_reader_hears_the_value_of_a_fact_with_its_name() {
    let labels = labels(&choosing_the_hours());
    assert!(labels.iter().any(|label| label == "Chance of rain, 90%"), "{labels:?}");
}

#[test]
fn every_design_has_a_page_for_every_place_with_every_fact_on_it() {
    for_each_at_the_same_time(DESIGNS, |design| {
        for place in PlaceForFacts::ALL {
            let mut rt = open_in_a_window(design.id, "settings", TALL_ENOUGH_FOR_EVERY_ROW);
            rt.update(move |s, _| s.open(Page::WhatIsShown(place)));
            wait(&mut rt, 60);
            let labels = labels(&rt);
            for &fact in place.facts_from_the_most_usual_on() {
                let name = name_of_a_fact(fact, place);
                assert!(labels.iter().any(|label| label.starts_with(name)), "{} {place:?} {name}", design.id);
            }
        }
    });
}

#[test]
fn a_heading_goes_with_the_facts_below_it() {
    let headings_when = |design: &str, facts: FactsToShow| -> Vec<&str> {
        let mut rt = open_in_a_window(design, "rain", (360.0, 4000.0));
        rt.update(move |s, _| {
            s.show_facts(PlaceForFacts::BelowTheWeek, facts.clone());
            s.show_facts(PlaceForFacts::ADaysPage, facts);
        });
        wait(&mut rt, 60);
        let has = |rt: &Runtime<State>, words: &str| rt.elements().iter().any(|e| e.text.as_deref() == Some(words));
        let is_over_the_cards = has(&rt, "Right now");
        rt.update(|s, _| s.open_day(s.now / HOUR * HOUR));
        wait(&mut rt, 60);
        let is_over_the_day = has(&rt, "The day");
        [is_over_the_cards.then_some("Right now"), is_over_the_day.then_some("The day")].into_iter().flatten().collect()
    };
    for design in ["teletext", "pixel", "ascii", "shadow-box", "ink"] {
        assert_eq!(headings_when(design, FactsToShow::TheUsual), ["Right now", "The day"], "{design}");
        assert!(headings_when(design, FactsToShow::Chosen(Vec::new())).is_empty(), "{design}");
    }
}

#[test]
fn an_open_hour_says_every_known_fact_aloud_whatever_it_shows() {
    for design in DESIGNS {
        let rt = open_in_a_window(design.id, &format!("{}-few-hour", design.id), TALL_ENOUGH_FOR_EVERY_ROW);
        let report = rt.state.report().unwrap();
        let hour = report.forecast.hours.iter().find(|hour| Some(hour.time) == rt.state.hour).unwrap();
        let aloud = report.details_read_aloud(hour);
        assert!(aloud.contains("Humidity") && !report.facts_of(hour).iter().any(|fact| fact.name == "Humidity"));
        assert_eq!(labels(&rt).iter().filter(|&label| *label == aloud).count(), 1, "{}", design.id);
    }
}
