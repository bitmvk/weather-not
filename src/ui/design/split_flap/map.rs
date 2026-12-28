use super::BEHIND_THE_FLAPS;
use super::face::SIGNAL;
use crate::map::look::{Edge, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::Source;

const SEA: Rgb = rgb(0x1B1B1E);
const LAND: Rgb = rgb(0x66676C);

pub static LOOK: Look = Look {
    is_light: false,
    land: LAND,
    water: SEA,
    space_past_the_poles: BEHIND_THE_FLAPS,
    lettering: Lettering {
        ink: rgb(0xF4F4F2),
        around: BEHIND_THE_FLAPS,
        font: family::ONE_UI,
        times_the_size: 0.94,
        heaviest: 600.0,
        stands_out: StandsOut::OnAPlate { edge: Edge::Line(rgb(0x050505)), corner: 2.0, padding: 4.0, is_lifted: true },
    },
    lens: Lens {
        source: &SOURCE,
        colors: &[
            ("SEA", SEA),
            ("PLAIN_LAND", LAND),
            ("BORDER", rgb(0xE8E8E4)),
            ("RIVER", rgb(0x121214)),
            ("SHORE", rgb(0x232326)),
            ("CITY", rgb(0x3F4044)),
            ("PARK", rgb(0x35443B)),
            ("SIDE_STREET", rgb(0x8A8B90)),
            ("MAIN_STREET", rgb(0xD8D8D4)),
            ("SIGNAL", SIGNAL),
            ("BEHIND_THE_FLAPS", BEHIND_THE_FLAPS),
        ],
        numbers: &[],
        textures: None,
    },
    small_picture: include_bytes!("../../../../assets/maps/split-flap.webp"),
};

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
