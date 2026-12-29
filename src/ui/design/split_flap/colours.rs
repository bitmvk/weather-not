use crate::ui::app::State;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::widget::Widget;

pub const SIGNAL: Rgb = rgb(0xFF6A3D);
const SIGNAL_AS_A_WORD_ON_WHITE: Rgb = rgb(0xA83408);
pub const NEARLY_WHITE: Rgb = rgb(0xF4F4F2);
pub const NEARLY_BLACK: Rgb = rgb(0x101011);
pub const BEHIND_THE_BLACK_FLAPS: Rgb = rgb(0x0A0A0B);
const BEHIND_THE_WHITE_FLAPS: Rgb = rgb(0xD3D5D8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub ink: Rgb,
    pub quiet: Rgb,
    pub ground: Rgb,
    lit: Rgb,
    likely: Rgb,
    unlit: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    Unlit,
    Likely,
    Lit,
    Signal,
}

impl Bar {
    pub fn paint(self, look: Look) -> Rgb {
        match self {
            Bar::Unlit => look.unlit,
            Bar::Likely => look.likely,
            Bar::Lit => look.lit,
            Bar::Signal => SIGNAL,
        }
    }
}

impl Look {
    pub const BLACK_FLAPS: Look = Look {
        ink: NEARLY_WHITE,
        quiet: rgb(0xB9B9B6),
        ground: rgb(0x232325),
        lit: NEARLY_WHITE,
        likely: rgb(0x808083),
        unlit: rgb(0x1E1E20),
    };
    pub const WHITE_FLAPS: Look = Look {
        ink: NEARLY_BLACK,
        quiet: rgb(0x4A4A4A),
        ground: NEARLY_WHITE,
        lit: rgb(0x232325),
        likely: rgb(0xB6B7BC),
        unlit: rgb(0xDADBDE),
    };

    const fn as_an_alarm(self) -> Look {
        Look { ink: NEARLY_BLACK, quiet: NEARLY_BLACK, ground: SIGNAL, ..self }
    }

    pub const fn on(self, ground: Rgb) -> Look {
        Look { ground, ..self }
    }

    pub fn quietly(self) -> Look {
        Look { ink: self.quiet, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flaps {
    Black,
    White,
}

#[derive(Debug, PartialEq)]
pub struct Colours {
    pub flaps: Flaps,
    pub behind_the_flaps: Rgb,
    pub light_left_on_the_hinge: f32,
    pub light_left_in_a_gap: Option<f32>,
    pub shade_of_a_turning_leaf: f32,
    pub words_on_the_frame: Rgb,
    pub usual: Look,
    pub picked: Look,
    pub of_a_detail: Look,
    pub alarm: Look,
    pub advice: Look,
    pub plate_of_a_setting: Rgb,
    pub quiet_words_of_a_setting: Rgb,
    pub edge_of_a_panel: Rgb,
    pub track_of_a_switch: Rgb,
    pub control_that_is_on: Rgb,
}

pub static BLACK_BOARD: Colours = Colours {
    flaps: Flaps::Black,
    behind_the_flaps: BEHIND_THE_BLACK_FLAPS,
    light_left_on_the_hinge: 0.38,
    light_left_in_a_gap: None,
    shade_of_a_turning_leaf: 1.0,
    words_on_the_frame: Look::BLACK_FLAPS.quiet,
    usual: Look::BLACK_FLAPS,
    picked: Look { likely: rgb(0x6A6A6D), unlit: rgb(0xD9D9D6), ..Look::WHITE_FLAPS },
    of_a_detail: Look::BLACK_FLAPS.on(rgb(0x333337)),
    alarm: Look::BLACK_FLAPS.as_an_alarm(),
    advice: Look { ink: SIGNAL, ..Look::BLACK_FLAPS },
    plate_of_a_setting: rgb(0x1D1D1F),
    quiet_words_of_a_setting: rgb(0xC9C9C6),
    edge_of_a_panel: rgb(0x3A3A3D),
    track_of_a_switch: rgb(0x2C2C2F),
    control_that_is_on: SIGNAL,
};

static WHITE_BOARD: Colours = Colours {
    flaps: Flaps::White,
    behind_the_flaps: BEHIND_THE_WHITE_FLAPS,
    light_left_on_the_hinge: 0.58,
    light_left_in_a_gap: Some(0.82),
    shade_of_a_turning_leaf: 0.4,
    words_on_the_frame: Look::WHITE_FLAPS.quiet,
    usual: Look::WHITE_FLAPS,
    picked: Look::BLACK_FLAPS,
    of_a_detail: Look::WHITE_FLAPS.on(rgb(0xE4E5E8)),
    alarm: Look::WHITE_FLAPS.as_an_alarm(),
    advice: Look { ink: SIGNAL_AS_A_WORD_ON_WHITE, ..Look::WHITE_FLAPS },
    plate_of_a_setting: NEARLY_WHITE,
    quiet_words_of_a_setting: Look::WHITE_FLAPS.quiet,
    edge_of_a_panel: rgb(0xA4A5A9),
    track_of_a_switch: rgb(0xC2C4C8),
    control_that_is_on: SIGNAL_AS_A_WORD_ON_WHITE,
};

impl Colours {
    pub fn of(flaps: Flaps) -> &'static Colours {
        match flaps {
            Flaps::Black => &BLACK_BOARD,
            Flaps::White => &WHITE_BOARD,
        }
    }

    fn by_mode(is_dark: bool) -> &'static Colours {
        Colours::of(if is_dark { Flaps::Black } else { Flaps::White })
    }

    pub fn on_screen(s: &State) -> &'static Colours {
        Colours::by_mode(s.appearance_on_screen().is_dark)
    }

    pub fn of_a_widget(widget: &Widget) -> &'static Colours {
        if widget.choice.see_through {
            Colours::by_mode(!widget.stands_on_a_light_wallpaper())
        } else {
            Colours::by_mode(widget.phone.appearance.is_dark)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::face::as_seen_on_the_lower_leaf;
    use super::*;

    #[test]
    fn every_word_is_readable_on_both_leaves_of_its_flap_and_on_the_frame() {
        const LEAST: f32 = 4.5;
        for colours in [&BLACK_BOARD, &WHITE_BOARD] {
            let Colours { usual, picked, of_a_detail, alarm, advice, .. } = colours;
            let looks = [usual, picked, of_a_detail, alarm, advice, &usual.on(of_a_detail.ground)];
            let on_flaps = looks.into_iter().flat_map(|look| {
                let leaves = [look.ground, as_seen_on_the_lower_leaf(look.ground)];
                leaves.into_iter().flat_map(|leaf| [(look.ink, leaf), (look.quiet, leaf)])
            });
            let on_the_frame = (colours.words_on_the_frame, colours.behind_the_flaps);
            for (ink, ground) in on_flaps.chain([on_the_frame]) {
                let contrast = ink.contrast(ground);
                assert!(contrast >= LEAST, "{:?}: {ink:?} on {ground:?} has {contrast}", colours.flaps);
            }
        }
    }

    #[test]
    fn the_temperature_is_lighter_or_darker_than_the_likely_range_around_it() {
        const LEAST: f32 = 1.35;
        for Colours { usual, picked, .. } in [&BLACK_BOARD, &WHITE_BOARD] {
            for look in [*usual, *picked] {
                let [unlit, likely, signal] = [Bar::Unlit, Bar::Likely, Bar::Signal].map(|bar| bar.paint(look));
                assert!(signal.contrast(likely) >= LEAST && likely.contrast(unlit) >= LEAST, "{look:?}");
            }
        }
    }
}
