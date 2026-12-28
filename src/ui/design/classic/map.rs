use crate::map::look::{HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::shader::Source;

struct Chalks {
    is_light: bool,
    sea: Rgb,
    paler_sea: Rgb,
    land: Rgb,
    paler_land: Rgb,
    lines: Rgb,
    green: Rgb,
    motorway: Rgb,
    built_up: Rgb,
    letters: Rgb,
    around_the_letters: Rgb,
    space_past_the_poles: Rgb,
}

impl Chalks {
    const fn named(&self) -> [(&'static str, Rgb); 8] {
        [
            ("SEA", self.sea),
            ("PALER_SEA", self.paler_sea),
            ("LAND_IN_CHALK", self.land),
            ("PALER_LAND", self.paler_land),
            ("CHALK", self.lines),
            ("GREEN_CHALK", self.green),
            ("MOTORWAY_CHALK", self.motorway),
            ("BUILT_UP_IN_CHALK", self.built_up),
        ]
    }
}

const ON_PAPER: Chalks = Chalks {
    is_light: true,
    sea: rgb(0xBFD9EA),
    paler_sea: rgb(0xDCEAF3),
    land: rgb(0xF6EFDD),
    paler_land: rgb(0xFDFAF1),
    lines: rgb(0x41607D),
    green: rgb(0x79B286),
    motorway: rgb(0xE0912A),
    built_up: rgb(0xC2AF96),
    letters: rgb(0x1B2F43),
    around_the_letters: WHITE,
    space_past_the_poles: rgb(0xA3C3D9),
};

const ON_A_BOARD: Chalks = Chalks {
    is_light: false,
    sea: rgb(0x2A435C),
    paler_sea: rgb(0x4B6986),
    land: rgb(0x47627A),
    paler_land: rgb(0x6E8AA2),
    lines: rgb(0xF2F6FA),
    green: rgb(0x9CC7A6),
    motorway: rgb(0xFFD98F),
    built_up: rgb(0x90A5B8),
    letters: WHITE,
    around_the_letters: rgb(0x0E1C2C),
    space_past_the_poles: rgb(0x1C3044),
};

pub static LIGHT: Look = Look {
    lens: Lens { source: &SOURCE, colors: &ON_PAPER.named(), numbers: &[], textures: None },
    ..look(&ON_PAPER, include_bytes!("../../../../assets/maps/classic.webp"))
};

pub static DARK: Look = Look {
    lens: Lens { source: &SOURCE, colors: &ON_A_BOARD.named(), numbers: &[], textures: None },
    ..look(&ON_A_BOARD, include_bytes!("../../../../assets/maps/classic-dark.webp"))
};

const fn look(chalks: &Chalks, small_picture: &'static [u8]) -> Look {
    Look {
        is_light: chalks.is_light,
        land: chalks.land,
        water: chalks.sea,
        space_past_the_poles: chalks.space_past_the_poles,
        lettering: Lettering {
            ink: chalks.letters,
            around: chalks.around_the_letters,
            font: family::BARRYS_NEATEST_HAND,
            times_the_size: 1.12,
            heaviest: 400.0,
            stands_out: StandsOut::ByItsOutline,
        },
        lens: Lens { source: &SOURCE, colors: &[], numbers: &[], textures: None },
        small_picture,
    }
}

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
