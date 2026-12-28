use super::sky::Colours;
use crate::appearance::{Appearance, TonalPalette, Tone};
use crate::ui::app::State;
use crate::ui::design::grouped::{self, Card, Letters, LookOfTheHours, OnIts, Pair, Shadow, Size, Sizes};
use crate::ui::design::times_the_letters;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::{SkyInks, family};
use crate::ui::sky;
use crate::ui::theme::Group;
use rune::{Curve, Cx, Spring};

pub const DISPLAY: Size = Size::new(36.0, 44.0, 600.0);
pub const HEADLINE: Size = Size::new(28.0, 36.0, 700.0);
pub const SECTION: Size = Size::new(24.0, 32.0, 600.0);
pub const TITLE_LARGE: Size = Size::new(22.0, 28.0, 500.0);
pub const TITLE: Size = Size::new(16.0, 24.0, 700.0);
pub const BODY_LARGE: Size = Size::new(16.0, 24.0, 400.0);
pub const BODY: Size = Size::new(14.0, 20.0, 400.0);
pub const LABEL_LARGE: Size = Size::new(14.0, 20.0, 700.0);
pub const LABEL: Size = Size::new(12.0, 16.0, 500.0);

const SIZES: Sizes = Sizes { weight_of_a_name: 500.0, title: TITLE, body: BODY_LARGE, small: LABEL };

pub const MARGIN: f32 = 16.0;
pub const PADDING: f32 = 16.0;
pub const SEGMENTED: Group = Group {
    gap: 2.0,
    corner_at_the_ends: 16.0,
    corner_inside: 4.0,
    corner_when_picked: Some(16.0),
    line_between: None,
    padding: 16.0,
    words_around_it_are_further_in: 0.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roles {
    pub page: Rgb,
    pub item: Rgb,
    pub card: Rgb,
    pub sheet: Rgb,
    pub on_surface: Rgb,
    pub on_surface_variant: Rgb,
    pub outline_variant: Rgb,
    pub outline: Rgb,
    pub primary: OnIts,
    pub primary_container: OnIts,
    pub secondary_container: OnIts,
    pub tertiary_container: OnIts,
    pub sun_container: OnIts,
    pub barry: OnIts,
    pub warning: OnIts,
    pub gold: Rgb,
    pub icons: SkyInks,
}

impl Roles {
    pub fn card(&self) -> OnIts {
        OnIts { ground: self.card, ink: self.on_surface }
    }

    pub fn of(appearance: &Appearance, sky: &sky::Look) -> Roles {
        const TINT_OF_AN_ITEM: f32 = 0.4;
        let Colours { top, foot, shape, .. } = Colours::of(appearance, sky);
        let Appearance { is_dark, palettes: p } = appearance;
        let tone = |palette: &TonalPalette, light: Tone, dark: Tone| palette.at(if *is_dark { dark } else { light });
        let with_the_weather = |color: Rgb| color.with_its_hue_nearer_to(shape);
        let container = |palette| OnIts {
            ground: with_the_weather(tone(palette, 90.0, 30.0)),
            ink: with_the_weather(tone(palette, 10.0, 90.0)),
        };
        let either = |light: u32, dark: u32| rgb(if *is_dark { dark } else { light });
        Roles {
            page: foot,
            item: tone(&p.neutral, 99.0, 22.0).mix(top, if *is_dark { TINT_OF_AN_ITEM } else { TINT_OF_AN_ITEM / 3.0 }),
            card: tone(&p.neutral, 99.0, 14.0).mix(foot, if *is_dark { 0.3 } else { 0.06 }),
            sheet: foot.mix(tone(&p.neutral, 98.0, 6.0), 0.4),
            on_surface: tone(&p.neutral, 10.0, 90.0),
            on_surface_variant: tone(&p.neutral_variant, 20.0, 90.0),
            outline_variant: tone(&p.neutral_variant, 80.0, 30.0),
            outline: tone(&p.neutral_variant, 70.0, 45.0),
            primary: OnIts {
                ground: with_the_weather(tone(&p.primary, 40.0, 80.0)),
                ink: with_the_weather(tone(&p.primary, 100.0, 20.0)),
            },
            primary_container: container(&p.primary),
            secondary_container: container(&p.secondary),
            tertiary_container: container(&p.tertiary),
            sun_container: OnIts { ground: either(0xFFE08A, 0x574400), ink: either(0x2E2200, 0xFFE08A) },
            barry: OnIts {
                ground: with_the_weather(tone(&p.primary, 80.0, 30.0)),
                ink: with_the_weather(tone(&p.primary, 10.0, 90.0)),
            },
            warning: OnIts { ground: either(0xA8201A, 0x8C1D18), ink: either(0xFFFFFF, 0xF9DEDC) },
            gold: either(0x8A5A00, 0xFFD27A),
            icons: SkyInks {
                cloud: either(0x4F6F94, 0xA9C4E4),
                rain: either(0x0061C9, 0x7FC0FF),
                gold: either(0xB26200, 0xFFD27A),
            },
        }
    }
}

#[derive(Clone, Copy)]
pub struct Look {
    pub roles: Roles,
    pub sky: Colours,
    pub grouped: grouped::Look,
}

impl Look {
    pub fn new(s: &State, cx: &Cx<State>, sky: &sky::Look) -> Look {
        const DEFAULT_SPATIAL: [f32; 2] = [380.0, 0.8];
        let [stiffness, damping] = DEFAULT_SPATIAL;
        let critical = 2.0 * stiffness.sqrt();
        let roles = Roles::of(&s.appearance_on_screen(), sky);
        let colours = Colours::of(&s.appearance_on_screen(), sky);
        let on_a_card = Pair { ground: roles.card, ink: roles.on_surface, quiet: roles.on_surface_variant };
        let words_on = |OnIts { ground, ink }| Pair { ground, ink, quiet: ink };
        let grouped = grouped::Look {
            letters: Letters { family: family::MATERIAL, times: times_the_letters(cx) },
            sizes: SIZES,
            width: cx.window_size().0,
            margin: MARGIN,
            padding: PADDING,
            inks: on_a_card,
            accent: roles.primary.ground,
            track: roles.card.mix(roles.primary.ground, 0.38),
            sky: roles.icons,
            strength_of_a_ground: 1.0,
            corner: 28.0,
            hours: LookOfTheHours {
                now: Some(roles.secondary_container),
                icon_of_the_sun: roles.gold,
                picked: roles.primary_container.ground,
                corner_of_a_row: 22.0,
                thickness_of_the_line: 6.0,
            },
            card: Card {
                inks: words_on(roles.secondary_container),
                corner: 28.0,
                shadow: Shadow { down: 3.0, blur: 8.0, color: rgb(0).alpha(0.3) },
            },
            glide: Curve::Spring(Spring::from_stiffness_damping(stiffness, damping * critical, 1.0)),
        };
        Look { roles, sky: colours, grouped }
    }
}
