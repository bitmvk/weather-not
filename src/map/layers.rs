//! What is chosen for every map: its type and its own layers, and the layers that all maps share.

use super::Kind;
use serde::{Deserialize, Serialize};

/// What can be switched on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Only over the rain. On other maps they would hide the colours.
    Clouds,
    Labels,
    Temps,
    Night,
    Grid,
    Tropical,
}

impl Layer {
    pub fn name(self) -> &'static str {
        match self {
            Layer::Clouds => "Clouds",
            Layer::Labels => "Labels",
            Layer::Temps => "City temps",
            Layer::Night => "Night",
            Layer::Grid => "Grid",
            Layer::Tropical => "Tropical",
        }
    }

    /// Those that fit a map.
    pub fn of(map: Kind) -> &'static [Layer] {
        const ALL: [Layer; 6] =
            [Layer::Clouds, Layer::Labels, Layer::Temps, Layer::Night, Layer::Grid, Layer::Tropical];
        if map.map() == Kind::Rain { &ALL } else { &ALL[1..] }
    }
}

/// How the wind is drawn over a map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lines {
    #[default]
    Off,
    Moving,
    /// The same, but nothing moves.
    Still,
}

impl Lines {
    pub const ALL: [Lines; 3] = [Lines::Off, Lines::Moving, Lines::Still];

    pub fn name(self) -> &'static str {
        match self {
            Lines::Off => "Off",
            Lines::Moving => "Moving",
            Lines::Still => "Still",
        }
    }
}

/// Everything that is chosen, which is remembered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layers {
    pub labels: bool,
    pub temps: bool,
    pub night: bool,
    pub grid: bool,
    pub tropical: bool,
    pub clouds: bool,
    /// The wind over the rain, and over its own map.
    pub rain_lines: Lines,
    pub wind_lines: Lines,
    /// The types of the maps that have more than one.
    pub temp: Kind,
    pub wind: Kind,
    pub humidity: Kind,
}

impl Default for Layers {
    fn default() -> Layers {
        Layers {
            labels: true,
            temps: true,
            night: false,
            grid: false,
            tropical: true,
            clouds: false,
            rain_lines: Lines::Off,
            wind_lines: Lines::Moving,
            temp: Kind::Temperature,
            wind: Kind::Wind,
            humidity: Kind::Humidity,
        }
    }
}

impl Layers {
    pub fn has(mut self, layer: Layer) -> bool {
        *self.switch(layer)
    }

    pub fn switch(&mut self, layer: Layer) -> &mut bool {
        match layer {
            Layer::Clouds => &mut self.clouds,
            Layer::Labels => &mut self.labels,
            Layer::Temps => &mut self.temps,
            Layer::Night => &mut self.night,
            Layer::Grid => &mut self.grid,
            Layer::Tropical => &mut self.tropical,
        }
    }

    /// The wind over a map, if it can have any.
    pub fn lines(&mut self, map: Kind) -> Option<&mut Lines> {
        match map.map() {
            Kind::Rain => Some(&mut self.rain_lines),
            Kind::Wind => Some(&mut self.wind_lines),
            _ => None,
        }
    }

    pub fn lines_over(mut self, map: Kind) -> Lines {
        self.lines(map).map_or(Lines::Off, |lines| *lines)
    }

    /// The type that a map was last left on.
    pub fn type_of(self, map: Kind) -> Kind {
        match map.map() {
            Kind::Temperature => self.temp,
            Kind::Wind => self.wind,
            Kind::Humidity => self.humidity,
            only => only,
        }
    }

    pub fn keep_type(&mut self, kind: Kind) {
        match kind.map() {
            Kind::Temperature => self.temp = kind,
            Kind::Wind => self.wind = kind,
            Kind::Humidity => self.humidity = kind,
            _ => {}
        }
    }
}
