use super::look::INK;
use crate::map::look::{Edge, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::Source;

const PAPER: Rgb = rgb(0xF1EFE8);
const WASH: Rgb = rgb(0xB9C6CA);

pub static LOOK: Look = Look {
    is_light: true,
    land: PAPER,
    water: WASH,
    space_past_the_poles: INK,
    lettering: Lettering {
        ink: INK,
        around: PAPER,
        font: family::BOOK_IN_ITALICS,
        times_the_size: 1.14,
        heaviest: 500.0,
        stands_out: StandsOut::OnAPlate {
            edge: Edge::DrawnWithABrush(INK),
            corner: 0.0,
            padding: 4.0,
            is_lifted: false,
        },
    },
    lens: Lens {
        source: &SOURCE,
        colors: &[("PAPER", PAPER), ("WASH", WASH), ("INK", INK)],
        numbers: &[],
        textures: None,
    },
    small_picture: include_bytes!("../../../../assets/maps/ink.webp"),
};

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
