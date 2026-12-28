use super::{BLACK, BLUE, CYAN, GREEN, RED, YELLOW};
use crate::map::look::{Edge, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::shader::Source;

struct Blocks {
    is_light: bool,
    page: Rgb,
    lines: Rgb,
    green: Rgb,
    water: Rgb,
    side_street: Rgb,
    motorway: Rgb,
    page_with_green_points_from_afar: Rgb,
}

impl Blocks {
    const fn named(&self) -> [(&'static str, Rgb); 6] {
        [
            ("PAGE", self.page),
            ("LINES", self.lines),
            ("GREEN_BLOCK", self.green),
            ("WATER", self.water),
            ("SIDE_STREET", self.side_street),
            ("MOTORWAY", self.motorway),
        ]
    }
}

const ON_A_WHITE_PAGE: Blocks = Blocks {
    is_light: true,
    page: WHITE,
    lines: BLACK,
    green: rgb(0x00A000),
    water: CYAN,
    side_street: BLUE,
    motorway: RED,
    page_with_green_points_from_afar: rgb(0xDDF3DD),
};

const ON_A_BLACK_PAGE: Blocks = Blocks {
    is_light: false,
    page: BLACK,
    lines: WHITE,
    green: GREEN,
    water: BLUE,
    side_street: CYAN,
    motorway: YELLOW,
    page_with_green_points_from_afar: rgb(0x001B00),
};

pub static LIGHT: Look = Look {
    lens: Lens { source: &SOURCE, colors: &ON_A_WHITE_PAGE.named(), numbers: &[], textures: None },
    ..look(&ON_A_WHITE_PAGE, include_bytes!("../../../../assets/maps/teletext.webp"))
};

pub static DARK: Look = Look {
    lens: Lens { source: &SOURCE, colors: &ON_A_BLACK_PAGE.named(), numbers: &[], textures: None },
    ..look(&ON_A_BLACK_PAGE, include_bytes!("../../../../assets/maps/teletext-dark.webp"))
};

const fn look(blocks: &Blocks, small_picture: &'static [u8]) -> Look {
    Look {
        is_light: blocks.is_light,
        land: blocks.page_with_green_points_from_afar,
        water: blocks.page,
        space_past_the_poles: blocks.page,
        lettering: Lettering {
            ink: blocks.lines,
            around: blocks.page,
            font: family::TELETEXT_NARROW,
            times_the_size: 1.12,
            heaviest: 400.0,
            stands_out: StandsOut::OnAPlate { edge: Edge::None, corner: 0.0, padding: 2.0, is_lifted: false },
        },
        lens: Lens { source: &SOURCE, colors: &[], numbers: &[], textures: None },
        small_picture,
    }
}

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
