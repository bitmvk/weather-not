//! The tropical storms of the world: where they were in the past week and where they are expected.

use crate::weather::HOUR;
use serde::Deserialize;
use std::sync::Arc;

/// Longer than this between two places, nobody knows where it was. Storms drop off the list while
/// they are weak.
const GAP: i64 = 18 * HOUR;
/// How long a storm stays on the map after it was last heard of.
const HOLD: i64 = 12 * HOUR;

/// Where a storm is at a time.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Fix {
    pub time: i64,
    pub lon: f64,
    pub lat: f64,
    /// The strongest, in m/s.
    pub wind: f32,
}

/// What a strong one is called, which depends on the ocean.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Called {
    Hurricane,
    Typhoon,
    #[serde(other)]
    Cyclone,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Storm {
    pub id: Arc<str>,
    pub name: String,
    #[serde(rename = "kind")]
    pub called: Called,
    /// Every six hours, in order of time.
    pub seen: Vec<Fix>,
    /// What ECMWF expects from there on.
    pub ahead: Vec<Fix>,
}

impl Storm {
    pub fn fixes(&self) -> impl Iterator<Item = &Fix> {
        self.seen.iter().chain(&self.ahead)
    }

    /// Where it is at a time, between two places if need be.
    pub fn at(&self, time: i64) -> Option<Fix> {
        let before = self.fixes().take_while(|fix| fix.time <= time).last()?;
        let Some(after) = self.fixes().find(|fix| fix.time > time) else {
            return (time - before.time <= HOLD).then_some(*before);
        };
        let span = after.time - before.time;
        if span > GAP {
            return (time == before.time).then_some(*before);
        }
        let part = (time - before.time) as f64 / span as f64;
        // The short way round the world.
        let east = (after.lon - before.lon + 540.0).rem_euclid(360.0) - 180.0;
        Some(Fix {
            time,
            lon: before.lon + east * part,
            lat: before.lat + (after.lat - before.lat) * part,
            wind: before.wind + (after.wind - before.wind) * part as f32,
        })
    }

    /// Where it is going, in degrees from north. None while it stands still.
    pub fn heading(&self, time: i64) -> Option<f32> {
        let here = self.at(time)?;
        let (from, to) = match self.at(time + 6 * HOUR).filter(|_| self.fixes().any(|fix| fix.time > time)) {
            Some(next) => (here, next),
            None => (self.at(time - 6 * HOUR)?, here),
        };
        let east = ((to.lon - from.lon + 540.0).rem_euclid(360.0) - 180.0) * from.lat.to_radians().cos();
        let north = to.lat - from.lat;
        (east.hypot(north) > 0.05).then(|| east.atan2(north).to_degrees() as f32)
    }

    /// What a storm with this wind is called, by the limits that all oceans share.
    pub fn title(&self, wind: f32) -> &'static str {
        match self.called {
            _ if wind < 17.5 => "Tropical depression",
            _ if wind < 33.0 => "Tropical storm",
            Called::Hurricane => "Hurricane",
            Called::Typhoon => "Typhoon",
            Called::Cyclone => "Cyclone",
        }
    }

    /// The parts of its way that are known, without the gaps.
    pub fn legs(&self) -> Vec<&[Fix]> {
        self.seen.chunk_by(|a, b| b.time - a.time <= GAP).collect()
    }
}

/// How far apart two places are, in km.
pub fn distance([a_lon, a_lat]: [f64; 2], [b_lon, b_lat]: [f64; 2]) -> f32 {
    let (a, b, turn) = (a_lat.to_radians(), b_lat.to_radians(), (b_lon - a_lon).to_radians());
    let half = ((b - a) / 2.0).sin().powi(2) + a.cos() * b.cos() * (turn / 2.0).sin().powi(2);
    (2.0 * 6371.0 * half.sqrt().min(1.0).asin()) as f32
}

/// Made-up storms, two of them close together.
#[cfg(debug_assertions)]
pub fn sample(now: i64) -> Vec<Storm> {
    let six = 6 * HOUR;
    let make = |id: &str, name: &str, called, [lon, lat]: [f64; 2], [east, north]: [f64; 2], peak: f32| {
        let fix = |k: i64| Fix {
            time: now.div_euclid(six) * six + k * six,
            lon: lon + east * k as f64 + 0.03 * (k * k) as f64,
            lat: lat + north * k as f64,
            wind: (peak - 1.1 * (k - 4).abs() as f32).max(10.0),
        };
        let (seen, ahead) = ((-18..=0).map(fix).collect(), (1..=20).map(fix).collect());
        Storm { id: id.into(), name: name.into(), called, seen, ahead }
    };
    vec![
        make("09L", "Amara", Called::Hurricane, [-14.0, 47.0], [0.7, 0.3], 41.0),
        make("08P", "Belu", Called::Cyclone, [62.0, -14.0], [-0.6, -0.5], 26.0),
        make("10P", "Cato", Called::Cyclone, [65.0, -15.0], [-0.5, -0.4], 20.0),
        make("30W", "Dune", Called::Typhoon, [131.0, 16.0], [-0.6, 0.4], 52.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storm(seen: &[(i64, f64)], ahead: &[(i64, f64)]) -> Storm {
        let fix = |&(hour, lon): &(i64, f64)| Fix { time: hour * HOUR, lon, lat: -10.0, wind: 20.0 };
        Storm {
            id: "08P".into(),
            name: "Eight".into(),
            called: Called::Cyclone,
            seen: seen.iter().map(fix).collect(),
            ahead: ahead.iter().map(fix).collect(),
        }
    }

    #[test]
    fn a_storm_moves_between_two_places() {
        let it = storm(&[(0, 178.0), (6, 179.0)], &[(12, -179.0)]);
        assert_eq!(it.at(3 * HOUR).unwrap().lon, 178.5);
        // Over the date line, and not the long way round.
        assert_eq!(it.at(9 * HOUR).unwrap().lon, 180.0);
        assert_eq!(it.heading(9 * HOUR), Some(90.0));
        assert!(it.at(-1).is_none() && it.at(24 * HOUR).is_some() && it.at(25 * HOUR).is_none());
    }

    #[test]
    fn nobody_knows_what_happened_in_a_gap() {
        let it = storm(&[(0, 10.0), (6, 11.0), (72, 15.0), (78, 16.0)], &[]);
        assert!(it.at(30 * HOUR).is_none() && it.at(75 * HOUR).is_some());
        assert_eq!(it.legs().iter().map(|leg| leg.len()).collect::<Vec<_>>(), [2, 2]);
    }

    #[test]
    fn storms_are_called_by_their_wind() {
        let it = storm(&[(0, 0.0)], &[]);
        assert_eq!([12.0, 20.0, 40.0].map(|w| it.title(w)), ["Tropical depression", "Tropical storm", "Cyclone"]);
        assert_eq!(serde_json::from_str::<Called>("\"willy-willy\"").unwrap(), Called::Cyclone);
    }

    #[test]
    fn distances_go_the_short_way() {
        assert!((distance([-0.13, 51.5], [2.35, 48.86]) - 344.0).abs() < 5.0);
        assert!(distance([179.0, 0.0], [-179.0, 0.0]) < 223.0);
    }
}
