//! The weather map: global layers from official sources, and painting them.
//!
//! Every layer is downloaded for the whole world, so no server learns which part is being looked at.

mod gfs;
mod land;
pub mod paint;
mod satellite;

pub use land::{Town, towns};

use crate::net::Error;
use crate::weather::HOUR;

/// How far ahead the map goes.
const AHEAD: i64 = 5 * 24 * HOUR;
/// Between two times of the forecast.
const STEP: i64 = 3 * HOUR;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Layer {
    #[default]
    Rain,
    Clouds,
    Temperature,
    Wind,
}

impl Layer {
    pub const ALL: [Layer; 4] = [Layer::Rain, Layer::Clouds, Layer::Temperature, Layer::Wind];

    pub fn name(self) -> &'static str {
        match self {
            Layer::Rain => "Rain",
            Layer::Clouds => "Clouds",
            Layer::Temperature => "Temp",
            Layer::Wind => "Wind",
        }
    }

    /// The times it can be shown for: this hour, then every third hour of the next days. Clouds
    /// start with the hours that a satellite has already seen.
    pub fn times(self, now: i64) -> Vec<i64> {
        let hour = now.div_euclid(HOUR) * HOUR;
        let seen = (self == Layer::Clouds).then(|| {
            let last = satellite::newest(now);
            (0..6).rev().map(move |back| last - back * HOUR)
        });
        let next = (hour.div_euclid(STEP) + 1) * STEP;
        let ahead = (0..AHEAD / STEP).map(|k| next + k * STEP);
        seen.into_iter().flatten().chain([hour]).chain(ahead).collect()
    }

    /// The time to start with: now, or the last hour a satellite has seen.
    pub fn latest(self, now: i64) -> i64 {
        if self == Layer::Clouds { satellite::newest(now) } else { now.div_euclid(HOUR) * HOUR }
    }

    /// Whether what is shown for a time is a photo from space and not a forecast.
    pub fn is_seen(self, time: i64, now: i64) -> bool {
        self == Layer::Clouds && time <= satellite::newest(now)
    }

    /// Downloads one time. Blocks, so call it from a background task.
    pub fn fetch(self, time: i64, now: i64) -> Result<Field, Error> {
        if self.is_seen(time, now) { satellite::fetch(time) } else { gfs::fetch(self, time, now) }
    }
}

/// Wind that fills the scale of a field, in m/s, and the hottest and coldest it can hold.
const WIND: f32 = 60.0;
const HEAT: [f32; 2] = [-70.0, 60.0];
/// What is as good as dry, and what fills the scale, in mm an hour.
const RAIN: [f32; 2] = [0.025, 50.0];

/// Where an amount of rain is on its scale. Light rain gets as much of it as a downpour does.
fn rain_part(mm: f32) -> f32 {
    (mm.max(RAIN[0]) / RAIN[0]).ln() / (RAIN[1] / RAIN[0]).ln()
}

/// A layer's values over the whole world, as rows from north to south.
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
        Blend::new((lon - self.west).rem_euclid(360.0) / self.step, |i| i.rem_euclid(width) as usize)
    }

    fn row(&self, lat: f32) -> Blend {
        let last = self.height as isize - 1;
        Blend::new((self.north - lat) / self.step, |i| i.clamp(0, last) as usize)
    }

    /// A value from 0 to 1 on the layer's scale.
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

#[cfg(debug_assertions)]
impl Field {
    /// Made-up weather for screenshots: waves of it around the world.
    pub fn sample(layer: Layer) -> Field {
        let (width, height) = (360, 181);
        let wave = |x: usize, y: usize, phase: f32| {
            let (x, y) = (x as f32 * 6.0, y as f32 * 7.0);
            0.5 + 0.25 * ((x + y).to_radians() + phase).sin() + 0.25 * ((2.0 * x - y).to_radians()).cos()
        };
        let plane = |phase: f32| {
            let cells = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
            cells.map(|(x, y)| (wave(x, y, phase) * 255.0) as u8).collect()
        };
        let planes = if layer == Layer::Wind { vec![plane(0.0), plane(1.5)] } else { vec![plane(0.0)] };
        Field { width, height, west: 0.0, north: 90.0, step: 1.0, planes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 11:34 on a Tuesday, UTC.
    const NOW: i64 = 1_797_939_240;

    #[test]
    fn times_start_now_and_go_on_every_third_hour() {
        let times = Layer::Rain.times(NOW);
        assert_eq!(times[0], NOW / HOUR * HOUR);
        assert!(times.is_sorted() && times[1] > NOW && times[1] - times[0] <= STEP);
        assert!(times[1..].iter().all(|t| t % STEP == 0));
        assert_eq!(times.len(), 41);
        let clouds = Layer::Clouds.times(NOW);
        assert!(clouds.is_sorted());
        assert_eq!(clouds.iter().filter(|&&t| Layer::Clouds.is_seen(t, NOW)).count(), 6);
        assert_eq!(clouds[6..], times);
    }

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
