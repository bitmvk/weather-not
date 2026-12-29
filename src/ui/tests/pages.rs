use super::*;
use crate::map::Style;
use crate::map_choice::DrawnLike;
use crate::weather::DAY;
use rune::{Haptic, ImpactStrength};

#[test]
fn pages_keep_touches_from_the_forecast() {
    for scene in ["settings", "about"] {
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
fn swiping_the_settings_scrolls_and_opens_nothing() {
    let top_of_the_last_section = |rt: &Runtime<State>| {
        let is_its_title = |e: &rune::ElementInfo| e.text.as_deref() == Some("About");
        rt.elements().iter().find(|&e| is_its_title(e)).expect("a section about the app").rect[1]
    };
    for y in (120..780).step_by(33) {
        let mut rt = open("settings");
        let before = what_a_stray_press_on_the_forecast_changes(&rt);
        let (settings, top) = (rt.state.settings.clone(), top_of_the_last_section(&rt));
        swipe(&mut rt, 180.0, y as f32, y as f32 - 90.0);
        wait(&mut rt, 60);
        assert!(top_of_the_last_section(&rt) < top - 50.0, "did not scroll from {y}");
        assert_eq!(rt.state.pages, [Page::Settings], "opened something from {y}");
        assert_eq!(rt.state.settings, settings, "chose something from {y}");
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
    assert!(rt.state.designs.top_of_the_day.is_out_of_sight());
    let (last_day_in_the_calendar, back_arrow) = ([330.0, 34.0], [26.0, 34.0]);
    tap(&mut rt, last_day_in_the_calendar[0], last_day_in_the_calendar[1]);
    wait(&mut rt, 60);
    assert_eq!(rt.state.pages, [Page::Day(thursday + 4 * DAY)]);
    tap(&mut rt, back_arrow[0], back_arrow[1]);
    wait(&mut rt, 60);
    assert!(rt.state.pages.is_empty());
    assert!(tops(&rt, design::KEY_OF_THE_PAGE_OF_A_DAY).is_empty());
}

#[test]
fn swiping_the_forecast_presses_nothing() {
    for (x, from) in [(180.0, 200.0), (180.0, 420.0), (180.0, 757.0), (42.0, 757.0), (318.0, 757.0)] {
        let mut rt = open("rain");
        let written = rt.state.desk.writing;
        swipe(&mut rt, x, from, from - 200.0);
        wait(&mut rt, 60);
        let s = &rt.state;
        assert!(s.pages.is_empty() && !s.cities_open && s.desk.writing == written, "pressed something at {x}, {from}");
    }
}

fn designs_to_choose(rt: &Runtime<State>) -> Vec<(String, [f32; 4])> {
    choices_on(rt, "designs/")
}

fn choices_on(rt: &Runtime<State>, page: &str) -> Vec<(String, [f32; 4])> {
    let is_a_choice = |e: &rune::ElementInfo| e.role == "radio" && e.path.contains(page);
    let choices = rt.elements().into_iter().filter(is_a_choice);
    choices.map(|e| (e.label.expect("a name"), e.rect)).collect()
}

#[test]
fn a_design_is_chosen_by_its_picture_and_the_page_stays_open() {
    for design in DESIGNS {
        let mut rt = open_in_a_window("classic", "designs", (360.0, 1400.0));
        let choices = designs_to_choose(&rt);
        assert_eq!(
            choices.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(),
            DESIGNS.iter().map(|design| design.name).collect::<Vec<_>>()
        );
        let (_, [x, y, wide, tall]) = choices.iter().find(|(name, _)| name == design.name).unwrap();
        tap(&mut rt, x + wide / 2.0, y + tall / 2.0);
        wait(&mut rt, 60);
        assert_eq!(rt.state.design().id, design.id);
        assert_eq!(rt.state.pages, [Page::Settings, Page::Designs]);
        rt.update(|s, _| assert!(s.back()));
        assert_eq!(rt.state.pages, [Page::Settings]);
    }
}

#[test]
fn a_map_theme_is_chosen_by_its_picture_and_the_page_stays_open() {
    let names = ["Follow the design"].into_iter().chain(DESIGNS.iter().map(|design| design.name));
    let names: Vec<&str> = names.chain(["Dark", "Map", "Satellite"]).collect();
    let mut rt = open_in_a_window("classic", "map-themes", (360.0, 2400.0));
    let named = |choices: &[(String, [f32; 4])]| choices.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>();
    assert_eq!(named(&choices_on(&rt, "map themes/")), names);
    let mut chosen: Vec<Style> = Vec::new();
    for (_, [x, y, wide, tall]) in choices_on(&rt, "map themes/").into_iter().skip(1) {
        tap(&mut rt, x + wide / 2.0, y + tall / 2.0);
        wait(&mut rt, 60);
        let style = rt.state.map_style();
        assert!(!chosen.contains(&style), "{style:?} twice");
        chosen.push(style);
        assert_eq!(rt.state.pages, [Page::Settings, Page::MapThemes]);
    }
    let (_, [x, y, wide, tall]) = choices_on(&rt, "map themes/").swap_remove(0);
    tap(&mut rt, x + wide / 2.0, y + tall / 2.0);
    wait(&mut rt, 60);
    assert!(rt.state.is_map_drawn_like(&DrawnLike::TheDesign), "back to following the design");
}

#[test]
fn every_row_of_the_settings_opens_a_page_that_leads_back() {
    let rows = [
        ("Design, Classic", Page::Designs),
        ("Map theme, Classic, like the design", Page::MapThemes),
        ("Barry", Page::Barry),
        ("What is shown", Page::PlacesForFacts),
        ("Units", Page::Units),
        ("Forecast source", Page::Source),
        ("Licences and credits", Page::About),
    ];
    let mut rt = open_in_a_window("classic", "settings", (360.0, 1400.0));
    for (row, page) in rows {
        tap_the_one_called(&mut rt, row);
        assert_eq!(rt.state.pages, [Page::Settings, page], "{row}");
        rt.update(|s, _| assert!(s.back()));
        wait(&mut rt, 60);
    }
}

#[test]
fn the_settings_are_where_they_were_after_choosing_a_design() {
    let mut rt = open_in_a_window("ink", "settings", (320.0, 480.0));
    let top_of_the_row = |rt: &Runtime<State>| {
        rt.elements().iter().find(|e| e.role == "button" && e.label.as_deref() == Some("Design, Ink")).unwrap().rect[1]
    };
    let unscrolled = top_of_the_row(&rt);
    swipe(&mut rt, 160.0, 400.0, 360.0);
    wait(&mut rt, 90);
    let before = top_of_the_row(&rt);
    assert!(before < unscrolled - 10.0, "did not scroll");
    tap(&mut rt, 160.0, before + 40.0);
    wait(&mut rt, 60);
    assert_eq!(rt.state.pages, [Page::Settings, Page::Designs]);
    rt.update(|s, _| assert!(s.back()));
    wait(&mut rt, 60);
    assert_eq!((rt.state.pages.clone(), top_of_the_row(&rt)), (vec![Page::Settings], before));
}
