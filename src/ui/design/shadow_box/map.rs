use super::look::{DARK as SHADOW, DARK_INK, LIGHT_INK};
use crate::map::look::{Edge, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::Source;

const SHEETS: usize = 5;
const FLOOR: usize = 0;
const LAND: usize = SHEETS - 1;

struct Papers {
    from_the_floor: [Rgb; SHEETS],
    moss: Rgb,
    groove: Rgb,
    deep_in_a_groove: Rgb,
    crease: Rgb,
    strength_of_a_shadow: f32,
    light_on_an_edge: f32,
    light_beside_a_crease: f32,
}

impl Papers {
    const fn colors(&self) -> [(&'static str, Rgb); 10] {
        let [first, second, third, fourth, fifth] = self.from_the_floor;
        [
            ("FROM_THE_FLOOR_1", first),
            ("FROM_THE_FLOOR_2", second),
            ("FROM_THE_FLOOR_3", third),
            ("FROM_THE_FLOOR_4", fourth),
            ("FROM_THE_FLOOR_5", fifth),
            ("MOSS", self.moss),
            ("GROOVE", self.groove),
            ("DEEP_IN_A_GROOVE", self.deep_in_a_groove),
            ("CREASE", self.crease),
            ("SHADOW", SHADOW),
        ]
    }

    const fn numbers(&self) -> [(&'static str, f32); 3] {
        [
            ("STRENGTH_OF_A_SHADOW", self.strength_of_a_shadow),
            ("LIGHT_ON_AN_EDGE", self.light_on_an_edge),
            ("LIGHT_BESIDE_A_CREASE", self.light_beside_a_crease),
        ]
    }
}

const LIGHT_PAPERS: Papers = Papers {
    from_the_floor: [rgb(0x7FA0B4), rgb(0x95B3C3), rgb(0xACC5D1), rgb(0xC4D6DC), rgb(0xF3EFE4)],
    moss: rgb(0xD2DDC2),
    groove: rgb(0xBFB8A6),
    deep_in_a_groove: rgb(0x8F8776),
    crease: rgb(0x6F6A5C),
    strength_of_a_shadow: 0.34,
    light_on_an_edge: 0.55,
    light_beside_a_crease: 0.7,
};

const DARK_PAPERS: Papers = Papers {
    from_the_floor: [rgb(0x0B1420), rgb(0x101C2B), rgb(0x172638), rgb(0x203347), rgb(0x3B5066)],
    moss: rgb(0x3D5E58),
    groove: rgb(0x16222F),
    deep_in_a_groove: rgb(0x0B121B),
    crease: rgb(0x0B121B),
    strength_of_a_shadow: 0.62,
    light_on_an_edge: 0.16,
    light_beside_a_crease: 0.14,
};

pub static LIGHT: Look = Look {
    is_light: true,
    land: LIGHT_PAPERS.from_the_floor[LAND],
    water: LIGHT_PAPERS.from_the_floor[1],
    space_past_the_poles: LIGHT_PAPERS.from_the_floor[FLOOR],
    lettering: lettering(DARK_INK, rgb(0xFBF9F2)),
    lens: Lens { source: &SOURCE, colors: &LIGHT_PAPERS.colors(), numbers: &LIGHT_PAPERS.numbers(), textures: None },
    small_picture: include_bytes!("../../../../assets/maps/shadow-box.webp"),
};

pub static DARK: Look = Look {
    is_light: false,
    land: DARK_PAPERS.from_the_floor[LAND],
    water: DARK_PAPERS.from_the_floor[1],
    space_past_the_poles: DARK_PAPERS.from_the_floor[FLOOR],
    lettering: lettering(LIGHT_INK, rgb(0x26374A)),
    lens: Lens { source: &SOURCE, colors: &DARK_PAPERS.colors(), numbers: &DARK_PAPERS.numbers(), textures: None },
    small_picture: include_bytes!("../../../../assets/maps/shadow-box-dark.webp"),
};

const fn lettering(ink: Rgb, around: Rgb) -> Lettering {
    let stands_out = StandsOut::OnAPlate { edge: Edge::None, corner: 1.0, padding: 5.0, is_lifted: true };
    Lettering { ink, around, font: family::NEWS, times_the_size: 1.12, heaviest: 500.0, stands_out }
}

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
