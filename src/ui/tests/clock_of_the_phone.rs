use super::*;
use crate::appearance::LightOrDark;
use crate::map_choice::Surface;
use rune::ColorScheme;

fn told_to_the_phone(rt: &mut Runtime<State>) -> ColorScheme {
    settle(rt, FRAMES_TO_OPEN);
    rt.host.color_scheme
}

fn open_with_a_poll(design: &str, scene: &str) -> Runtime<State> {
    let mut rt = open_in(design, scene);
    rt.poll = Some(State::before_every_frame);
    rt
}

#[test]
fn the_clock_of_the_phone_is_readable_over_every_sky() {
    use ColorScheme::{Dark, Light};
    for (design, scene, expected) in [
        ("classic", "classic-clear", Light),
        ("classic", "classic-night", Dark),
        ("classic", "classic-break", Light),
        ("classic", "classic-clear-dark", Light),
        ("classic", "classic-storm-dark", Dark),
        ("classic", "classic-day", Light),
        ("pixel", "pixel-rain", Dark),
        ("pixel", "pixel-day", Light),
        ("shadow-box", "shadow-box-night", Dark),
        ("shadow-box", "shadow-box-day", Dark),
        ("material", "material-night", Light),
        ("ink", "ink-night", Light),
        ("ink", "ink-dark", Dark),
        ("teletext", "teletext", Light),
    ] {
        assert_eq!(told_to_the_phone(&mut open_with_a_poll(design, scene)), expected, "{scene}");
    }
}

#[test]
fn the_clock_of_the_phone_goes_with_the_page_once_the_sky_is_scrolled_away() {
    for (design, scene) in [("classic", "classic-night"), ("pixel", "pixel-rain"), ("shadow-box", "shadow-box-night")] {
        let mut rt = open_with_a_poll(design, scene);
        assert_eq!(told_to_the_phone(&mut rt), ColorScheme::Dark, "{design}");
        for _ in 0..3 {
            swipe(&mut rt, 180.0, 600.0, 200.0);
        }
        assert_eq!(told_to_the_phone(&mut rt), ColorScheme::Light, "{design} scrolled down");
        rt.update(|s, _| s.set_light_or_dark(LightOrDark::Dark));
        assert_eq!(told_to_the_phone(&mut rt), ColorScheme::Dark, "{design} turned dark");
    }
}

#[test]
fn the_clock_of_the_phone_goes_with_the_page_on_top() {
    let mut rt = open_with_a_poll("classic", "classic-night");
    rt.update(|s, _| s.open(Page::Settings));
    assert_eq!(told_to_the_phone(&mut rt), ColorScheme::Light);
    rt.update(|s, _| {
        s.back();
        s.open(Page::Map);
    });
    assert_eq!(told_to_the_phone(&mut rt), ColorScheme::Light);
    rt.update(|s, _| s.show_the_map_on(Surface::Satellite));
    assert_eq!(told_to_the_phone(&mut rt), ColorScheme::Dark);
}
