//! Forecast data in one shape, whichever source it came from.
//!
//! Units inside the app are always °C, km/h, mm, cm, hPa and km. `crate::units` turns them into
//! what the user picked, at the moment they are drawn.

pub mod met_norway;
pub mod nws;
pub mod open_meteo;
pub mod sun;

use crate::net::Error;
use crate::place::{Place, Zone};
use serde::{Deserialize, Serialize};

pub const HOUR: i64 = 3600;
/// How old a forecast gets before the app and the widgets want a newer one, in seconds.
pub const STALE: i64 = 2 * HOUR;

/// Where forecasts come from. Only one is used at a time.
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

    /// The page that explains the source and its licence.
    pub fn link(self) -> &'static str {
        match self {
            Source::OpenMeteo => "https://open-meteo.com/",
            Source::MetNorway => "https://api.met.no/",
            Source::Nws => "https://www.weather.gov/",
        }
    }

    /// Downloads a forecast. Blocks, so call it from a background task.
    pub fn fetch(self, place: &Place, open_meteo_server: &str) -> Result<Forecast, Error> {
        let forecast = match self {
            Source::OpenMeteo => open_meteo::fetch(place, open_meteo_server),
            Source::MetNorway => met_norway::fetch(place),
            Source::Nws => nws::fetch(place),
        }?;
        if forecast.hours.len() < 24 {
            return Err(Error::Bad("The forecast was too short".into()));
        }
        Ok(forecast)
    }
}

/// What the sky is doing in one hour.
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
    pub fn is_wet(self) -> bool {
        matches!(self, Sky::Drizzle | Sky::Rain | Sky::Ice | Sky::Snow | Sky::Thunder)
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

    /// Reads a WMO weather code, as Open-Meteo sends.
    fn from_wmo(code: i32) -> Sky {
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

/// One hour of forecast. A missing value means the source does not publish it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hour {
    /// Start of the hour, Unix seconds.
    pub time: i64,
    pub temp: f32,
    /// How far off `temp` may be, either way: eight times in ten it lands within this.
    pub margin: Option<f32>,
    pub feels: f32,
    pub sky: Sky,
    /// Chance of rain or snow, 0 to 1.
    pub chance: Option<f32>,
    /// Rain and melted snow together, mm.
    pub water: f32,
    /// Fresh snow, cm.
    pub snow: f32,
    pub wind: f32,
    pub gust: Option<f32>,
    /// Where the wind blows from, degrees clockwise from north.
    pub wind_from: f32,
    pub humidity: f32,
    pub dew: Option<f32>,
    pub uv: Option<f32>,
    /// Cloud cover, 0 to 1.
    pub cloud: Option<f32>,
    pub pressure: Option<f32>,
    pub visibility: Option<f32>,
}

impl Hour {
    /// How wet the hour looks, 0 to 1. Drives the water drawn beside the hours.
    pub fn wetness(&self) -> f32 {
        let chance = self.chance.unwrap_or(if self.water > 0.05 { 1.0 } else { 0.0 });
        if self.water < 0.05 && chance < 0.15 {
            return 0.0;
        }
        (chance * 0.5 + 0.5 * (1.0 - (-self.water / 1.5).exp())).clamp(0.0, 1.0)
    }

    /// Whether you would call this a wet hour.
    pub fn is_wet(&self) -> bool {
        self.water >= 0.1 && self.chance.is_none_or(|c| c >= 0.3)
    }

    /// The state part-way between two hours, `f` from 0 to 1.
    fn between(&self, next: &Hour, f: f32) -> Hour {
        let mix = |a: f32, b: f32| a + (b - a) * f;
        let maybe = |a: Option<f32>, b: Option<f32>| a.map(|a| mix(a, b.unwrap_or(a)));
        Hour {
            time: self.time + ((next.time - self.time) as f32 * f) as i64,
            temp: mix(self.temp, next.temp),
            margin: maybe(self.margin, next.margin),
            feels: mix(self.feels, next.feels),
            wind: mix(self.wind, next.wind),
            gust: maybe(self.gust, next.gust),
            humidity: mix(self.humidity, next.humidity),
            dew: maybe(self.dew, next.dew),
            uv: maybe(self.uv, next.uv),
            cloud: maybe(self.cloud, next.cloud),
            pressure: maybe(self.pressure, next.pressure),
            visibility: maybe(self.visibility, next.visibility),
            wind_from: self.wind_from + ((next.wind_from - self.wind_from + 540.0).rem_euclid(360.0) - 180.0) * f,
            ..self.clone()
        }
    }
}

/// An official warning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alert {
    pub title: String,
    pub text: String,
    pub advice: String,
    pub sender: String,
    /// Severe enough for Barry to stop joking.
    pub severe: bool,
}

/// How an air quality number should be read.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Air {
    European(f32),
    American(f32),
}

impl Air {
    pub fn word(self) -> &'static str {
        let (value, steps) = match self {
            Air::European(v) => (v, [20.0, 40.0, 60.0, 80.0]),
            Air::American(v) => (v, [50.0, 100.0, 150.0, 200.0]),
        };
        const WORDS: [&str; 5] = ["Good", "Fair", "Poor", "Bad", "Awful"];
        WORDS[steps.iter().take_while(|&&step| value > step).count()]
    }
}

