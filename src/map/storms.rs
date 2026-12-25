use super::scale::kmh;
use super::world::{Point, world};
use crate::angle::shortest_turn;
use crate::units::UnixSeconds;
use crate::weather::HOUR;
use serde::Deserialize;
use std::sync::Arc;

const LONGEST_GAP_BETWEEN_KNOWN_PLACES: i64 = 18 * HOUR;
const HOLD_AFTER_LAST_HEARD_OF: i64 = 12 * HOUR;
const HEADING_OVER: i64 = 6 * HOUR;
const DEGREES_OF_STANDING_STILL: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Fix {
    pub time: UnixSeconds,
    pub lon: f64,
    pub lat: f64,
    #[serde(rename = "wind")]
    pub metres_per_second: f32,
}

impl Fix {
    pub fn at(&self) -> Point {
        world(self.lon, self.lat)
    }

    pub fn kmh(&self) -> f32 {
        kmh(self.metres_per_second)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NameOfItsOcean {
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
    pub called: NameOfItsOcean,
    pub seen: Vec<Fix>,
    #[serde(rename = "ahead")]
    pub expected: Vec<Fix>,
}

impl Storm {
    pub fn fixes(&self) -> impl Iterator<Item = &Fix> {
        self.seen.iter().chain(&self.expected)
    }

    pub fn at(&self, time: UnixSeconds) -> Option<Fix> {
        let before = self.fixes().take_while(|fix| fix.time <= time).last()?;
        let Some(after) = self.fixes().find(|fix| fix.time > time) else {
            return (time - before.time <= HOLD_AFTER_LAST_HEARD_OF).then_some(*before);
        };
        let span = after.time - before.time;
        if span > LONGEST_GAP_BETWEEN_KNOWN_PLACES {
            return (time == before.time).then_some(*before);
        }
        let part = (time - before.time) as f64 / span as f64;
        Some(Fix {
            time,
            lon: before.lon + shortest_turn(after.lon - before.lon) * part,
            lat: before.lat + (after.lat - before.lat) * part,
            metres_per_second: before.metres_per_second
                + (after.metres_per_second - before.metres_per_second) * part as f32,
        })
    }

    pub fn heading_from_north(&self, time: UnixSeconds) -> Option<f32> {
        let here = self.at(time)?;
        let (from, to) = match self.at(time + HEADING_OVER).filter(|_| self.fixes().any(|fix| fix.time > time)) {
            Some(next) => (here, next),
            None => (self.at(time - HEADING_OVER)?, here),
        };
        let east = shortest_turn(to.lon - from.lon) * from.lat.to_radians().cos();
        let north = to.lat - from.lat;
        (east.hypot(north) > DEGREES_OF_STANDING_STILL).then(|| east.atan2(north).to_degrees() as f32)
    }

    pub fn title(&self, metres_per_second: f32) -> &'static str {
        match self.called {
            _ if metres_per_second < 17.5 => "Tropical depression",
            _ if metres_per_second < 33.0 => "Tropical storm",
            NameOfItsOcean::Hurricane => "Hurricane",
            NameOfItsOcean::Typhoon => "Typhoon",
            NameOfItsOcean::Cyclone => "Cyclone",
        }
    }

    pub fn legs_without_gaps(&self) -> impl Iterator<Item = &[Fix]> {
        self.seen.chunk_by(|a, b| b.time - a.time <= LONGEST_GAP_BETWEEN_KNOWN_PLACES)
    }
}

pub fn km_between([a_lon, a_lat]: [f64; 2], [b_lon, b_lat]: [f64; 2]) -> f32 {
    const KM_FROM_THE_MIDDLE_OF_THE_EARTH: f64 = 6371.0;
    let (a, b, turn) = (a_lat.to_radians(), b_lat.to_radians(), (b_lon - a_lon).to_radians());
    let haversine = ((b - a) / 2.0).sin().powi(2) + a.cos() * b.cos() * (turn / 2.0).sin().powi(2);
    (2.0 * KM_FROM_THE_MIDDLE_OF_THE_EARTH * haversine.sqrt().min(1.0).asin()) as f32
}

#[cfg(debug_assertions)]
impl Storm {
    pub fn samples(now: UnixSeconds) -> Vec<Storm> {
        const EVERY: i64 = 6 * HOUR;
        let make = |id: &str, name: &str, called, [lon, lat]: [f64; 2], [east, north]: [f64; 2], peak: f32| {
            let fix = |k: i64| Fix {
                time: now.div_euclid(EVERY) * EVERY + k * EVERY,
                lon: lon + east * k as f64 + 0.03 * (k * k) as f64,
                lat: lat + north * k as f64,
                metres_per_second: (peak - 1.1 * (k - 4).abs() as f32).max(10.0),
            };
            let (seen, expected) = ((-18..=0).map(fix).collect(), (1..=20).map(fix).collect());
            Storm { id: id.into(), name: name.into(), called, seen, expected }
        };
        let [belu, cato_close_to_belu] = [[62.0, -14.0], [65.0, -15.0]];
        vec![
            make("09L", "Amara", NameOfItsOcean::Hurricane, [-14.0, 47.0], [0.7, 0.3], 41.0),
            make("08P", "Belu", NameOfItsOcean::Cyclone, belu, [-0.6, -0.5], 26.0),
            make("10P", "Cato", NameOfItsOcean::Cyclone, cato_close_to_belu, [-0.5, -0.4], 20.0),
            make("30W", "Dune", NameOfItsOcean::Typhoon, [131.0, 16.0], [-0.6, 0.4], 52.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storm(seen: &[(i64, f64)], expected: &[(i64, f64)]) -> Storm {
        let fix = |&(hour, lon): &(i64, f64)| Fix { time: hour * HOUR, lon, lat: -10.0, metres_per_second: 20.0 };
        Storm {
            id: "08P".into(),
            name: "Eight".into(),
            called: NameOfItsOcean::Cyclone,
            seen: seen.iter().map(fix).collect(),
            expected: expected.iter().map(fix).collect(),
        }
    }

    #[test]
    fn a_storm_moves_between_two_places() {
        let it = storm(&[(0, 178.0), (6, 179.0)], &[(12, -179.0)]);
        assert_eq!(it.at(3 * HOUR).unwrap().lon, 178.5);
        assert_eq!(it.at(9 * HOUR).unwrap().lon, 180.0, "over the date line, and not the long way round");
        assert_eq!(it.heading_from_north(9 * HOUR), Some(90.0));
        assert!(it.at(-1).is_none() && it.at(24 * HOUR).is_some() && it.at(25 * HOUR).is_none());
    }

    #[test]
    fn nobody_knows_what_happened_in_a_gap() {
        let it = storm(&[(0, 10.0), (6, 11.0), (72, 15.0), (78, 16.0)], &[]);
        assert!(it.at(30 * HOUR).is_none() && it.at(75 * HOUR).is_some());
        assert_eq!(it.legs_without_gaps().map(|leg| leg.len()).collect::<Vec<_>>(), [2, 2]);
    }

    #[test]
    fn storms_are_called_by_their_wind() {
        let it = storm(&[(0, 0.0)], &[]);
        assert_eq!([12.0, 20.0, 40.0].map(|w| it.title(w)), ["Tropical depression", "Tropical storm", "Cyclone"]);
        assert_eq!(serde_json::from_str::<NameOfItsOcean>("\"willy-willy\"").unwrap(), NameOfItsOcean::Cyclone);
    }

    #[test]
    fn distances_go_the_short_way() {
        assert!((km_between([-0.13, 51.5], [2.35, 48.86]) - 344.0).abs() < 5.0);
        assert!(km_between([179.0, 0.0], [-179.0, 0.0]) < 223.0);
    }
}
