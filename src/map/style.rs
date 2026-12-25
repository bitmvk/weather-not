use super::land::DEEPEST_ZOOM_THAT_COASTS_ARE_FINE_ENOUGH_FOR;
use crate::ui::palette::{Rgb, rgb};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Style {
    #[default]
    Night,
    Street,
    Satellite,
}

pub struct Outlines {
    pub color: Rgb,
    pub strength: f32,
}

const DARK_LAND: Rgb = rgb(0x2C4058);
pub const DARK_SEA: Rgb = rgb(0x17263A);
const PAPER_LAND: Rgb = rgb(0xF4F1EA);
const PAPER_WATER: Rgb = rgb(0xA9CBE6);

impl Style {
    pub const ALL: [Style; 3] = [Style::Night, Style::Street, Style::Satellite];

    pub fn name(self) -> &'static str {
        match self {
            Style::Night => "Dark",
            Style::Street => "Map",
            Style::Satellite => "Satellite",
        }
    }

    pub fn credit_owed_on_the_map(self) -> Option<&'static str> {
        match self {
            Style::Night => None,
            Style::Street => Some("OpenFreeMap © OpenMapTiles, data from OpenStreetMap"),
            Style::Satellite => Some("VersaTiles, Copernicus Sentinel-2, NASA"),
        }
    }

    pub fn deepest_zoom(self) -> f64 {
        match self {
            Style::Night => DEEPEST_ZOOM_THAT_COASTS_ARE_FINE_ENOUGH_FOR,
            Style::Street => 2_000_000.0,
            Style::Satellite => 1_000_000.0,
        }
    }

    pub fn is_light(self) -> bool {
        self == Style::Street
    }

    pub fn land(self) -> Rgb {
        if self.is_light() { PAPER_LAND } else { DARK_LAND }
    }

    pub fn water(self) -> Rgb {
        if self.is_light() { PAPER_WATER } else { DARK_SEA }
    }

    pub fn space_past_the_poles(self) -> Rgb {
        match self {
            Style::Night => rgb(0x0E1826),
            Style::Street => rgb(0xD5DEE6),
            Style::Satellite => rgb(0x080C14),
        }
    }

    pub fn coasts_and_borders(self) -> Outlines {
        let (color, strength) = match self {
            Style::Night => (0xBED7F0, 0.42),
            Style::Street => (0x5D6B80, 0.6),
            Style::Satellite => (0xFFFFFF, 0.5),
        };
        Outlines { color: rgb(color), strength }
    }

    pub fn dusk(self) -> Rgb {
        rgb(if self.is_light() { 0xC9641C } else { 0xFFD48A })
    }

    pub fn wind_streaks(self) -> Rgb {
        rgb(if self.is_light() { 0x24344A } else { 0xFFFFFF })
    }
}
