use super::{BLACK, BLUE, CYAN, GREEN, YELLOW};
use crate::map::look::{Edge, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::shader::Source;

pub static LOOK: Look = Look {
    is_light: false,
    land: BLACK_WITH_GREEN_POINTS_FROM_AFAR,
    water: BLACK,
    space_past_the_poles: BLACK,
    lettering: Lettering {
        ink: WHITE,
        around: BLACK,
        font: family::TELETEXT_NARROW,
        times_the_size: 1.12,
        heaviest: 400.0,
        stands_out: StandsOut::OnAPlate { edge: Edge::None, corner: 0.0, padding: 2.0, is_lifted: false },
    },
    lens: Lens {
        source: &SOURCE,
        colors: &[
            ("BLACK", BLACK),
            ("WHITE", WHITE),
            ("GREEN_BLOCK", GREEN),
            ("BLUE", BLUE),
            ("CYAN", CYAN),
            ("YELLOW", YELLOW),
        ],
        numbers: &[],
        textures: None,
    },
    small_picture: include_bytes!("../../../../assets/maps/teletext.webp"),
};

const BLACK_WITH_GREEN_POINTS_FROM_AFAR: Rgb = rgb(0x001B00);

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
