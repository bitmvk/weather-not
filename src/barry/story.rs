use crate::place::Place;
use crate::units::{Celsius, UnixSeconds};
use crate::weather::forecast::temperatures;
use crate::weather::sun::SunHeight;
use crate::weather::{Day, Forecast, Hour, Sky};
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

    pub fn name(self) -> &'static str {
        match self {
            Scene::Storm => "Storm",
            Scene::Snow => "Snow",
            Scene::Ice => "Ice",
            Scene::Rain => "Rain",
            Scene::RainLater => "Rain later",
            Scene::Fog => "Fog",
            Scene::Wind => "Wind",
            Scene::Hot => "Hot",
            Scene::Cold => "Cold",
            Scene::Sunny => "Sunny",
            Scene::Night => "Night",
            Scene::Cloudy => "Cloudy",
        }
    }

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

pub struct Conditions<'a> {
    pub time: UnixSeconds,
    pub now: Hour,
    pub next_24_hours: &'a [Hour],
    pub sun: SunHeight,
    pub scene: Scene,
}

impl<'a> Conditions<'a> {
    pub fn over(place: &Place, forecast: &'a Forecast, time: UnixSeconds) -> Conditions<'a> {
        Conditions::with(forecast.at(time), place, forecast, time)
    }

    pub fn expected_over(place: &Place, forecast: &'a Forecast, time: UnixSeconds) -> Conditions<'a> {
        Conditions::with(forecast.expected_at(time), place, forecast, time)
    }

    fn with(now: Hour, place: &Place, forecast: &'a Forecast, time: UnixSeconds) -> Conditions<'a> {
        let (next_24_hours, sun) = (forecast.next_24_hours(time), place.sun_at(time));
        let scene = Scene::most_noteworthy(&now, next_24_hours, sun.is_dark());
        Conditions { time, now, next_24_hours, sun, scene }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DayTale {
    WetEnds,
    WetBack,
    WetStarts,
    WetAll,
    Snow,
    Hot,
    Cold,
    Dry,
}

impl DayTale {
    pub const ALL: [DayTale; 8] = [
        DayTale::WetEnds,
        DayTale::WetBack,
        DayTale::WetStarts,
        DayTale::WetAll,
        DayTale::Snow,
        DayTale::Hot,
        DayTale::Cold,
        DayTale::Dry,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DayTale::WetEnds => "Rain stops",
            DayTale::WetBack => "Rain stops, then returns",
            DayTale::WetStarts => "Rain starts",
            DayTale::WetAll => "Rain all day",
            DayTale::Snow => "Snow",
            DayTale::Hot => "Hot",
            DayTale::Cold => "Cold",
            DayTale::Dry => "Dry",
        }
    }

    pub(super) fn of(hours: &[Hour], rain: &RainSpells) -> DayTale {
        const HOURS_THAT_FILL_A_DAY: usize = 16;
        const HOT: Celsius = 29.0;
        const COLD: Celsius = -5.0;
        if hours.iter().any(Hour::is_snowy) {
            DayTale::Snow
        } else if rain.wet_hours >= HOURS_THAT_FILL_A_DAY || (rain.is_wet_now && rain.stops.is_none()) {
            DayTale::WetAll
        } else if rain.returns.is_some() {
            DayTale::WetBack
        } else if rain.stops.is_some() {
            DayTale::WetEnds
        } else if rain.starts.is_some() {
            DayTale::WetStarts
        } else if temperatures(hours).most >= HOT {
            DayTale::Hot
        } else if temperatures(hours).least <= COLD {
            DayTale::Cold
        } else {
            DayTale::Dry
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeekTale {
    Dry,
    OneDry,
    Mixed,
    Wet,
    Snow,
    Hot,
    Cold,
}

impl WeekTale {
    pub const ALL: [WeekTale; 7] = [
        WeekTale::Dry,
        WeekTale::OneDry,
        WeekTale::Mixed,
        WeekTale::Wet,
        WeekTale::Snow,
        WeekTale::Hot,
        WeekTale::Cold,
    ];

    pub fn name(self) -> &'static str {
        match self {
            WeekTale::Dry => "Dry week",
            WeekTale::OneDry => "One dry day",
            WeekTale::Mixed => "Mixed week",
            WeekTale::Wet => "Wet week",
            WeekTale::Snow => "Snowy week",
            WeekTale::Hot => "Hot week",
            WeekTale::Cold => "Cold week",
        }
    }

    pub(super) fn of(days: &[Day]) -> WeekTale {
        const HOT: Celsius = 30.0;
        const COLD: Celsius = 1.0;
        let wet = days.iter().filter(|day| day.is_wet()).count();
        let dry = days.len() - wet;
        if days.iter().any(Day::is_snowy) {
            WeekTale::Snow
        } else if dry == 0 {
            WeekTale::Wet
        } else if wet > 0 && dry == 1 {
            WeekTale::OneDry
        } else if wet > 0 {
            WeekTale::Mixed
        } else if days.iter().any(|day| day.high >= HOT) {
            WeekTale::Hot
        } else if days.iter().all(|day| day.high <= COLD) {
            WeekTale::Cold
        } else {
            WeekTale::Dry
        }
    }
}

pub(super) struct RainSpells {
    is_wet_now: bool,
    wet_hours: usize,
    pub stops: Option<UnixSeconds>,
    pub starts: Option<UnixSeconds>,
    pub returns: Option<UnixSeconds>,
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
        RainSpells {
            is_wet_now,
            wet_hours: wet.iter().filter(|&&is_wet| is_wet).count(),
            stops: time(stops),
            starts: time(starts),
            returns: time(stops.and_then(first_wet)),
        }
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
        assert_eq!((spells.stops, spells.returns, spells.starts), (Some(3 * HOUR), Some(6 * HOUR), None));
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
