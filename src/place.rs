use crate::angle::shortest_turn;
use crate::net::{self, Error};
use crate::packed::Packed;
use crate::units::UnixSeconds;
use crate::weather::sun::{self, Daylight, Sun, SunHeight};
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

const MOST_SEARCH_RESULTS: usize = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub area: String,
    #[serde(rename = "country")]
    pub country_code: String,
    pub lat: f64,
    pub lon: f64,
    #[serde(rename = "zone")]
    pub zone_name: String,
    #[serde(default, rename = "here")]
    pub follows_the_phone: bool,
}

impl Place {
    pub fn key(&self) -> String {
        format!("{:.2}_{:.2}", self.lat, self.lon)
    }

    pub fn zone(&self) -> Zone {
        Zone(TimeZone::get(&self.zone_name).unwrap_or(TimeZone::UTC))
    }

    pub fn kilometres_to(&self, lat: f64, lon: f64) -> f64 {
        const FROM_THE_MIDDLE_OF_THE_EARTH: f64 = 6371.0;
        let (here, there, turn) = (self.lat.to_radians(), lat.to_radians(), (lon - self.lon).to_radians());
        let haversine = ((there - here) / 2.0).sin().powi(2) + here.cos() * there.cos() * (turn / 2.0).sin().powi(2);
        2.0 * FROM_THE_MIDDLE_OF_THE_EARTH * haversine.sqrt().min(1.0).asin()
    }

    pub fn sun_at(&self, time: UnixSeconds) -> SunHeight {
        Sun::at(time).height_over(self.lat, self.lon)
    }

    pub fn daylight(&self, local_midnight: UnixSeconds) -> Daylight {
        sun::daylight(self.lat, self.lon, local_midnight)
    }
}

#[derive(Clone)]
pub struct Zone(TimeZone);

#[cfg(test)]
impl From<TimeZone> for Zone {
    fn from(zone: TimeZone) -> Zone {
        Zone(zone)
    }
}

impl Zone {
    fn at(&self, time: UnixSeconds) -> jiff::Zoned {
        jiff::Timestamp::from_second(time).unwrap_or_default().to_zoned(self.0.clone())
    }

    pub fn hour(&self, time: UnixSeconds) -> f32 {
        let local = self.at(time);
        f32::from(local.hour()) + f32::from(local.minute()) / 60.0
    }

    pub fn midnight(&self, time: UnixSeconds) -> UnixSeconds {
        self.at(time).start_of_day().map_or(time, |start| start.timestamp().as_second())
    }

    pub fn weekday(&self, time: UnixSeconds) -> &'static str {
        const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        DAYS[self.at(time).weekday().to_monday_zero_offset() as usize]
    }

    pub fn day_of_the_month(&self, time: UnixSeconds) -> i8 {
        self.at(time).day()
    }

    pub fn date(&self, time: UnixSeconds) -> String {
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
    #[serde(rename = "feature_code")]
    geonames_kind: Option<String>,
}

impl Town {
    fn is_populated(&self) -> bool {
        const POPULATED_PLACE: &str = "PPL";
        self.geonames_kind.as_deref().is_some_and(|kind| kind.starts_with(POPULATED_PLACE))
    }
}

pub fn search_blocking(text: &str) -> Result<Vec<Place>, Error> {
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=20&language=en&format=json",
        net::escape_for_query(text.trim())
    );
    Ok(towns(net::get(&url)?.body))
}

fn towns(found: Found) -> Vec<Place> {
    let place = |t: Town| {
        Some(Place {
            area: [t.admin1, t.country].into_iter().flatten().collect::<Vec<_>>().join(", "),
            name: t.name,
            country_code: t.country_code.unwrap_or_default(),
            lat: t.latitude,
            lon: t.longitude,
            zone_name: t.timezone?,
            follows_the_phone: false,
        })
    };
    let (towns, airports_and_mountains): (Vec<Town>, Vec<Town>) =
        found.results.into_iter().partition(Town::is_populated);
    let best = if towns.is_empty() { airports_and_mountains } else { towns };
    best.into_iter().filter_map(place).take(MOST_SEARCH_RESULTS).collect()
}

pub fn nearest_built_in_town(lat: f64, lon: f64) -> Option<Place> {
    const WRITTEN_BY_TOOLS_CITIES_PY: &[u8] = include_bytes!("../assets/cities.bin");
    let mut parts = WRITTEN_BY_TOOLS_CITIES_PY.splitn(3, |&byte| byte == b'\n');
    let (zones, names, towns) = (parts.next()?, parts.next()?, Packed(parts.next()?));
    let town = nearest_packed_town(towns, lat, lon)?;
    let word = |line: &[u8], index: usize| {
        let word = line.split(|&byte| byte == b'\t').nth(index)?;
        Some(String::from_utf8_lossy(word).into_owned())
    };
    Some(Place {
        name: word(names, town.index)?,
        area: "Where you are".into(),
        country_code: String::from_utf8_lossy(&town.country_code).into_owned(),
        lat: to_about_a_kilometre(lat),
        lon: to_about_a_kilometre(lon),
        zone_name: word(zones, town.zone_index)?,
        follows_the_phone: true,
    })
}

fn to_about_a_kilometre(degrees: f64) -> f64 {
    (degrees * 100.0).round() / 100.0
}

struct PackedTown {
    index: usize,
    zone_index: usize,
    country_code: [u8; 2],
}

fn nearest_packed_town(mut towns: Packed, lat: f64, lon: f64) -> Option<PackedTown> {
    let degrees = |hundredths: i32| f64::from(hundredths) / 100.0;
    let width_of_a_degree_east = lat.to_radians().cos();
    let (mut north, mut east, mut index) = (0, 0, 0);
    let (mut least, mut nearest) = (f64::MAX, None);
    while !towns.0.is_empty() {
        let (zone_index, country_code) = (towns.count() as usize, [towns.byte(), towns.byte()]);
        for _ in 0..towns.count() {
            north += towns.step();
            east += towns.step();
            let up = degrees(north) - lat;
            let aside = shortest_turn(degrees(east) - lon) * width_of_a_degree_east;
            let squared_distance = up.powi(2) + aside.powi(2);
            if squared_distance < least {
                (least, nearest) = (squared_distance, Some(PackedTown { index, zone_index, country_code }));
            }
            index += 1;
        }
    }
    nearest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_location() {
        let place = nearest_built_in_town(55.861, -4.25).unwrap();
        assert_eq!((place.name.as_str(), place.zone_name.as_str()), ("Glasgow", "Europe/London"));
    }

    #[test]
    fn finds_a_town_on_the_other_side_of_the_date_line() {
        assert_eq!(nearest_built_in_town(-17.75, -179.9).unwrap().country_code, "FJ");
    }

    #[test]
    fn distances_go_the_short_way() {
        let at = |lat, lon| Place { lat, lon, ..nearest_built_in_town(0.0, 0.0).unwrap() };
        assert!((at(51.5, -0.13).kilometres_to(48.86, 2.35) - 344.0).abs() < 5.0);
        assert!(at(0.0, 179.0).kilometres_to(0.0, -179.0) < 223.0);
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
        let place = nearest_built_in_town(40.71, -74.0).unwrap();
        let time = "2026-12-22T03:30:00Z".parse::<jiff::Timestamp>().unwrap().as_second();
        assert_eq!(place.zone().hour(time), 22.5);
        assert_eq!(place.zone().weekday(time), "Monday");
        assert_eq!(place.zone().hour(place.zone().midnight(time)), 0.0);
    }
}
