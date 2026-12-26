pub mod forecast;
pub mod met_norway;
pub mod moon;
pub mod nws;
pub mod open_meteo;
pub mod sun;

pub use forecast::{Day, Forecast, Hour, RainByQuarterHour};

use crate::net::Error;
use crate::place::Place;
use crate::units::{Celsius, KilometresPerHour, Percent, ZeroToOne};
use serde::{Deserialize, Serialize};

pub const MINUTE: i64 = 60;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;
pub const FORECAST_GETS_STALE_AFTER: i64 = 2 * HOUR;
pub const HOURS_IN_A_DAY: usize = 24;
const HUMIDITY_WHEN_UNKNOWN: Percent = 60.0;
const DAYS_ASKED_FOR: usize = 8;
const KMH_PER_METRE_PER_SECOND: f32 = 3.6;
const COORDINATE_DECIMALS_TOLD_TO_SOURCES: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    #[default]
    OpenMeteo,
    MetNorway,
    Nws,
}

impl Source {
    pub const ALL: [Source; 3] = [Source::OpenMeteo, Source::MetNorway, Source::Nws];

    pub fn name(self) -> &'static str {
        match self {
            Source::OpenMeteo => "Open-Meteo",
            Source::MetNorway => "MET Norway",
            Source::Nws => "US National Weather Service",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Source::OpenMeteo => "Works everywhere. Picks the best model for each place and has the most detail.",
            Source::MetNorway => {
                "Works everywhere, sharpest in the Nordics. Often gives rain in mm with no percentages."
            }
            Source::Nws => "United States only. The one source here with official warnings.",
        }
    }

    pub fn licence_page(self) -> &'static str {
        match self {
            Source::OpenMeteo => "https://open-meteo.com/",
            Source::MetNorway => "https://api.met.no/",
            Source::Nws => "https://www.weather.gov/",
        }
    }

    pub fn fetch_blocking(self, place: &Place, open_meteo_server: &str) -> Result<Forecast, Error> {
        match self {
            Source::OpenMeteo => open_meteo::fetch(place, open_meteo_server),
            Source::MetNorway => met_norway::fetch(place),
            Source::Nws => nws::fetch(place),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sky {
    #[default]
    Clear,
    Partly,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    Ice,
    Snow,
    Thunder,
}

impl Sky {
    const DRY: [Sky; 4] = [Sky::Partly, Sky::Clear, Sky::Cloudy, Sky::Fog];
    const WET: [Sky; 5] = [Sky::Drizzle, Sky::Rain, Sky::Ice, Sky::Snow, Sky::Thunder];

    pub fn is_wet(self) -> bool {
        Sky::WET.contains(&self)
    }

    pub fn name(self) -> &'static str {
        match self {
            Sky::Clear => "Clear",
            Sky::Partly => "Partly cloudy",
            Sky::Cloudy => "Cloudy",
            Sky::Fog => "Fog",
            Sky::Drizzle => "Drizzle",
            Sky::Rain => "Rain",
            Sky::Ice => "Freezing rain",
            Sky::Snow => "Snow",
            Sky::Thunder => "Thunderstorm",
        }
    }

    fn from_wmo_code(code: i32) -> Sky {
        match code {
            0 | 1 => Sky::Clear,
            2 => Sky::Partly,
            45 | 48 => Sky::Fog,
            51..=55 => Sky::Drizzle,
            56 | 57 | 66 | 67 => Sky::Ice,
            61..=65 | 80..=82 => Sky::Rain,
            71..=77 | 85 | 86 => Sky::Snow,
            95..=99 => Sky::Thunder,
            _ => Sky::Cloudy,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alert {
    pub title: String,
    pub text: String,
    pub advice: String,
    pub sender: String,
    pub severe: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Air {
    European(f32),
    American(f32),
}

impl Air {
    pub fn index(self) -> f32 {
        let (Air::European(index) | Air::American(index)) = self;
        index
    }

    pub fn share_of_the_worst(self) -> ZeroToOne {
        let worst = match self {
            Air::European(_) => 100.0,
            Air::American(_) => 300.0,
        };
        (self.index() / worst).min(1.0)
    }

    pub fn word(self) -> &'static str {
        let (index, limits) = match self {
            Air::European(v) => (v, [20.0, 40.0, 60.0, 80.0]),
            Air::American(v) => (v, [50.0, 100.0, 150.0, 200.0]),
        };
        const WORDS: [&str; 5] = ["Good", "Fair", "Poor", "Bad", "Awful"];
        WORDS[limits.iter().take_while(|&&limit| index > limit).count()]
    }
}

fn apparent_temperature(temp: Celsius, humidity: Percent, wind: KilometresPerHour) -> Celsius {
    if temp <= 10.0 && wind > 4.8 { wind_chill(temp, wind) } else { steadman_in_the_shade(temp, humidity, wind) }
}

fn wind_chill(temp: Celsius, wind: KilometresPerHour) -> Celsius {
    let w = wind.powf(0.16);
    13.12 + 0.6215 * temp - 11.37 * w + 0.3965 * temp * w
}

fn steadman_in_the_shade(temp: Celsius, humidity: Percent, wind: KilometresPerHour) -> Celsius {
    let vapour_pressure_hpa = humidity / 100.0 * 6.105 * (17.27 * temp / (237.7 + temp)).exp();
    temp + 0.33 * vapour_pressure_hpa - 0.7 * (wind / KMH_PER_METRE_PER_SECOND) - 4.0
}

fn one_for_every_hour(points: &[Hour]) -> Vec<Hour> {
    let mut hours = Vec::new();
    for pair in points.windows(2) {
        let [from, to] = pair else { unreachable!("windows(2) gives pairs") };
        let steps = ((to.time - from.time) / HOUR).max(1);
        let step = |k: i64| Hour { time: from.time + k * HOUR, ..from.between(to, k as f32 / steps as f32) };
        hours.extend((0..steps).map(step));
    }
    hours
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apparent_temperature_follows_the_australian_tables() {
        let felt = apparent_temperature(30.0, 50.0, 10.0 * KMH_PER_METRE_PER_SECOND);
        assert!((felt - 26.0).abs() < 0.1, "{felt}");
    }

    #[test]
    fn a_light_wind_or_a_mild_day_has_no_wind_chill() {
        assert_eq!(apparent_temperature(0.0, 80.0, 30.0), wind_chill(0.0, 30.0));
        assert!((wind_chill(0.0, 30.0) + 6.5).abs() < 0.1);
        assert_eq!(apparent_temperature(0.0, 80.0, 4.0), steadman_in_the_shade(0.0, 80.0, 4.0));
        assert_eq!(apparent_temperature(11.0, 80.0, 30.0), steadman_in_the_shade(11.0, 80.0, 30.0));
    }

    #[test]
    fn blocks_of_hours_are_filled_in_between() {
        let points = [(0, 0.0), (1, 1.0), (4, 7.0), (5, 8.0)];
        let points = points.map(|(hour, temp)| Hour { time: hour * HOUR, temp, ..Hour::default() });
        let hours: Vec<(i64, f32)> = one_for_every_hour(&points).iter().map(|h| (h.time / HOUR, h.temp)).collect();
        assert_eq!(hours, [(0, 0.0), (1, 1.0), (2, 3.0), (3, 5.0), (4, 7.0)]);
    }
}
