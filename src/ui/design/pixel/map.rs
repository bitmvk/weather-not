use crate::map::look::{Edge, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::Source;

struct Tones {
    is_light: bool,
    sea: Rgb,
    land: Rgb,
    hills: Rgb,
    lines: Rgb,
    land_from_afar: Rgb,
    sea_from_afar: Rgb,
    space_past_the_poles: Rgb,
}

impl Tones {
    const fn named(&self) -> [(&'static str, Rgb); 4] {
        [
            ("FROM_THE_SEA_TO_THE_LINES_1", self.sea),
            ("FROM_THE_SEA_TO_THE_LINES_2", self.land),
            ("FROM_THE_SEA_TO_THE_LINES_3", self.hills),
            ("FROM_THE_SEA_TO_THE_LINES_4", self.lines),
        ]
    }
}

const DARK_ON_LIGHT: Tones = Tones {
    is_light: true,
    sea: rgb(0xF1F2DE),
    land: rgb(0xBFDCC4),
    hills: rgb(0x83B39B),
    lines: rgb(0x1D4152),
    land_from_afar: rgb(0xB2D2BA),
    sea_from_afar: rgb(0xE9EEDA),
    space_past_the_poles: rgb(0xCFD8C4),
};

const LIGHT_ON_DARK: Tones = Tones {
    is_light: false,
    sea: rgb(0x10263A),
    land: rgb(0x2B5568),
    hills: rgb(0x7FA58E),
    lines: rgb(0xF4EDCF),
    land_from_afar: rgb(0x3F6B70),
    sea_from_afar: rgb(0x142C41),
    space_past_the_poles: rgb(0x0A1826),
};

pub static LIGHT: Look = Look {
    lens: Lens { source: &SOURCE, colors: &DARK_ON_LIGHT.named(), numbers: &[], textures: None },
    ..look(&DARK_ON_LIGHT, include_bytes!("../../../../assets/maps/pixel.webp"))
};

pub static DARK: Look = Look {
    lens: Lens { source: &SOURCE, colors: &LIGHT_ON_DARK.named(), numbers: &[], textures: None },
    ..look(&LIGHT_ON_DARK, include_bytes!("../../../../assets/maps/pixel-dark.webp"))
};

const fn look(tones: &Tones, small_picture: &'static [u8]) -> Look {
    Look {
        is_light: tones.is_light,
        land: tones.land_from_afar,
        water: tones.sea_from_afar,
        space_past_the_poles: tones.space_past_the_poles,
        lettering: Lettering {
            ink: tones.lines,
            around: tones.sea,
            font: family::PIXEL,
            times_the_size: 1.42,
            heaviest: 400.0,
            stands_out: StandsOut::OnAPlate { edge: Edge::None, corner: 0.0, padding: 3.0, is_lifted: false },
        },
        lens: Lens { source: &SOURCE, colors: &[], numbers: &[], textures: None },
        small_picture,
    }
}

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
