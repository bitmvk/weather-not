mod distance;
mod drawing;
mod earlier;
mod grid;
mod lettering;
mod smooth;
mod terrain;

pub use drawing::{Drawing, Paint, rises, stripe, width_of_a_line};
pub use earlier::EarlierDrawing;
pub use grid::{Cell, Grid};
pub use lettering::{Edge, Lettering, StandsOut};
pub use smooth::Smooth;
pub use terrain::{Terrain, part};

use crate::ui::palette::Rgb;

#[derive(Debug)]
pub struct Look {
    pub is_light: bool,
    pub land: Rgb,
    pub water: Rgb,
    pub space_past_the_poles: Rgb,
    pub lettering: Lettering,
    pub draw: fn(&Terrain) -> Drawing,
}

impl PartialEq for Look {
    fn eq(&self, other: &Look) -> bool {
        std::ptr::eq(self, other)
    }
}