/// Everything one source says about one place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forecast {
    pub source: Source,
    /// When it was downloaded, Unix seconds.
    pub fetched: i64,
    /// The source asks not to be asked again before this.
    pub expires: Option<i64>,
    /// One entry per hour with no gaps.
    pub hours: Vec<Hour>,
    /// Measured or modelled conditions at download time.
    pub current: Option<Hour>,
    /// Rain per quarter hour from the time in the first field, mm.
    pub soon: Option<(i64, Vec<f32>)>,
    pub air: Option<Air>,
    pub alerts: Vec<Alert>,
}

/// One local calendar day.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub start: i64,
    /// This day's part of `Forecast::hours`.
    pub hours: std::ops::Range<usize>,
    pub high: f32,
    pub low: f32,
    pub chance: Option<f32>,
    pub water: f32,
    pub snow: f32,
    pub wind: f32,
    pub wind_from: f32,
    pub sky: Sky,
}

impl Day {
    pub fn is_wet(&self) -> bool {
        self.water >= 0.5 && self.chance.is_none_or(|c| c >= 0.35)
    }
}

impl Forecast {
    /// When it is `age` seconds old and its source has something newer.
    pub fn due_at(&self, age: i64) -> i64 {
        (self.fetched + age).max(self.expires.unwrap_or(i64::MIN))
    }

    pub fn is_due(&self, now: i64, age: i64) -> bool {
        now >= self.due_at(age)
    }

    /// Conditions at `now`, between the two nearest hours.
    pub fn at(&self, now: i64) -> Hour {
        if let Some(current) = &self.current
            && (now - current.time).abs() < HOUR
        {
            return current.clone();
        }
        let next = self.hours.partition_point(|h| h.time <= now).clamp(1, self.hours.len() - 1);
        let (a, b) = (&self.hours[next - 1], &self.hours[next]);
        a.between(b, ((now - a.time) as f32 / (b.time - a.time) as f32).clamp(0.0, 1.0))
    }

    /// The 24 hours starting with the current one.
    pub fn next_day(&self, now: i64) -> std::ops::Range<usize> {
        let end = self.hours.len();
        let first = self.hours.partition_point(|h| h.time + HOUR <= now).min(end.saturating_sub(24));
        first..(first + 24).min(end)
    }

    /// Up to seven days from today. A day needs most of its hours to count, except today.
    pub fn days(&self, zone: &Zone, now: i64) -> Vec<Day> {
        let today = zone.midnight(now);
        let mut days: Vec<Day> = Vec::new();
        let mut from = self.hours.partition_point(|h| h.time < today);
        while from < self.hours.len() && days.len() < 7 {
            let start = zone.midnight(self.hours[from].time);
            let len = self.hours[from..].partition_point(|h| zone.midnight(h.time) == start);
            if days.is_empty() || len >= 18 {
                days.push(self.day(zone, start, from..from + len));
            }
            from += len;
        }
        days
    }

    fn day(&self, zone: &Zone, start: i64, range: std::ops::Range<usize>) -> Day {
        let hours = &self.hours[range.clone()];
        let max = |f: fn(&Hour) -> f32| hours.iter().map(f).fold(f32::MIN, f32::max);
        let windiest = hours.iter().max_by(|a, b| a.wind.total_cmp(&b.wind)).expect("a day has hours");
        let water: f32 = hours.iter().map(|h| h.water).sum();
        // The picture for the day: wet weather if there is enough of it, else the commonest
        // daytime sky.
        let wet = hours.iter().filter(|h| h.sky.is_wet() && h.is_wet());
        let sky = wet.max_by(|a, b| a.water.total_cmp(&b.water)).filter(|_| water >= 0.5).map(|h| h.sky);
        let sky = sky.unwrap_or_else(|| {
            let count = |sky| hours.iter().filter(|h| (8.0..20.0).contains(&zone.hour(h.time)) && h.sky == sky).count();
            [Sky::Partly, Sky::Clear, Sky::Cloudy, Sky::Fog].into_iter().max_by_key(|&s| count(s)).expect("not empty")
        });
        Day {
            start,
            high: max(|h| h.temp),
            low: hours.iter().map(|h| h.temp).fold(f32::MAX, f32::min),
            chance: hours.iter().filter_map(|h| h.chance).reduce(f32::max),
            water,
            snow: hours.iter().map(|h| h.snow).sum(),
            wind: windiest.wind,
            wind_from: windiest.wind_from,
            sky,
            hours: range,
        }
    }
}

/// What the air feels like when the source does not say: wind chill in the cold, the Australian
/// apparent temperature otherwise.
fn feels_like(temp: f32, humidity: f32, wind: f32) -> f32 {
    if temp <= 10.0 && wind > 4.8 {
        let w = wind.powf(0.16);
        return 13.12 + 0.6215 * temp - 11.37 * w + 0.3965 * temp * w;
    }
    let vapour = humidity / 100.0 * 6.105 * (17.27 * temp / (237.7 + temp)).exp();
    temp + 0.33 * vapour - 0.7 * (wind / 3.6) * 0.7 - 4.0
}

/// Fills a series with holes in it so there is exactly one entry per hour.
fn hourly(points: &[Hour]) -> Vec<Hour> {
    let mut out = Vec::new();
    for pair in points.windows(2) {
        let steps = ((pair[1].time - pair[0].time) / HOUR).max(1);
        out.extend(
            (0..steps)
                .map(|k| Hour { time: pair[0].time + k * HOUR, ..pair[0].between(&pair[1], k as f32 / steps as f32) }),
        );
    }
    out
}
