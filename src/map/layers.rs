//! What is chosen for the maps: the type of each, the weather over each, and the layers that all of
//! them share.

use super::Kind;
use serde::{Deserialize, Serialize};

/// What can lie over a map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Every map has its own choice of clouds and wind.
    Clouds,
    Wind,
    Tropical,
    Temps,
    Labels,
    Night,
    Grid,
}

impl Layer {
    pub const WEATHER: [Layer; 4] = [Layer::Clouds, Layer::Wind, Layer::Tropical, Layer::Temps];
    pub const MARKS: [Layer; 3] = [Layer::Labels, Layer::Night, Layer::Grid];

    pub fn name(self) -> &'static str {
        match self {
            Layer::Clouds => "Clouds",
            Layer::Wind => "Wind",
            Layer::Tropical => "Tropical",
            Layer::Temps => "City temps",
            Layer::Labels => "Labels",
            Layer::Night => "Night",
            Layer::Grid => "Grid",
        }
    }
}

/// How the wind is drawn over a map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lines {
    #[default]
    Off,
    /// The same as moving, but nothing moves.
    Still,
    Moving,
}

impl Lines {
    fn next(self) -> Lines {
        match self {
            Lines::Off => Lines::Still,
            Lines::Still => Lines::Moving,
            Lines::Moving => Lines::Off,
        }
    }
}

/// The weather over one map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Over {
    pub clouds: bool,
    pub lines: Lines,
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
    pub over_rain: Over,
    pub over_temp: Over,
    pub over_wind: Over,
    pub over_humidity: Over,
    /// The types of the maps that have more than one.
    pub temp: Kind,
    pub wind: Kind,
    pub humidity: Kind,
}

impl Default for Layers {
    fn default() -> Layers {
        let none = Over::default();
        Layers {
            labels: true,
            temps: true,
            night: false,
            grid: false,
            tropical: true,
            over_rain: none,
            over_temp: none,
            over_wind: Over { lines: Lines::Moving, ..none },
            over_humidity: none,
            temp: Kind::Temperature,
            wind: Kind::Wind,
            humidity: Kind::Humidity,
        }
    }
}

impl Layers {
    /// The weather over a map.
    pub fn over(mut self, map: Kind) -> Over {
        *self.over_mut(map)
    }

    fn over_mut(&mut self, map: Kind) -> &mut Over {
        match map.map() {
            Kind::Temperature => &mut self.over_temp,
            Kind::Wind => &mut self.over_wind,
            Kind::Humidity => &mut self.over_humidity,
            _ => &mut self.over_rain,
        }
    }

    pub fn has(self, layer: Layer, map: Kind) -> bool {
        match layer {
            Layer::Clouds => self.over(map).clouds,
            Layer::Wind => self.over(map).lines != Lines::Off,
            Layer::Tropical => self.tropical,
            Layer::Temps => self.temps,
            Layer::Labels => self.labels,
            Layer::Night => self.night,
            Layer::Grid => self.grid,
        }
    }

    /// Switches a layer on or off. The wind has a step in between.
    pub fn switch(&mut self, layer: Layer, map: Kind) {
        let switch = match layer {
            Layer::Wind => {
                let lines = &mut self.over_mut(map).lines;
                *lines = lines.next();
                return;
            }
            Layer::Clouds => &mut self.over_mut(map).clouds,
            Layer::Tropical => &mut self.tropical,
            Layer::Temps => &mut self.temps,
            Layer::Labels => &mut self.labels,
            Layer::Night => &mut self.night,
            Layer::Grid => &mut self.grid,
        };
        *switch = !*switch;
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
