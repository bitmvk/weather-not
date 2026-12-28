mod distance;
mod drawing;
mod facts;
mod grid;
mod lettering;
mod smooth;
mod terrain;

pub use drawing::{Drawing, Paint, rises, stripe, width_of_a_line};
pub use facts::{HOW_FACTS_ARE_WRITTEN, facts};
pub use grid::{Cell, Grid};
pub use lettering::{Edge, Lettering, StandsOut};
pub use smooth::Smooth;
pub use terrain::{Terrain, part};

use crate::ui::palette::Rgb;
use crate::ui::shader::Source;

pub const FURTHEST_A_LOOK_SEES_IN_POINTS: f32 = 64.0;
pub const PIXELS_BETWEEN_PLACES_A_DRAWING_CAN_START_AT: usize = 16;

#[derive(Debug)]
pub struct Lens {
    pub source: Source,
    pub colors: &'static [Rgb],
}

#[derive(Debug)]
pub struct Look {
    pub is_light: bool,
    pub land: Rgb,
    pub water: Rgb,
    pub space_past_the_poles: Rgb,
    pub lettering: Lettering,
    pub draw: fn(&Terrain) -> Drawing,
    pub lens: Option<&'static Lens>,
}

impl PartialEq for Look {
    fn eq(&self, other: &Look) -> bool {
        std::ptr::eq(self, other)
    }
}
