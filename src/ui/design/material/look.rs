use crate::appearance::{Appearance, TonalPalette, Tone};
use crate::ui::app::State;
use crate::ui::design::grouped::{
    self, Card, Letters, LookOfTheHours, OnIts, Pair, Shadow, Size, Sizes, times_the_letters,
};
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::{SkyInks, family};
use crate::ui::theme::Group;
use rune::{Curve, Cx, Spring};

pub const DISPLAY: Size = Size::new(57.0, 64.0, 500.0);
pub const HEADLINE: Size = Size::new(36.0, 44.0, 500.0);
pub const SECTION: Size = Size::new(24.0, 32.0, 500.0);
pub const TITLE_LARGE: Size = Size::new(22.0, 28.0, 500.0);
pub const TITLE: Size = Size::new(16.0, 24.0, 700.0);
pub const BODY_LARGE: Size = Size::new(16.0, 24.0, 400.0);
pub const BODY: Size = Size::new(14.0, 20.0, 400.0);
pub const LABEL_LARGE: Size = Size::new(14.0, 20.0, 700.0);
pub const LABEL: Size = Size::new(12.0, 16.0, 500.0);

const SIZES: Sizes = Sizes { weight_of_a_name: 500.0, value: SECTION, title: TITLE, body: BODY, small: LABEL };

pub const MARGIN: f32 = 16.0;
const PADDING: f32 = 16.0;
pub const FULLY_ROUND: f32 = 100.0;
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
    pub sheet: Rgb,
    pub on_surface: Rgb,
    pub on_surface_variant: Rgb,
    pub outline_variant: Rgb,
    pub primary: OnIts,
    pub primary_container: OnIts,
    pub secondary_container: OnIts,
    pub tertiary_container: OnIts,
    pub error_container: OnIts,
    pub gold: Rgb,
}

impl Roles {
    pub fn of(appearance: &Appearance) -> Roles {
        let Appearance { is_dark, palettes: p } = appearance;
        let tone = |palette: &TonalPalette, light: Tone, dark: Tone| palette.at(if *is_dark { dark } else { light });
        let container = |palette| OnIts { ground: tone(palette, 90.0, 30.0), ink: tone(palette, 10.0, 90.0) };
        let either = |light: u32, dark: u32| rgb(if *is_dark { dark } else { light });
        Roles {
            page: tone(&p.neutral, 94.0, 12.0),
            item: tone(&p.neutral, 98.0, 24.0),
            sheet: tone(&p.neutral, 96.0, 10.0),
            on_surface: tone(&p.neutral, 10.0, 90.0),
            on_surface_variant: tone(&p.neutral_variant, 30.0, 80.0),
            outline_variant: tone(&p.neutral_variant, 80.0, 30.0),
            primary: OnIts { ground: tone(&p.primary, 40.0, 80.0), ink: tone(&p.primary, 100.0, 20.0) },
            primary_container: container(&p.primary),
            secondary_container: container(&p.secondary),
            tertiary_container: container(&p.tertiary),
            error_container: OnIts { ground: either(0xF9DEDC, 0x8C1D18), ink: either(0x410E0B, 0xF9DEDC) },
            gold: either(0x8A5A00, 0xFFD27A),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Look {
    pub roles: Roles,
    pub grouped: grouped::Look,
}

impl Look {
    pub fn new(s: &State, cx: &Cx<State>) -> Look {
        const DEFAULT_SPATIAL: [f32; 2] = [380.0, 0.8];
        let [stiffness, damping] = DEFAULT_SPATIAL;
        let critical = 2.0 * stiffness.sqrt();
        let roles = Roles::of(&s.appearance);
        let on_an_item = Pair { ground: roles.item, ink: roles.on_surface, quiet: roles.on_surface_variant };
        let words_on = |OnIts { ground, ink }| Pair { ground, ink, quiet: ink };
        let sky = SkyInks { cloud: roles.on_surface_variant, rain: roles.primary.ground, gold: roles.gold };
        let grouped = grouped::Look {
            letters: Letters { family: family::MATERIAL, times: times_the_letters(cx) },
            sizes: SIZES,
            width: cx.window_size().0,
            margin: MARGIN,
            padding: PADDING,
            inks: on_an_item,
            accent: roles.primary.ground,
            track: roles.secondary_container.ground,
            sky,
            group: SEGMENTED,
            hours: LookOfTheHours {
                now: words_on(roles.primary_container),
                sun: words_on(roles.tertiary_container),
                icon_of_the_sun: roles.tertiary_container.ink,
                corner_of_the_sun: Some(FULLY_ROUND),
                picked: roles.secondary_container.ground,
                around_the_picked: roles.page,
                corner_when_picked: 16.0,
                thickness_of_the_line: 8.0,
            },
            card: Card {
                inks: words_on(roles.secondary_container),
                corner: 28.0,
                shadow: Shadow { down: 3.0, blur: 8.0, color: rgb(0).alpha(0.3) },
            },
            glide: Curve::Spring(Spring::from_stiffness_damping(stiffness, damping * critical, 1.0)),
        };
        Look { roles, grouped }
    }
}
