//! Places and their local time.

use crate::net::{self, Error};
use crate::packed::Packed;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

/// A place the user follows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    /// Region and country, to tell two towns with one name apart.
    pub area: String,
    /// Two-letter country code.
    pub country: String,
    pub lat: f64,
    pub lon: f64,
    /// Time zone name, such as `Europe/London`.
    pub zone: String,
    /// Follows the phone rather than staying put.
    #[serde(default)]
    pub here: bool,
}

impl Place {
    /// A short name for files and lists. Close enough places share a forecast.
    pub fn key(&self) -> String {
        format!("{:.2}_{:.2}", self.lat, self.lon)
    }

    pub fn zone(&self) -> Zone {
        Zone(TimeZone::get(&self.zone).unwrap_or(TimeZone::UTC))
    }
}

/// A place's time zone.
#[derive(Clone)]
pub struct Zone(TimeZone);

impl Zone {
    fn at(&self, time: i64) -> jiff::Zoned {
        jiff::Timestamp::from_second(time).unwrap_or_default().to_zoned(self.0.clone())
    }

    /// Local time of day in hours, such as 13.5.
    pub fn hour(&self, time: i64) -> f32 {
        let local = self.at(time);
        f32::from(local.hour()) + f32::from(local.minute()) / 60.0
    }

    /// The start of the local day that `time` falls in.
    pub fn midnight(&self, time: i64) -> i64 {
        self.at(time).start_of_day().map_or(time, |start| start.timestamp().as_second())
    }

    /// `Monday`, and so on.
    pub fn weekday(&self, time: i64) -> &'static str {
        const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        DAYS[self.at(time).weekday().to_monday_zero_offset() as usize]
    }

    /// Day and month, such as `15 Jan`.
    pub fn date(&self, time: i64) -> String {
        self.at(time).strftime("%-d %b").to_string()
    }
}

#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    results: Vec<Town>,
}

#[derive(Deserialize)]
struct Town {
    name: String,
    latitude: f64,
    longitude: f64,
    timezone: Option<String>,
    country: Option<String>,
    country_code: Option<String>,
    admin1: Option<String>,
    /// GeoNames' kind of place. Towns of every size start with `PPL`.
    feature_code: Option<String>,
}

/// Finds places by name with Open-Meteo's search. Blocks.
pub fn search(text: &str) -> Result<Vec<Place>, Error> {
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=20&language=en&format=json",
        net::escape(text.trim())
    );
    Ok(towns(net::get(&url)?.body))
}

fn towns(found: Found) -> Vec<Place> {
    let place = |t: Town| {
        Some(Place {
            area: [t.admin1, t.country].into_iter().flatten().collect::<Vec<_>>().join(", "),
            name: t.name,
            country: t.country_code.unwrap_or_default(),
            lat: t.latitude,
            lon: t.longitude,
            zone: t.timezone?,
            here: false,
        })
    };
    // The search also knows airports, parks and mountains. Those only help when no town matches.
    let is_town = |t: &Town| t.feature_code.as_deref().is_some_and(|code| code.starts_with("PPL"));
    let (towns, others): (Vec<Town>, Vec<Town>) = found.results.into_iter().partition(is_town);
    let best = if towns.is_empty() { others } else { towns };
    best.into_iter().filter_map(place).take(8).collect()
}

/// Names the town nearest to a location, from a list inside the app so the location is not sent
/// anywhere to be named. `tools/cities.py` explains the list.
pub fn nearest(lat: f64, lon: f64) -> Option<Place> {
    const LIST: &[u8] = include_bytes!("../assets/cities.bin");
    let mut lines = LIST.splitn(3, |&byte| byte == b'\n');
    let (zones, names) = (lines.next()?, lines.next()?);
    let mut towns = Packed(lines.next()?);
    let squeeze = lat.to_radians().cos();
    let (mut north, mut east, mut number) = (0, 0, 0);
    let (mut least, mut best) = (f64::MAX, None);
    while !towns.0.is_empty() {
        let (zone, country) = (towns.count(), [towns.byte(), towns.byte()]);
        for _ in 0..towns.count() {
            north += towns.step();
            east += towns.step();
            let (up, aside) = (f64::from(north) / 100.0 - lat, f64::from(east) / 100.0 - lon);
            let far = up.powi(2) + ((aside + 540.0).rem_euclid(360.0) - 180.0).powi(2) * squeeze.powi(2);
            if far < least {
                (least, best) = (far, Some((number, zone, country)));
            }
            number += 1;
        }
    }
    let (number, zone, country) = best?;
    let word = |line: &[u8], at: usize| {
        let word = line.split(|&byte| byte == b'\t').nth(at)?;
        Some(String::from_utf8_lossy(word).into_owned())
    };
    Some(Place {
        name: word(names, number)?,
        area: "Where you are".into(),
        country: String::from_utf8_lossy(&country).into_owned(),
        // Two decimals is about a kilometre: enough for weather, vague enough to share.
        lat: (lat * 100.0).round() / 100.0,
        lon: (lon * 100.0).round() / 100.0,
        zone: word(zones, zone as usize)?,
        here: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_location() {
        let place = nearest(55.861, -4.25).unwrap();
        assert_eq!((place.name.as_str(), place.zone.as_str()), ("Glasgow", "Europe/London"));
        // Across the date line.
        assert_eq!(nearest(-17.75, -179.9).unwrap().country, "FJ");
    }

    #[test]
    fn reads_search_results() {
        let found = towns(serde_json::from_str(include_str!("../tests/data/geo.json")).unwrap());
        assert_eq!(found[0].name, "Glasgow");
        assert_eq!(found[0].area, "Scotland, United Kingdom");
        assert!(towns(serde_json::from_str("{}").unwrap()).is_empty());
    }

    #[test]
    fn keeps_local_time() {
        let place = nearest(40.71, -74.0).unwrap();
        let time = "2026-12-22T03:30:00Z".parse::<jiff::Timestamp>().unwrap().as_second();
        assert_eq!(place.zone().hour(time), 22.5);
        assert_eq!(place.zone().weekday(time), "Monday");
        assert_eq!(place.zone().hour(place.zone().midnight(time)), 0.0);
    }
}
