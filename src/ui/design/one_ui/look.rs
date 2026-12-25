use crate::appearance::Appearance;
use crate::ui::app::State;
use crate::ui::design::grouped::{self, Card, Group, Letters, Pair, Shadow, Size, Sizes, times_the_letters};
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::parts::{SkyInks, family};
use rune::{Cx, Spring};

pub const TEMPERATURE: Size = Size::new(76.0, 84.0, 400.0);
pub const TITLE_OF_THE_PAGE: Size = Size::new(26.0, 34.0, 600.0);
pub const TITLE_IN_THE_BAR: Size = Size::new(20.0, 28.0, 600.0);
pub const VALUE: Size = Size::new(22.0, 30.0, 600.0);
pub const TITLE: Size = Size::new(17.0, 24.0, 600.0);
pub const BODY: Size = Size::new(15.0, 21.0, 400.0);
pub const SUB_HEADER: Size = Size::new(14.0, 20.0, 600.0);
pub const SMALL: Size = Size::new(12.0, 16.0, 400.0);

const SIZES: Sizes = Sizes { value: VALUE, title: TITLE, body: BODY, small: SMALL };

pub const TEXT_FROM_THE_EDGE: f32 = 24.0;
pub const MARGIN: f32 = 10.0;
pub const PADDING: f32 = TEXT_FROM_THE_EDGE - MARGIN;
pub const CORNER: f32 = 26.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Button {
    pub ground: Rgb,
    pub ink: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    pub page: Rgb,
    pub block: Rgb,
    pub ink: Rgb,
    pub quiet: Rgb,
    pub line: Rgb,
    pub track: Rgb,
    pub accent: Rgb,
    pub button: Button,
    pub card: Rgb,
    pub warning: Rgb,
    pub gold: Rgb,
}

const LIGHT: Colours = Colours {
    page: rgb(0xF6F6F8),
    block: WHITE,
    ink: rgb(0x17171A),
    quiet: rgb(0x65656B),
    line: rgb(0xE6E6EA),
    track: rgb(0xD7E6F8),
    accent: rgb(0x0072DE),
    button: Button { ground: rgb(0x0072DE), ink: WHITE },
    card: WHITE,
    warning: rgb(0xC62828),
    gold: rgb(0xB26A00),
};

const DARK: Colours = Colours {
    page: rgb(0x000000),
    block: rgb(0x1C1C1E),
    ink: rgb(0xFAFAFA),
    quiet: rgb(0xA6A6AC),
    line: rgb(0x343438),
    track: rgb(0x24384F),
    accent: rgb(0x3E91FF),
    button: Button { ground: rgb(0x3E91FF), ink: rgb(0x000000) },
    card: rgb(0x36363B),
    warning: rgb(0xFF8A80),
    gold: rgb(0xFFD27A),
};

impl Colours {
    pub fn of(appearance: &Appearance) -> Colours {
        if appearance.is_dark { DARK } else { LIGHT }
    }
}

#[derive(Clone, Copy)]
pub struct Look {
    pub colours: Colours,
    pub grouped: grouped::Look,
}

impl Look {
    pub fn new(s: &State, cx: &Cx<State>) -> Look {
        const WITHOUT_BOUNCING: f32 = 0.0;
        let colours = Colours::of(&s.appearance);
        let Colours { block, ink, quiet, accent, .. } = colours;
        let grouped = grouped::Look {
            letters: Letters { family: family::ONE_UI, times: times_the_letters(cx) },
            sizes: SIZES,
            width: cx.window_size().0,
            margin: MARGIN,
            padding: PADDING,
            inks: Pair { ground: block, ink, quiet },
            accent,
            track: colours.track,
            sky: SkyInks { cloud: quiet, rain: accent, gold: colours.gold },
            group: Group {
                gap: 0.0,
                corner_at_the_ends: CORNER,
                corner_inside: 0.0,
                corner_when_picked: 18.0,
                line_between: Some(colours.line),
            },
            card: Card {
                inks: Pair { ground: colours.card, ink, quiet },
                corner: CORNER,
                shadow: Shadow { down: 6.0, blur: 24.0, color: rgb(0).alpha(0.22) },
            },
            glide: Spring::new(0.35, WITHOUT_BOUNCING),
        };
        Look { colours, grouped }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_meet_samsungs_contrast() {
        const LEAST: f32 = 4.5;
        for colours in [LIGHT, DARK] {
            for ink in [colours.ink, colours.quiet] {
                for ground in [colours.page, colours.block, colours.card] {
                    assert!(ink.contrast(ground) >= LEAST, "{ink:?} on {ground:?}: {}", ink.contrast(ground));
                }
            }
            assert!([colours.accent, colours.warning].iter().all(|ink| ink.contrast(colours.block) >= LEAST));
            assert!(colours.button.ink.contrast(colours.button.ground) >= LEAST);
        }
    }
}
