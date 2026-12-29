use super::*;
use crate::ui::parts::family;

#[test]
fn a_severe_warning_is_in_plain_print_on_every_page() {
    let mut rt = open_in("pixel", "warning");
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

#[test]
fn every_word_beside_an_open_hour_changes_its_colour_when_the_phone_turns_dark_or_light() {
    let mut rt = open_in_a_window("pixel", "pixel-hour", (360.0, 1600.0));
    let mut words_after_turning = |is_dark| {
        rt.update(move |s, _| s.appearance_of_the_phone.is_dark = is_dark);
        settle(&mut rt, FRAMES_TO_OPEN);
        let top = tops(&rt, "strip")[0];
        let words = rt.elements().into_iter().filter(|e| e.rect[1] >= top && e.text.is_some());
        words.map(|e| (e.text, e.text_color.expect("words have a colour"))).collect::<Vec<_>>()
    };
    let [light, dark, light_again] = [false, true, false].map(&mut words_after_turning);
    assert_eq!(light, light_again);
    assert_eq!(light.len(), dark.len());
    for (by_day, by_night) in light.iter().zip(&dark) {
        assert!(by_day.0 == by_night.0 && by_day.1 != by_night.1, "{by_day:?} {by_night:?}");
    }
}
