use crate::place::Place;
use crate::units::{Extent, UnixSeconds};
use crate::weather::forecast::temperatures;
use crate::weather::sun::SunHeight;
use crate::weather::{Forecast, Hour, Sky};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scene {
    Storm,
    Snow,
    Ice,
    Rain,
    RainLater,
    Fog,
    Wind,
    Hot,
    Cold,
    Sunny,
    Night,
    Cloudy,
}

impl Scene {
    #[cfg(test)]
    pub const ALL: [Scene; 12] = [
        Scene::Rain,
        Scene::RainLater,
        Scene::Storm,
        Scene::Snow,
        Scene::Ice,
        Scene::Hot,
        Scene::Cold,
        Scene::Wind,
        Scene::Fog,
        Scene::Sunny,
        Scene::Cloudy,
        Scene::Night,
    ];

    pub fn most_noteworthy(now: &Hour, ahead: &[Hour], is_dark: bool) -> Scene {
        let next_two = &ahead[..ahead.len().min(2)];
        let next_three = &ahead[..ahead.len().min(3)];
        let next_twelve = &ahead[..ahead.len().min(12)];
        let falls_as = |sky| (now.sky == sky && now.water > 0.0) || next_two.iter().any(|h| h.sky == sky && h.is_wet());
        if next_three.iter().any(|h| h.sky == Sky::Thunder) {
            Scene::Storm
        } else if falls_as(Sky::Snow) {
            Scene::Snow
        } else if falls_as(Sky::Ice) {
            Scene::Ice
        } else if now.has_rain_falling() || ahead[0].is_wet() {
            Scene::Rain
        } else if now.is_hot() {
            Scene::Hot
        } else if now.is_cold() {
            Scene::Cold
        } else if now.is_windy() {
            Scene::Wind
        } else if now.sky == Sky::Fog {
            Scene::Fog
        } else if next_twelve.iter().any(Hour::is_wet) {
            Scene::RainLater
        } else if !matches!(now.sky, Sky::Clear | Sky::Partly) {
            Scene::Cloudy
        } else if is_dark {
            Scene::Night
        } else {
            Scene::Sunny
        }
    }
}

pub struct Conditions {
    pub time: UnixSeconds,
    pub now: Hour,
    pub ahead: Vec<Hour>,
    pub temperatures_ahead: Extent,
    pub sun: SunHeight,
    pub scene: Scene,
}

impl Conditions {
    pub fn over(place: &Place, forecast: &Forecast, time: UnixSeconds) -> Conditions {
        let now = forecast.at(time);
        let expected = forecast.next_24_hours(time);
        let sun = place.sun_at(time);
        let scene = Scene::most_noteworthy(&now, expected, sun.is_dark());
        let ahead = starting_with_what_is_measured_now(&now, expected);
        Conditions { time, temperatures_ahead: temperatures(&ahead), now, ahead, sun, scene }
    }
}

fn starting_with_what_is_measured_now(now: &Hour, next_24_hours: &[Hour]) -> Vec<Hour> {
    let mut ahead = next_24_hours.to_vec();
    (ahead[0].temp, ahead[0].feels, ahead[0].sky) = (now.temp, now.feels, now.sky);
    ahead
}

pub(super) struct RainSpells {
    pub stops: Option<UnixSeconds>,
    pub starts: Option<UnixSeconds>,
}

impl RainSpells {
    pub fn read(is_raining: bool, hours: &[Hour]) -> RainSpells {
        let wet: Vec<bool> = hours.iter().map(Hour::is_wet).collect();
        let first_wet = |from: usize| (from..wet.len()).find(|&i| wet[i]);
        let stays_dry_for_more_than_a_pause = |i: usize| !wet[i] && !wet.get(i + 1).unwrap_or(&false);
        let first_dry = |from: usize| (from..wet.len()).find(|&i| stays_dry_for_more_than_a_pause(i));
        let is_wet_now = is_raining || wet[0];
        let stops = if is_wet_now { first_dry(usize::from(!wet[0])) } else { None };
        let starts = if is_wet_now { None } else { first_wet(1) };
        let time = |hour: Option<usize>| hour.map(|i| hours[i].time);
        RainSpells { stops: time(stops), starts: time(starts) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::HOUR;

    fn hours(wet: &[u8]) -> Vec<Hour> {
        let hour = |(i, &w): (usize, &u8)| Hour {
            time: i as i64 * HOUR,
            water: f32::from(w),
            sky: if w > 0 { Sky::Rain } else { Sky::Clear },
            temp: 12.0,
            feels: 12.0,
            ..Hour::default()
        };
        wet.iter().enumerate().map(hour).collect()
    }

    #[test]
    fn a_single_dry_hour_is_a_pause_and_not_the_end_of_the_rain() {
        let hours = hours(&[1, 0, 1, 0, 0, 0, 1, 0]);
        let spells = RainSpells::read(true, &hours);
        assert_eq!((spells.stops, spells.starts), (Some(3 * HOUR), None));
        let spells = RainSpells::read(false, &hours[3..]);
        assert_eq!((spells.stops, spells.starts), (None, Some(6 * HOUR)));
    }

    #[test]
    fn reads_the_scene() {
        let read = |wet: &[u8], is_dark| {
            let hours = hours(wet);
            Scene::most_noteworthy(&hours[0], &hours, is_dark)
        };
        assert_eq!(read(&[1, 1, 0], false), Scene::Rain);
        assert_eq!(read(&[0, 0, 1], false), Scene::RainLater);
        assert_eq!(read(&[0, 0, 0], false), Scene::Sunny);
        assert_eq!(read(&[0, 0, 0], true), Scene::Night);
        let hot = Hour { temp: 36.0, ..Hour::default() };
        assert_eq!(Scene::most_noteworthy(&hot, std::slice::from_ref(&hot), false), Scene::Hot);
    }
}
