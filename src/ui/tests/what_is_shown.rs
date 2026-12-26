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
fn every_design_has_a_page_for_every_place_with_every_fact_on_it() {
    for_each_at_the_same_time(DESIGNS, |design| {
        for place in PlaceForFacts::ALL {
            let mut rt = open_in_a_window(design.id, "settings", TALL_ENOUGH_FOR_EVERY_ROW);
            rt.update(move |s, _| s.open(Page::WhatIsShown(place)));
            wait(&mut rt, 60);
            let labels = labels(&rt);
            for &fact in place.facts_from_the_most_usual_on() {
                let name = name_of_a_fact(fact, place);
                assert!(labels.iter().any(|label| label == name), "{} {place:?} {name}", design.id);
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
    for design in ["teletext", "pixel", "shadow-box"] {
        assert_eq!(headings_when(design, FactsToShow::TheUsual), ["Right now", "The day"], "{design}");
        assert!(headings_when(design, FactsToShow::Chosen(Vec::new())).is_empty(), "{design}");
    }
}
