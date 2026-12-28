use super::paper::{Inks, ON_CARBON_PAPER, ON_LIGHT_PAPER};
use super::signs::{
    LEVELS_OF_INK, PIXELS_OF_A_LARGE_SIGN, ROWS_OF_SIGNS, SIGNS_IN_A_ROW, Sign, every_large_sign, signs_by_their_ink,
};
use crate::map::look::{Edge, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::shader::Source;

struct FromAfar {
    land: Rgb,
    water: Rgb,
}

const LIGHT_PAPER_FROM_AFAR: FromAfar = FromAfar { land: rgb(0xEEEFED), water: rgb(0xE8F0E0) };
const CARBON_PAPER_FROM_AFAR: FromAfar = FromAfar { land: rgb(0x323762), water: rgb(0x192043) };
const HIGH_GROUND_ON_CARBON_PAPER: Rgb = rgb(0x28305D);

pub static LIGHT: Look = Look {
    lens: Lens { colors: &colors(&ON_LIGHT_PAPER, WHITE), ..LENS },
    ..look(&ON_LIGHT_PAPER, LIGHT_PAPER_FROM_AFAR, include_bytes!("../../../../assets/maps/ascii.webp"))
};

pub static DARK: Look = Look {
    lens: Lens { colors: &colors(&ON_CARBON_PAPER, HIGH_GROUND_ON_CARBON_PAPER), ..LENS },
    ..look(&ON_CARBON_PAPER, CARBON_PAPER_FROM_AFAR, include_bytes!("../../../../assets/maps/ascii-dark.webp"))
};

const fn look(inks: &Inks, FromAfar { land, water }: FromAfar, small_picture: &'static [u8]) -> Look {
    Look {
        is_light: !inks.is_dark,
        land,
        water,
        space_past_the_poles: inks.stripe,
        lettering: Lettering {
            ink: inks.black,
            around: inks.paper,
            font: family::LINE_PRINTER,
            times_the_size: 0.94,
            heaviest: 700.0,
            stands_out: StandsOut::OnAPlate { edge: Edge::None, corner: 0.0, padding: 2.0, is_lifted: false },
        },
        lens: LENS,
        small_picture,
    }
}

const fn colors(inks: &Inks, high_ground: Rgb) -> [(&'static str, Rgb); 7] {
    [
        ("PAPER", inks.paper),
        ("STRIPE", inks.stripe),
        ("HIGH_GROUND", high_ground),
        ("BLACK", inks.black),
        ("QUIET", inks.quiet),
        ("RED", inks.red),
        ("BLUE", inks.blue),
    ]
}

const LENS: Lens = Lens {
    source: &SOURCE,
    colors: &[],
    numbers: &[
        ("SIGNS_IN_A_ROW", SIGNS_IN_A_ROW as f32),
        ("ROWS_OF_SIGNS", ROWS_OF_SIGNS as f32),
        ("WIDTH_OF_A_SIGN", PIXELS_OF_A_LARGE_SIGN[0] as f32),
        ("HEIGHT_OF_A_SIGN", PIXELS_OF_A_LARGE_SIGN[1] as f32),
        ("LEVELS", LEVELS_OF_INK as f32),
    ],
    textures: Some(|| [every_large_sign(), signs_by_their_ink()]),
};

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN)
        .telling_apart(&[
            ("BLANK", Sign::BLANK.place()),
            ("WAVE", Sign::of('~').place()),
            ("DASH", Sign::of('-').place()),
            ("DOT", Sign::of('.').place()),
            ("PLUS", Sign::of('+').place()),
            ("HASH", Sign::of('#').place()),
            ("UPRIGHT", Sign::of('|').place()),
            ("RISING", Sign::of('/').place()),
            ("FALLING", Sign::of('\\').place()),
            ("QUOTE", Sign::of('"').place()),
            ("COMMA", Sign::of(',').place()),
            ("APOSTROPHE", Sign::of('\'').place()),
        ]);
