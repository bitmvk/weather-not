use super::colours::{BEHIND_THE_BLACK_FLAPS, SIGNAL};
use crate::map::look::{Edge, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::Source;

struct Flaps {
    is_light: bool,
    sea: Rgb,
    land: Rgb,
    border: Rgb,
    river: Rgb,
    shore: Rgb,
    city: Rgb,
    park: Rgb,
    side_street: Rgb,
    main_street: Rgb,
    signal: Rgb,
    behind: Rgb,
    letters: Rgb,
    around_the_letters: Rgb,
    edge_of_a_name: Rgb,
}

impl Flaps {
    const fn named(&self) -> [(&'static str, Rgb); 11] {
        [
            ("SEA", self.sea),
            ("PLAIN_LAND", self.land),
            ("BORDER", self.border),
            ("RIVER", self.river),
            ("SHORE", self.shore),
            ("CITY", self.city),
            ("PARK", self.park),
            ("SIDE_STREET", self.side_street),
            ("MAIN_STREET", self.main_street),
            ("SIGNAL", self.signal),
            ("BEHIND_THE_FLAPS", self.behind),
        ]
    }
}

const WHITE_FLAPS: Flaps = Flaps {
    is_light: true,
    sea: rgb(0xBFC3C8),
    land: rgb(0xF4F4F0),
    border: rgb(0x55565B),
    river: rgb(0xA9B4BE),
    shore: rgb(0xD9D9D5),
    city: rgb(0xECECE8),
    park: rgb(0xC6DAC8),
    side_street: rgb(0xB0B1B5),
    main_street: rgb(0x6A6B71),
    signal: SIGNAL,
    behind: rgb(0x85878C),
    letters: rgb(0x1B1B1E),
    around_the_letters: rgb(0xFAFAF7),
    edge_of_a_name: rgb(0xA4A5A9),
};

const BLACK_FLAPS: Flaps = Flaps {
    is_light: false,
    sea: rgb(0x1B1B1E),
    land: rgb(0x66676C),
    border: rgb(0xE8E8E4),
    river: rgb(0x121214),
    shore: rgb(0x232326),
    city: rgb(0x3F4044),
    park: rgb(0x35443B),
    side_street: rgb(0x8A8B90),
    main_street: rgb(0xD8D8D4),
    signal: SIGNAL,
    behind: BEHIND_THE_BLACK_FLAPS,
    letters: rgb(0xF4F4F2),
    around_the_letters: BEHIND_THE_BLACK_FLAPS,
    edge_of_a_name: rgb(0x050505),
};

pub static LIGHT: Look = Look {
    lens: Lens { source: &SOURCE, colors: &WHITE_FLAPS.named(), numbers: &[], textures: None },
    ..look(&WHITE_FLAPS, include_bytes!("../../../../assets/maps/split-flap.webp"))
};

pub static DARK: Look = Look {
    lens: Lens { source: &SOURCE, colors: &BLACK_FLAPS.named(), numbers: &[], textures: None },
    ..look(&BLACK_FLAPS, include_bytes!("../../../../assets/maps/split-flap-dark.webp"))
};

const fn look(flaps: &Flaps, small_picture: &'static [u8]) -> Look {
    Look {
        is_light: flaps.is_light,
        land: flaps.land,
        water: flaps.sea,
        space_past_the_poles: flaps.behind,
        lettering: Lettering {
            ink: flaps.letters,
            around: flaps.around_the_letters,
            font: family::ONE_UI,
            times_the_size: 0.94,
            heaviest: 600.0,
            stands_out: StandsOut::OnAPlate {
                edge: Edge::Line(flaps.edge_of_a_name),
                corner: 2.0,
                padding: 4.0,
                is_lifted: true,
            },
        },
        lens: Lens { source: &SOURCE, colors: &[], numbers: &[], textures: None },
        small_picture,
    }
}

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
