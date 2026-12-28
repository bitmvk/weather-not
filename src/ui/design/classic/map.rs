use crate::map::look::{HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::shader::Source;

const SEA: Rgb = rgb(0x2A435C);
const LAND: Rgb = rgb(0x47627A);

pub static LOOK: Look = Look {
    is_light: false,
    land: LAND,
    water: SEA,
    space_past_the_poles: rgb(0x1C3044),
    lettering: Lettering {
        ink: WHITE,
        around: rgb(0x0E1C2C),
        font: family::BARRYS_NEATEST_HAND,
        times_the_size: 1.12,
        heaviest: 400.0,
        stands_out: StandsOut::ByItsOutline,
    },
    lens: Lens {
        source: &SOURCE,
        colors: &[
            ("SEA", SEA),
            ("PALER_SEA", rgb(0x4B6986)),
            ("LAND_IN_CHALK", LAND),
            ("PALER_LAND", rgb(0x6E8AA2)),
            ("CHALK", rgb(0xF2F6FA)),
            ("GREEN_CHALK", rgb(0x9CC7A6)),
            ("YELLOW_CHALK", rgb(0xFFD98F)),
            ("BUILT_UP_IN_CHALK", rgb(0x90A5B8)),
        ],
        numbers: &[],
        textures: None,
    },
    small_picture: include_bytes!("../../../../assets/maps/classic.webp"),
};

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
