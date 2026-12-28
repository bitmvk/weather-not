mod distance;
mod facts;
mod lettering;
mod near;
mod smooth;
mod terrain;

pub use facts::{Facts, HOW_FACTS_ARE_WRITTEN, facts};
pub use lettering::{Edge, Lettering, StandsOut};
pub use near::PixelsToALine;
pub use smooth::Smooth;
pub use terrain::{Borders, Terrain, part};

use crate::map::Texels;
use crate::ui::palette::Rgb;
use crate::ui::shader::Source;

pub const FURTHEST_A_LOOK_SEES_IN_POINTS: f32 = 64.0;
pub const PIXELS_BETWEEN_PLACES_A_DRAWING_CAN_START_AT: usize = 16;

#[derive(Debug)]
pub struct Lens {
    pub source: &'static Source,
    pub colors: &'static [(&'static str, Rgb)],
    pub numbers: &'static [(&'static str, f32)],
    pub textures: Option<fn() -> [Texels; 2]>,
}

#[derive(Debug)]
pub struct Look {
    pub is_light: bool,
    pub land: Rgb,
    pub water: Rgb,
    pub space_past_the_poles: Rgb,
    pub lettering: Lettering,
    pub lens: Lens,
    pub small_picture: &'static [u8],
}

impl PartialEq for Look {
    fn eq(&self, other: &Look) -> bool {
        std::ptr::eq(self, other)
    }
}
