use super::*;
use crate::appearance::Appearance;
use crate::ui::app::Step;
use crate::ui::design::DESIGNS;
use crate::ui::palette::{Rgb, rgb};

const DESIGNS_THAT_FOLLOW_THE_PHONE: [&str; 4] = ["material", "one-ui", "ascii", "shadow-box"];

#[test]
fn a_design_turns_dark_with_the_phone() {
    for design in DESIGNS_THAT_FOLLOW_THE_PHONE {
        let mut rt = open_in(design, "rain");
        let page = |rt: &Runtime<State>| theme_on_screen(rt).page;
        let light = page(&rt);
        rt.update(|s, _| s.appearance_of_the_phone = Appearance { is_dark: true, ..s.appearance_of_the_phone });
        let is_made_for_dark_words = |page: Rgb| page.contrast(rgb(0)) > page.contrast(rgb(0xFFFFFF));
        assert!(is_made_for_dark_words(light) && !is_made_for_dark_words(page(&rt)), "{design}");
    }
    let mut rt = open("rain");
    let before = theme_on_screen(&rt);
    rt.update(|s, _| s.appearance_of_the_phone.is_dark = true);
    assert_eq!(theme_on_screen(&rt), before, "Classic looks the same day and night");
}

#[test]
fn the_onboarding_is_readable_over_its_night_in_every_design() {
    const LIGHTEST_PART_OF_THE_NIGHT: Rgb = rgb(0x1E2658);
    for (design, is_dark) in DESIGNS.iter().flat_map(|design| [(design.id, false), (design.id, true)]) {
        for step in [Step::Level, Step::Place, Step::Source] {
            let mut rt = open_in(design, "rain");
            rt.update(move |s, _| (s.appearance_of_the_phone.is_dark, s.step) = (is_dark, Some(step)));
            let t = theme_on_screen(&rt);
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
        rt.update(move |s, _| s.appearance_of_the_phone.is_dark = is_dark);
        let t = theme_on_screen(&rt);
        let whole = t.colours_instead_of_shades.expect("whole colours");
        for ink in [t.ink, whole.quiet_words] {
            for ground in [t.page, t.bar_and_cities, t.panel_over_the_map, whole.box_ground, whole.layer_that_is_on] {
                assert!(ink.contrast(ground) >= LEAST, "{design} {is_dark}: {ink:?} on {ground:?}");
            }
        }
        assert!(t.ink_on_picked.contrast(t.picked) >= LEAST, "{design} {is_dark}");
    }
}
