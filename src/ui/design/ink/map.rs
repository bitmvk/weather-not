use super::look::INK;
use crate::map::look::{Edge, HOW_FACTS_ARE_WRITTEN, Lens, Lettering, Look, StandsOut};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::Source;

struct Inks {
    is_light: bool,
    paper: Rgb,
    wash: Rgb,
    ink: Rgb,
    space_past_the_poles: Rgb,
}

impl Inks {
    const fn named(&self) -> [(&'static str, Rgb); 3] {
        [("PAPER", self.paper), ("WASH", self.wash), ("INK", self.ink)]
    }
}

const INK_ON_PAPER: Inks =
    Inks { is_light: true, paper: rgb(0xF1EFE8), wash: rgb(0xB9C6CA), ink: INK, space_past_the_poles: INK };

const CHALK_ON_SLATE: Inks = Inks {
    is_light: false,
    paper: rgb(0x2B2E31),
    wash: rgb(0x161C22),
    ink: rgb(0xE6E1D4),
    space_past_the_poles: rgb(0x0B0E11),
};

pub static LIGHT: Look = Look {
    lens: Lens { source: &SOURCE, colors: &INK_ON_PAPER.named(), numbers: &[], textures: None },
    ..look(&INK_ON_PAPER, include_bytes!("../../../../assets/maps/ink.webp"))
};

pub static DARK: Look = Look {
    lens: Lens { source: &SOURCE, colors: &CHALK_ON_SLATE.named(), numbers: &[], textures: None },
    ..look(&CHALK_ON_SLATE, include_bytes!("../../../../assets/maps/ink-dark.webp"))
};

const fn look(inks: &Inks, small_picture: &'static [u8]) -> Look {
    Look {
        is_light: inks.is_light,
        land: inks.paper,
        water: inks.wash,
        space_past_the_poles: inks.space_past_the_poles,
        lettering: Lettering {
            ink: inks.ink,
            around: inks.paper,
            font: family::BOOK_IN_ITALICS,
            times_the_size: 1.14,
            heaviest: 500.0,
            stands_out: StandsOut::OnAPlate {
                edge: Edge::DrawnWithABrush(inks.ink),
                corner: 0.0,
                padding: 4.0,
                is_lifted: false,
            },
        },
        lens: Lens { source: &SOURCE, colors: &[], numbers: &[], textures: None },
        small_picture,
    }
}

static SOURCE: Source =
    Source::new(concat!(include_str!("../../map/lens.wgsl"), include_str!("map.wgsl")), &HOW_FACTS_ARE_WRITTEN);
