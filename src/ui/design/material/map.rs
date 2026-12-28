use crate::map::look::{HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::Source;

struct Tones {
    deep_sea: Rgb,
    sea: Rgb,
    shallows: Rgb,
    land: Rgb,
    green: Rgb,
    built: Rgb,
    road: Rgb,
    main_road: Rgb,
    line: Rgb,
}

impl Tones {
    const fn named(&self) -> [(&'static str, Rgb); 9] {
        [
            ("DEEP_SEA", self.deep_sea),
            ("SEA", self.sea),
            ("SHALLOWS", self.shallows),
            ("PLAIN_LAND", self.land),
            ("GREENERY", self.green),
            ("BUILT", self.built),
            ("ROAD", self.road),
            ("MAIN_ROAD", self.main_road),
            ("LINE", self.line),
        ]
    }
}

const LIGHT_TONES: Tones = Tones {
    deep_sea: rgb(0xC4D9F8),
    sea: rgb(0xD2E3FB),
    shallows: rgb(0xE1ECFD),
    land: rgb(0xF8F6FF),
    green: rgb(0xD5E8D6),
    built: rgb(0xECE8F6),
    road: rgb(0xFFFFFF),
    main_road: rgb(0xC9BEF2),
    line: rgb(0x8E88A8),
};

const DARK_TONES: Tones = Tones {
    deep_sea: rgb(0x0A2338),
    sea: rgb(0x0F2D47),
    shallows: rgb(0x173A59),
    land: rgb(0x2F2E3B),
    green: rgb(0x2C4038),
    built: rgb(0x393748),
    road: rgb(0x55526A),
    main_road: rgb(0x8577C4),
    line: rgb(0x9A94B6),
};

pub static LIGHT: Look = Look {
    is_light: true,
    land: LIGHT_TONES.land,
    water: LIGHT_TONES.sea,
    space_past_the_poles: LIGHT_TONES.deep_sea,
    lettering: lettering(rgb(0x1D1B26), rgb(0xFFFFFF)),
    lens: Lens { source: &SOURCE, colors: &LIGHT_TONES.named(), numbers: &[], textures: None },
    small_picture: include_bytes!("../../../../assets/maps/material.webp"),
};

pub static DARK: Look = Look {
    is_light: false,
    land: DARK_TONES.land,
    water: DARK_TONES.sea,
    space_past_the_poles: DARK_TONES.deep_sea,
    lettering: lettering(rgb(0xECE6F5), rgb(0x14131C)),
    lens: Lens { source: &SOURCE, colors: &DARK_TONES.named(), numbers: &[], textures: None },
    small_picture: include_bytes!("../../../../assets/maps/material-dark.webp"),
};

const fn lettering(ink: Rgb, around: Rgb) -> Lettering {
    let (font, stands_out) = (family::MATERIAL, StandsOut::ByItsOutline);
    Lettering { ink, around, font, times_the_size: 1.04, heaviest: 700.0, stands_out }
}

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
