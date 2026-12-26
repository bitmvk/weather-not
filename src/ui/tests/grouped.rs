use super::*;
use crate::appearance::Appearance;
use crate::ui::app::Step;
use crate::ui::design::DESIGNS;
use crate::ui::palette::{Rgb, rgb};
use rune::ElementInfo;

const DESIGNS_THAT_FOLLOW_THE_PHONE: [&str; 4] = ["material", "one-ui", "ascii", "shadow-box"];
const LEAST_MARGIN_OF_A_DESIGN_WITH_LARGE_LETTERS: [(&str, f32); 5] =
    [("material", 15.5), ("one-ui", 15.5), ("ascii", 15.5), ("shadow-box", 15.5), ("ink", 7.5)];
const NARROW_AND_USUAL_PHONES: [f32; 2] = [320.0, 360.0];

fn words_of_the_page_on_top(rt: &Runtime<State>) -> Vec<(String, [f32; 4])> {
    let elements = rt.elements();
    let start = elements.iter().position(|e| e.key.as_deref() == Some("day page")).unwrap_or(0);
    let is_on_the_page = |e: &&ElementInfo| !["tabs", "bar"].iter().any(|key| e.path.contains(key));
    let words = |e: &ElementInfo| Some((e.text.clone().filter(|text| !text.is_empty())?, e.rect));
    elements[start..].iter().filter(is_on_the_page).filter_map(words).collect()
}

fn overlap([ax, ay, aw, ah]: [f32; 4], [bx, by, bw, bh]: [f32; 4]) -> bool {
    const SPACE_AROUND_LETTERS: f32 = 1.0;
    let share = |a: f32, wide: f32, b: f32, other: f32| (a + wide).min(b + other) - a.max(b);
    share(ax, aw, bx, bw) > SPACE_AROUND_LETTERS && share(ay, ah, by, bh) > SPACE_AROUND_LETTERS
}

#[test]
fn large_letters_are_neither_cut_nor_on_top_of_each_other() {
    for_each_at_the_same_time(&LEAST_MARGIN_OF_A_DESIGN_WITH_LARGE_LETTERS, |(design, least_margin)| {
        for (scene, width) in ["rain", "snow", "warning", "advisory", "rain-day"]
            .into_iter()
            .flat_map(|scene| NARROW_AND_USUAL_PHONES.map(|width| (scene, width)))
        {
            for times in [1.0, 1.3, 2.0] {
                let mut rt = open_in_a_window(design, scene, (width, 800.0));
                rt.set_system_text_scale(times);
                wait(&mut rt, 90);
                let words = words_of_the_page_on_top(&rt);
                let what = format!("{design} {scene} at {width} with letters {times} times as large");
                assert!(words.len() > 60, "{what}: {} words", words.len());
                for (text, [left, _, wide, _]) in &words {
                    let is_in = *left >= *least_margin && left + wide <= width - least_margin;
                    assert!(is_in, "{what}: {text} goes from {left} to {}", left + wide);
                }
                for (i, (text, rect)) in words.iter().enumerate() {
                    let on_top = words[i + 1..].iter().find(|(_, other)| overlap(*rect, *other));
                    assert!(on_top.is_none(), "{what}: {text} {rect:?} and {on_top:?}");
                }
            }
        }
    });
}

#[test]
fn a_design_turns_dark_with_the_phone() {
    for design in DESIGNS_THAT_FOLLOW_THE_PHONE {
        let mut rt = open_in(design, "rain");
        let page = |rt: &Runtime<State>| rt.state.theme().page;
        let light = page(&rt);
        rt.update(|s, _| s.appearance = Appearance { is_dark: true, ..s.appearance });
        let is_made_for_dark_words = |page: Rgb| page.contrast(rgb(0)) > page.contrast(rgb(0xFFFFFF));
        assert!(is_made_for_dark_words(light) && !is_made_for_dark_words(page(&rt)), "{design}");
    }
    let mut rt = open("rain");
    let before = rt.state.theme();
    rt.update(|s, _| s.appearance.is_dark = true);
    assert_eq!(rt.state.theme(), before, "Classic looks the same day and night");
}

#[test]
fn the_onboarding_is_readable_over_its_night_in_every_design() {
    const LIGHTEST_PART_OF_THE_NIGHT: Rgb = rgb(0x1E2658);
    for (design, is_dark) in DESIGNS.iter().flat_map(|design| [(design.id, false), (design.id, true)]) {
        for step in [Step::Level, Step::Place, Step::Source] {
            let mut rt = open_in(design, "rain");
            rt.update(move |s, _| (s.appearance.is_dark, s.step) = (is_dark, Some(step)));
            let t = rt.state.theme();
            let quiet = t.colours_instead_of_shades.map_or(t.ink, |whole| whole.quiet_words);
            for ink in [t.ink, quiet] {
                assert!(ink.contrast(LIGHTEST_PART_OF_THE_NIGHT) >= 4.5, "{design} dark {is_dark}: {ink:?}");
            }
        }
    }
}

#[test]
fn a_shared_page_has_readable_words_in_every_design() {
    const LEAST: f32 = 4.5;
    for (design, is_dark) in
        DESIGNS_THAT_FOLLOW_THE_PHONE.into_iter().chain(["ink"]).flat_map(|id| [(id, false), (id, true)])
    {
        let mut rt = open_in(design, "rain");
        rt.update(move |s, _| s.appearance.is_dark = is_dark);
        let t = rt.state.theme();
        let whole = t.colours_instead_of_shades.expect("whole colours");
        for ink in [t.ink, whole.quiet_words] {
            for ground in [t.page, t.bar_and_cities, t.panel_over_the_map, whole.box_ground, whole.layer_that_is_on] {
                assert!(ink.contrast(ground) >= LEAST, "{design} {is_dark}: {ink:?} on {ground:?}");
            }
        }
        assert!(t.ink_on_picked.contrast(t.picked) >= LEAST, "{design} {is_dark}");
    }
}
