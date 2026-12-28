use super::land::DEEPEST_ZOOM_THAT_COASTS_ARE_FINE_ENOUGH_FOR;
use super::look::{Lens, Lettering, Look, StandsOut};
use super::street::StreetColors;
use super::tiles::Source;
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE, rgb};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outlines {
    pub ink: Rgb,
    pub strength: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum ShownAs {
    ThroughALens(&'static Lens),
    Painted { coasts_and_borders: Outlines },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Night,
    Street(&'static StreetColors),
    Satellite,
    Designed(&'static Look),
}

const DARK_LAND: Rgb = rgb(0x2C4058);
pub const DARK_SEA: Rgb = rgb(0x17263A);

pub const LIGHT_LETTERS: Lettering = letters_with_a_shadow(WHITE, DARK_SEA);
const DARK_LETTERS: Lettering = letters_with_a_shadow(DARK_SEA, WHITE);

const fn letters_with_a_shadow(ink: Rgb, around: Rgb) -> Lettering {
    let (font, stands_out) = (family::PRINT, StandsOut::ByItsShadow);
    Lettering { ink, around, font, times_the_size: 1.0, heaviest: 900.0, stands_out }
}

const LEAST_ZOOM_WHERE_A_DESIGN_KNOWS_STREETS: f64 = 55_000.0;
pub const ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR: Range<f64> = 57_000.0..79_000.0;
pub const LEAST_ZOOM_WITH_THE_WATER_OF_THE_STREETS: f64 = ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR.end;
const DEEPEST_ZOOM_OF_STREETS: f64 = 2_000_000.0;
const DEEPEST_ZOOM_OF_PHOTOS: f64 = 1_000_000.0;

impl Style {
    pub fn source_of_tiles(self, zoom: f64) -> Option<Source> {
        match self {
            Style::Night => None,
            Style::Street(_) => Some(Source::Streets),
            Style::Satellite => Some(Source::Photos),
            Style::Designed(_) => (zoom >= self.least_zoom_with_tiles()).then_some(Source::Streets),
        }
    }

    pub fn least_zoom_with_tiles(self) -> f64 {
        match self {
            Style::Night | Style::Street(_) | Style::Satellite => 0.0,
            Style::Designed(_) => LEAST_ZOOM_WHERE_A_DESIGN_KNOWS_STREETS,
        }
    }

    pub fn deepest_zoom(self) -> f64 {
        match self {
            Style::Night => DEEPEST_ZOOM_THAT_COASTS_ARE_FINE_ENOUGH_FOR,
            Style::Street(_) | Style::Designed(_) => DEEPEST_ZOOM_OF_STREETS,
            Style::Satellite => DEEPEST_ZOOM_OF_PHOTOS,
        }
    }

    pub fn shown_as(self) -> ShownAs {
        let painted = |ink: Rgb, strength: f32| ShownAs::Painted { coasts_and_borders: Outlines { ink, strength } };
        match self {
            Style::Night => painted(rgb(0xBED7F0), 0.42),
            Style::Street(colors) => painted(colors.coasts_and_borders, 0.6),
            Style::Satellite => painted(rgb(0xFFFFFF), 0.5),
            Style::Designed(look) => ShownAs::ThroughALens(&look.lens),
        }
    }

    pub fn is_light(self) -> bool {
        match self {
            Style::Night | Style::Satellite => false,
            Style::Street(colors) => colors.is_light,
            Style::Designed(look) => look.is_light,
        }
    }

    pub fn land(self) -> Rgb {
        match self {
            Style::Night | Style::Satellite => DARK_LAND,
            Style::Street(colors) => colors.land,
            Style::Designed(look) => look.land,
        }
    }

    pub fn water(self) -> Rgb {
        match self {
            Style::Night | Style::Satellite => DARK_SEA,
            Style::Street(colors) => colors.water,
            Style::Designed(look) => look.water,
        }
    }

    pub fn space_past_the_poles(self) -> Rgb {
        match self {
            Style::Night => rgb(0x0E1826),
            Style::Street(colors) => colors.space_past_the_poles,
            Style::Satellite => rgb(0x080C14),
            Style::Designed(look) => look.space_past_the_poles,
        }
    }

    pub fn lettering(self) -> &'static Lettering {
        match self {
            Style::Designed(look) => &look.lettering,
            _ if self.is_light() => &DARK_LETTERS,
            _ => &LIGHT_LETTERS,
        }
    }

    pub fn dusk(self) -> Rgb {
        rgb(if self.is_light() { 0xC9641C } else { 0xFFD48A })
    }

    pub fn wind_streaks(self) -> Rgb {
        rgb(if self.is_light() { 0x24344A } else { 0xFFFFFF })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::street::{STREETS_BY_DAY, STREETS_BY_NIGHT};

    #[test]
    fn the_dark_map_asks_nobody_at_any_zoom() {
        for zoom in [360.0, 9_000.0, 60_000.0, 900_000.0, 2_000_000.0] {
            assert_eq!(Style::Night.source_of_tiles(zoom), None, "{zoom}");
        }
    }

    #[test]
    fn names_can_be_read_on_every_map_of_our_own() {
        for style in [Style::Night, Style::Street(&STREETS_BY_DAY), Style::Street(&STREETS_BY_NIGHT), Style::Satellite]
        {
            assert!(style.lettering().is_legible(), "{style:?}");
        }
    }
}
