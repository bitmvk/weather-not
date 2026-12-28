use crate::appearance::Appearance;
use crate::ui::app::State;
use crate::ui::design::grouped::{self, Card, Climate, Letters, LookOfTheHours, OnIts, Pair, Shadow, Size, Sizes};
use crate::ui::design::times_the_letters;
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::parts::{SkyInks, family};
use crate::ui::sky;
use crate::ui::theme::Group;
use rune::{Curve, Cx, Easing};

pub const TEMPERATURE: Size = Size::new(72.0, 80.0, 400.0);
pub const TITLE_OF_THE_PAGE: Size = Size::new(22.0, 28.0, 700.0);
pub const TITLE_IN_THE_BAR: Size = Size::new(20.0, 28.0, 600.0);
pub const VALUE: Size = Size::new(24.0, 30.0, 600.0);
pub const TITLE: Size = Size::new(17.0, 24.0, 600.0);
pub const BODY: Size = Size::new(15.0, 21.0, 400.0);
pub const SUB_HEADER: Size = Size::new(14.0, 20.0, 600.0);
pub const SMALL: Size = Size::new(13.0, 18.0, 400.0);

const SIZES: Sizes = Sizes { weight_of_a_name: 600.0, title: TITLE, body: BODY, small: SMALL };

pub const TEXT_FROM_THE_EDGE: f32 = 24.0;
pub const MARGIN: f32 = 10.0;
pub const PADDING: f32 = TEXT_FROM_THE_EDGE - MARGIN;
pub const CORNER: f32 = 26.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    pub sky: [Rgb; 3],
    pub page: Rgb,
    pub block: Rgb,
    pub strength_of_a_block: f32,
    pub plain_block: Rgb,
    pub pill: Rgb,
    pub ink: Rgb,
    pub quiet: Rgb,
    pub line: Rgb,
    pub track: Rgb,
    pub accent: Rgb,
    pub rain_in_words: Rgb,
    pub button: OnIts,
    pub card: Rgb,
    pub warning: Rgb,
    pub ground_of_a_warning: Rgb,
    pub advisory: Rgb,
    pub picked: Rgb,
    pub gold: Rgb,
    pub icons: SkyInks,
}

const LIGHT_SKIES: Climate<3> = Climate {
    clear: [0x62B2F7, 0xA5D3FA, 0xD8ECFC],
    hot: [0xFBAA62, 0xFCC995, 0xFDE6CB],
    grey: [0x82AEDB, 0xABC9E6, 0xD3E3F1],
    fog: [0xA3BEC4, 0xC2D5D8, 0xDEE9EA],
    snow: [0xA3BAE8, 0xC4D3F2, 0xE2EAFA],
    storm: [0x9A9CCB, 0xB4B5DB, 0xD6D7EC],
    sun_on_the_horizon: [0xA79CE0, 0xF4B09A, 0xFCDCC0],
    night: [0x949EE6, 0xB3B9F0, 0xD6D8F8],
};

const DARK_SKIES: Climate<3> = Climate {
    clear: [0x0F55AD, 0x133B6E, 0x0F2747],
    hot: [0x93430F, 0x6B2E1C, 0x301712],
    grey: [0x25527C, 0x1E3D5C, 0x101F30],
    fog: [0x36555F, 0x294048, 0x17252A],
    snow: [0x344F90, 0x263869, 0x151F3C],
    storm: [0x3E3570, 0x2A2450, 0x131024],
    sun_on_the_horizon: [0x382A70, 0x562937, 0x2E1826],
    night: [0x0B1547, 0x121F5C, 0x0A1030],
};

const LIGHT: Colours = Colours {
    sky: [WHITE; 3],
    page: rgb(0xF6F6F8),
    block: WHITE,
    strength_of_a_block: 0.7,
    plain_block: WHITE,
    pill: WHITE,
    ink: rgb(0x17171A),
    quiet: rgb(0x2B2F38),
    line: rgb(0xE6E6EA),
    track: rgb(0xD7E6F8),
    accent: rgb(0x0072DE),
    rain_in_words: rgb(0x00438A),
    button: OnIts { ground: rgb(0x0072DE), ink: WHITE },
    card: WHITE,
    warning: rgb(0xA31212),
    ground_of_a_warning: rgb(0xFBDAD7),
    advisory: rgb(0x6B3D00),
    picked: rgb(0xE9E9EE),
    gold: rgb(0xA35C00),
    icons: SkyInks { cloud: rgb(0x4F6F94), rain: rgb(0x0068D0), gold: rgb(0x9E5600) },
};

const DARK: Colours = Colours {
    sky: [rgb(0); 3],
    page: rgb(0x000000),
    block: rgb(0x1C1C1E),
    strength_of_a_block: 0.5,
    plain_block: rgb(0x1C1C1E),
    pill: rgb(0x1C1C1E),
    ink: rgb(0xFAFAFA),
    quiet: rgb(0xDDE3EC),
    line: rgb(0x343438),
    track: rgb(0x24384F),
    accent: rgb(0x74B4FF),
    rain_in_words: rgb(0x9CCBFF),
    button: OnIts { ground: rgb(0x3E91FF), ink: rgb(0x000000) },
    card: rgb(0x36363B),
    warning: rgb(0xFFB4AB),
    ground_of_a_warning: rgb(0x5C1A18),
    advisory: rgb(0xFFCB80),
    picked: rgb(0x323236),
    gold: rgb(0xFFD27A),
    icons: SkyInks { cloud: rgb(0xDCE8F6), rain: rgb(0x8CCBFF), gold: rgb(0xFFD27A) },
};

