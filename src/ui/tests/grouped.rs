use super::*;
use crate::appearance::Appearance;
use crate::ui::app::Step;
use crate::ui::design::DESIGNS;
use crate::ui::palette::{Rgb, rgb};

#[test]
fn a_design_turns_dark_with_the_phone() {
    for design in DESIGNS.iter().map(|design| design.id) {
        let mut rt = open_in(design, "rain");
        let page = |rt: &Runtime<State>| theme_on_screen(rt).page;
        let light = page(&rt);
        rt.update(|s, _| s.appearance_of_the_phone = Appearance { is_dark: true, ..s.appearance_of_the_phone });
        let is_made_for_dark_words = |page: Rgb| page.contrast(rgb(0)) > page.contrast(rgb(0xFFFFFF));
        assert!(is_made_for_dark_words(light) && !is_made_for_dark_words(page(&rt)), "{design}");
    }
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
    for (design, is_dark) in DESIGNS.iter().flat_map(|design| [(design.id, false), (design.id, true)]) {
        let mut rt = open_in(design, "rain");
        rt.update(move |s, _| s.appearance_of_the_phone.is_dark = is_dark);
        let t = theme_on_screen(&rt);
        let mut inks = vec![t.ink];
        let mut grounds = vec![t.page, t.bar_and_cities, t.panel_over_the_map];
        if let Some(whole) = t.colours_instead_of_shades {
            inks.push(whole.quiet_words);
            grounds.extend([whole.box_ground, whole.layer_that_is_on]);
        }
        for &ink in &inks {
            for &ground in &grounds {
                assert!(ink.contrast(ground) >= LEAST, "{design} {is_dark}: {ink:?} on {ground:?}");
            }
        }
        assert!(t.ink_on_picked.contrast(t.picked) >= LEAST, "{design} {is_dark}");
        if t.colours_instead_of_shades.is_none() {
            const OPACITY_OF_QUIET_WORDS: f32 = 0.78;
            const MOST_INK_IN_A_GROUND: f32 = 0.18;
            for ground in [t.page, t.page.mix(t.ink, MOST_INK_IN_A_GROUND)] {
                let contrast = ground.mix(t.ink, OPACITY_OF_QUIET_WORDS).contrast(ground);
                assert!(contrast >= LEAST, "{design} {is_dark}: quiet words {contrast} on {ground:?}");
            }
        }
    }
}
