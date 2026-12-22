//! The weather map: what lies under the weather, the weather itself, and painting both.

mod land;
mod layers;
pub mod paint;
pub mod storms;
mod street;
mod tiles;
mod weather;

pub use land::{Town, towns};
pub use layers::{FlowStyle, Layer, Layers};
pub use storms::Storm;
pub use tiles::{Tile, TileId, Tiles};
pub use weather::{By, Fields, Index, Moment, Part, PieceId, Pieces, fetch_pieces};

use serde::{Deserialize, Serialize};

/// A kind of weather that there are pictures of. All but the clouds colour a map of their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Rain,
    Clouds,
    Temperature,
    Wind,
    Humidity,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Rain, Kind::Clouds, Kind::Temperature, Kind::Wind, Kind::Humidity];
    /// The maps to choose from.
    pub const MAPS: [Kind; 4] = [Kind::Rain, Kind::Temperature, Kind::Wind, Kind::Humidity];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Rain => "Rain",
            Kind::Clouds => "Clouds",
            Kind::Temperature => "Temp",
            Kind::Wind => "Wind",
            Kind::Humidity => "Humidity",
        }
    }

    /// What the server calls it.
    fn listed_as(self) -> &'static str {
        match self {
            Kind::Rain => "rain",
            Kind::Clouds => "clouds",
            Kind::Temperature => "temperature",
            Kind::Wind => "wind",
            Kind::Humidity => "humidity",
        }
    }
}

/// What the weather is painted on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Style {
    /// Dark land and sea, built into the app.
    #[default]
    Night,
    /// Streets, parks and water, from OpenStreetMap.
    Street,
    /// Photos from space.
    Satellite,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::Night, Style::Street, Style::Satellite];

    pub fn name(self) -> &'static str {
        match self {
            Style::Night => "Dark",
            Style::Street => "Map",
            Style::Satellite => "Satellite",
        }
    }

    /// Who has to be named on the map itself.
    pub fn credit(self) -> Option<&'static str> {
        match self {
            Style::Night => None,
            Style::Street => Some("OpenFreeMap © OpenMapTiles, data from OpenStreetMap"),
            Style::Satellite => Some("VersaTiles, Copernicus Sentinel-2, NASA"),
        }
    }

    /// The deepest zoom, in points for the whole world.
    pub fn deepest(self) -> f64 {
        match self {
            Style::Night => 100_000.0,
            Style::Street => 2_000_000.0,
            Style::Satellite => 1_000_000.0,
        }
    }

    /// Dark words read on this one, and white ones on the others.
    pub fn is_light(self) -> bool {
        self == Style::Street
    }
}

/// Wind that fills the scale of a field, in m/s, and the hottest and coldest it can hold. These
/// are the scales of `tools/weather.py`.
const WIND: f32 = 60.0;
const HEAT: [f32; 2] = [-70.0, 60.0];
/// What is as good as dry, and what fills the scale, in mm an hour.
const RAIN: [f32; 2] = [0.025, 50.0];

/// Where an amount of rain is on its scale. Light rain gets as much of it as a downpour does.
fn rain_part(mm: f32) -> f32 {
    (mm.max(RAIN[0]) / RAIN[0]).ln() / (RAIN[1] / RAIN[0]).ln()
}

/// One kind of weather over the world or a part of it, as rows from north to south.
pub struct Field {
    width: usize,
    height: usize,
    /// Longitude and latitude of the first value, and degrees between two.
    west: f32,
    north: f32,
    step: f32,
    /// One set of values, or two for wind: to the east and to the north. Each fills its scale.
    planes: Vec<Vec<u8>>,
}

/// Which values a longitude or latitude lies between, and how much each counts. Four make a
/// smooth surface.
struct Blend {
    at: [usize; 4],
    weights: [f32; 4],
}

impl Blend {
    fn new(position: f32, index: impl Fn(isize) -> usize) -> Blend {
        let first = position.floor();
        let t = position - first;
        let (t2, t3) = (t * t, t * t * t);
        Blend {
            at: std::array::from_fn(|i| index(first as isize + i as isize - 1)),
            weights: [
                -0.5 * t3 + t2 - 0.5 * t,
                1.5 * t3 - 2.5 * t2 + 1.0,
                -1.5 * t3 + 2.0 * t2 + 0.5 * t,
                0.5 * t3 - 0.5 * t2,
            ],
        }
    }
}

impl Field {
    fn column(&self, lon: f32) -> Blend {
        let width = self.width as isize;
        let position = (lon - self.west).rem_euclid(360.0) / self.step;
        if self.width as f32 * self.step > 359.9 {
            Blend::new(position, |i| i.rem_euclid(width) as usize)
        } else {
            Blend::new(position, |i| i.clamp(0, width - 1) as usize)
        }
    }

    fn row(&self, lat: f32) -> Blend {
        let last = self.height as isize - 1;
        Blend::new((self.north - lat) / self.step, |i| i.clamp(0, last) as usize)
    }

    /// A value from 0 to 1 on its scale.
    fn at(&self, plane: usize, column: &Blend, row: &Blend) -> f32 {
        let values = &self.planes[plane];
        let mut sum = 0.0;
        for (y, across) in row.at.iter().zip(row.weights) {
            let line = &values[y * self.width..][..self.width];
            sum += across * (0..4).map(|i| f32::from(line[column.at[i]]) * column.weights[i]).sum::<f32>();
        }
        (sum / 255.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_blend_around_the_world() {
        // Longitude in steps of 90 degrees, so the last value meets the first.
        let field = Field {
            width: 4,
            height: 3,
            west: 0.0,
            north: 90.0,
            step: 90.0,
            planes: vec![vec![0, 0, 0, 0, 0, 100, 200, 100, 0, 0, 0, 0]],
        };
        let at = |lon, lat| field.at(0, &field.column(lon), &field.row(lat)) * 255.0;
        assert!((at(90.0, 0.0) - 100.0).abs() < 0.01);
        assert!((at(-180.0, 0.0) - 200.0).abs() < 0.01);
        assert!((at(-90.0, 0.0) - 100.0).abs() < 0.01);
        assert!((at(-45.0, 0.0) - at(45.0, 0.0)).abs() < 0.01);
        assert_eq!(at(10.0, 90.0), at(200.0, 90.0));
    }
}