impl Colours {
    pub fn of(appearance: &Appearance, sky: &sky::Look) -> Colours {
        let (skies, plain, white_in_a_block) =
            if appearance.is_dark { (&DARK_SKIES, DARK, 0.1) } else { (&LIGHT_SKIES, LIGHT, 0.72) };
        let sky @ [_, middle, foot] = skies.under(sky);
        let plain_block = middle.mix(WHITE, white_in_a_block);
        let block = if appearance.is_dark { foot.mix(rgb(0), 0.5) } else { middle.mix(WHITE, 0.6) };
        Colours {
            sky,
            page: foot,
            block,
            plain_block,
            pill: plain_block.mix(WHITE, 0.08),
            line: plain_block.mix(plain.ink, 0.12),
            card: plain_block.mix(WHITE, 0.06),
            picked: plain_block.mix(plain.accent, if appearance.is_dark { 0.22 } else { 0.16 }),
            ..plain
        }
    }

    pub fn group(&self) -> Group {
        Group {
            gap: 0.0,
            corner_at_the_ends: CORNER,
            corner_inside: 0.0,
            corner_when_picked: None,
            line_between: Some(self.line),
            padding: PADDING,
            words_around_it_are_further_in: PADDING,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Look {
    pub colours: Colours,
    pub grouped: grouped::Look,
}

impl Look {
    pub fn new(s: &State, cx: &Cx<State>, sky: &sky::Look) -> Look {
        const SECONDS: f32 = 0.4;
        let colours = Colours::of(&s.appearance_on_screen(), sky);
        let Colours { block, ink, quiet, accent, .. } = colours;
        let in_a_block = Pair { ground: block, ink, quiet };
        let grouped = grouped::Look {
            letters: Letters { family: family::ONE_UI, times: times_the_letters(cx) },
            sizes: SIZES,
            width: cx.window_size().0,
            margin: MARGIN,
            padding: PADDING,
            inks: in_a_block,
            accent,
            track: colours.track,
            sky: colours.icons,
            strength_of_a_ground: colours.strength_of_a_block,
            corner: CORNER,
            hours: LookOfTheHours {
                now: None,
                icon_of_the_sun: colours.gold,
                picked: colours.picked,
                corner_of_a_row: 18.0,
                thickness_of_the_line: 4.0,
            },
            card: Card {
                inks: Pair { ground: colours.card, ink, quiet },
                corner: CORNER,
                shadow: Shadow { down: 6.0, blur: 24.0, color: rgb(0).alpha(0.22) },
            },
            glide: Curve::tween(SECONDS, Easing::cubic(0.22, 0.25, 0.0, 1.0)),
        };
        Look { colours, grouped }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::PALETTES_BEFORE_ANDROID_12;
    use crate::barry::Scene;
    use crate::weather::sun::SunHeight;

    #[test]
    fn words_meet_samsungs_contrast_under_every_sky() {
        const LEAST: f32 = 4.5;
        const SKIES: [Scene; 7] =
            [Scene::Sunny, Scene::Hot, Scene::Cloudy, Scene::Rain, Scene::Fog, Scene::Snow, Scene::Storm];
        for is_dark in [false, true] {
            let appearance = Appearance { is_dark, palettes: PALETTES_BEFORE_ANDROID_12 };
            for (scene, degrees) in SKIES.into_iter().flat_map(|scene| (-20..50).step_by(2).map(move |d| (scene, d))) {
                let sun = SunHeight { degrees: degrees as f32, is_climbing: true };
                let colours = Colours::of(&appearance, &sky::Look::sample_under(scene, sun));
                let what = format!("{scene:?} {degrees} dark {is_dark}");
                let over_the_sky = colours.sky.map(|sky| sky.mix(colours.block, colours.strength_of_a_block));
                let read = |ink: Rgb, ground: Rgb, least: f32| {
                    assert!(ink.contrast(ground) >= least, "{what}: {ink:?} on {ground:?}: {}", ink.contrast(ground));
                };
                for ground in colours.sky.into_iter().chain(over_the_sky).chain([
                    colours.card,
                    colours.picked,
                    colours.pill,
                    colours.plain_block,
                ]) {
                    read(colours.ink, ground, LEAST);
                    read(colours.quiet, ground, LEAST);
                }
                for ground in over_the_sky {
                    for ink in [colours.warning, colours.advisory] {
                        read(ink, ground, LEAST);
                    }
                    for ink in [colours.accent, colours.icons.cloud, colours.icons.rain, colours.icons.gold] {
                        const LEAST_FOR_AN_ICON: f32 = 3.0;
                        read(ink, ground, LEAST_FOR_AN_ICON);
                    }
                }
                read(colours.warning, colours.ground_of_a_warning, LEAST);
                read(colours.ink, colours.ground_of_a_warning, LEAST);
                for ground in &colours.sky[1..] {
                    read(colours.rain_in_words, *ground, LEAST);
                }
                read(colours.button.ink, colours.button.ground, LEAST);
            }
        }
    }
}
