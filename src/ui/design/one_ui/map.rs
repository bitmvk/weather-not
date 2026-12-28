use crate::map::look::{HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::Source;

struct Tones {
    sea: Rgb,
    shallows: Rgb,
    land: Rgb,
    inland: Rgb,
    green: Rgb,
    road: Rgb,
    main_road: Rgb,
    line: Rgb,
}

impl Tones {
    const fn named(&self) -> [(&'static str, Rgb); 8] {
        [
            ("SEA", self.sea),
            ("SHALLOWS", self.shallows),
            ("PLAIN_LAND", self.land),
            ("INLAND", self.inland),
            ("GREENERY", self.green),
            ("ROAD", self.road),
            ("MAIN_ROAD", self.main_road),
            ("LINE", self.line),
        ]
    }
}

const LIGHT_TONES: Tones = Tones {
    sea: rgb(0xBCD6F2),
    shallows: rgb(0xD7E6F8),
    land: rgb(0xFCFCFD),
    inland: rgb(0xF0F1F4),
    green: rgb(0xDDEEDD),
    road: rgb(0xD9DCE3),
    main_road: rgb(0xB9C6DA),
    line: rgb(0x7D93B0),
};

const DARK_TONES: Tones = Tones {
    sea: rgb(0x050A11),
    shallows: rgb(0x10202F),
    land: rgb(0x2E2E33),
    inland: rgb(0x242428),
    green: rgb(0x23342B),
    road: rgb(0x45454C),
    main_road: rgb(0x5B6C85),
    line: rgb(0x8CA0BC),
};

pub static LIGHT: Look = Look {
    is_light: true,
    land: LIGHT_TONES.land,
    water: LIGHT_TONES.sea,
    space_past_the_poles: LIGHT_TONES.sea,
    lettering: lettering(rgb(0x17171A), rgb(0xFFFFFF)),
    lens: Lens { source: &SOURCE, colors: &LIGHT_TONES.named(), numbers: &[], textures: None },
    small_picture: include_bytes!("../../../../assets/maps/one-ui.webp"),
};

pub static DARK: Look = Look {
    is_light: false,
    land: DARK_TONES.land,
    water: DARK_TONES.sea,
    space_past_the_poles: DARK_TONES.sea,
    lettering: lettering(rgb(0xFAFAFA), rgb(0x000000)),
    lens: Lens { source: &SOURCE, colors: &DARK_TONES.named(), numbers: &[], textures: None },
    small_picture: include_bytes!("../../../../assets/maps/one-ui-dark.webp"),
};

const fn lettering(ink: Rgb, around: Rgb) -> Lettering {
    let (font, stands_out) = (family::ONE_UI, StandsOut::ByItsOutline);
    Lettering { ink, around, font, times_the_size: 0.98, heaviest: 700.0, stands_out }
}

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
