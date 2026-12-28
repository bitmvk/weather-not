use crate::map::look::{Edge, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::Source;

const DARKEST: Rgb = rgb(0x10263A);
const LIGHTEST: Rgb = rgb(0xF4EDCF);

pub static LOOK: Look = Look {
    is_light: false,
    land: rgb(0x3F6B70),
    water: rgb(0x142C41),
    space_past_the_poles: rgb(0x0A1826),
    lettering: Lettering {
        ink: LIGHTEST,
        around: DARKEST,
        font: family::PIXEL,
        times_the_size: 1.42,
        heaviest: 400.0,
        stands_out: StandsOut::OnAPlate { edge: Edge::None, corner: 0.0, padding: 3.0, is_lifted: false },
    },
    lens: Lens {
        source: &SOURCE,
        colors: &[
            ("FROM_DARK_TO_LIGHT_1", DARKEST),
            ("FROM_DARK_TO_LIGHT_2", rgb(0x2B5568)),
            ("FROM_DARK_TO_LIGHT_3", rgb(0x7FA58E)),
            ("FROM_DARK_TO_LIGHT_4", LIGHTEST),
        ],
        numbers: &[],
        textures: None,
    },
    small_picture: include_bytes!("../../../../assets/maps/pixel.webp"),
};

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
