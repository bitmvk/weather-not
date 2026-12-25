use super::{Air, Alert, DAY, HOUR, HOURS_IN_A_DAY, Sky, Source};
use crate::angle::turn_towards;
use crate::interpolation::lerp;
use crate::net::Error;
use crate::place::Zone;
use crate::units::{
    Celsius, Centimetres, DegreesFromNorth, Extent, Hectopascals, Kilometres, KilometresPerHour, Millimetres, Percent,
    UnixSeconds, ZeroToOne,
};
use serde::{Deserialize, Serialize};
use std::ops::Range;

const MOST_DAYS: usize = 7;
const HOURS_THAT_MAKE_A_DAY: usize = 18;
const LEAST_WATER_ON_A_WET_DAY: Millimetres = 0.5;
const DAYTIME: Range<f32> = 8.0..20.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hour {
    pub time: UnixSeconds,
    pub temp: Celsius,
    pub margin: Option<Celsius>,
    pub feels: Celsius,
    pub sky: Sky,
    pub chance: Option<ZeroToOne>,
    pub water: Millimetres,
    pub snow: Centimetres,
    pub wind: KilometresPerHour,
    pub gust: Option<KilometresPerHour>,
    pub wind_from: DegreesFromNorth,
    pub humidity: Percent,
    pub dew: Option<Celsius>,
    pub uv: Option<f32>,
    pub cloud: Option<ZeroToOne>,
    pub pressure: Option<Hectopascals>,
    pub visibility: Option<Kilometres>,
}

impl Hour {
    pub fn middle(&self) -> UnixSeconds {
        self.time + HOUR / 2
    }

    pub fn wetness(&self) -> ZeroToOne {
        const LEAST_WATER: Millimetres = 0.05;
        const LEAST_CHANCE: ZeroToOne = 0.15;
        const WATER_THAT_FEELS_HEAVY: Millimetres = 1.5;
        let chance = self.chance.unwrap_or(if self.water > LEAST_WATER { 1.0 } else { 0.0 });
        if self.water < LEAST_WATER && chance < LEAST_CHANCE {
            return 0.0;
        }
        let heaviness = 1.0 - (-self.water / WATER_THAT_FEELS_HEAVY).exp();
        (0.5 * chance + 0.5 * heaviness).clamp(0.0, 1.0)
    }

    pub fn has_rain_falling(&self) -> bool {
        self.water >= 0.1
    }

    pub fn is_wet(&self) -> bool {
        self.has_rain_falling() && self.chance.is_none_or(|chance| chance >= 0.3)
    }

    pub fn is_snowy(&self) -> bool {
        self.snow >= 0.1
    }

    pub fn is_hot(&self) -> bool {
        self.temp >= 30.0 || self.feels >= 32.0
    }

    pub fn is_cold(&self) -> bool {
        self.temp <= -5.0 || self.feels <= -8.0
    }

    pub fn is_windy(&self) -> bool {
        self.wind >= 45.0 || self.gust.is_some_and(|gust| gust >= 72.0)
    }

    pub(super) fn between(&self, next: &Hour, part: ZeroToOne) -> Hour {
        let mix = |a: f32, b: f32| lerp(a, b, part);
        let mix_known = |a: Option<f32>, b: Option<f32>| a.map(|a| mix(a, b.unwrap_or(a)));
        Hour {
            time: self.time + ((next.time - self.time) as f32 * part) as i64,
            temp: mix(self.temp, next.temp),
            margin: mix_known(self.margin, next.margin),
            feels: mix(self.feels, next.feels),
            wind: mix(self.wind, next.wind),
            gust: mix_known(self.gust, next.gust),
            humidity: mix(self.humidity, next.humidity),
            dew: mix_known(self.dew, next.dew),
            uv: mix_known(self.uv, next.uv),
            cloud: mix_known(self.cloud, next.cloud),
            pressure: mix_known(self.pressure, next.pressure),
            visibility: mix_known(self.visibility, next.visibility),
            wind_from: self.wind_from + turn_towards(self.wind_from, next.wind_from) * part,
            ..self.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RainByQuarterHour {
    pub start: UnixSeconds,
    pub amounts: Vec<Millimetres>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forecast {
    pub source: Source,
    pub fetched: UnixSeconds,
    pub expires: Option<UnixSeconds>,
    pub hours: Vec<Hour>,
    pub current: Option<Hour>,
    pub soon: Option<RainByQuarterHour>,
    pub air: Option<Air>,
    pub alerts: Vec<Alert>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub start: UnixSeconds,
    pub hours: Range<usize>,
    pub high: Celsius,
    pub low: Celsius,
    pub chance: Option<ZeroToOne>,
    pub water: Millimetres,
    pub snow: Centimetres,
    pub wind: KilometresPerHour,
    pub wind_from: DegreesFromNorth,
    pub sky: Sky,
}

impl Day {
    pub fn noon(&self) -> UnixSeconds {
        self.start + DAY / 2
    }

    pub fn is_snowy(&self) -> bool {
        self.snow >= 1.0
    }

    pub fn is_wet(&self) -> bool {
        self.water >= LEAST_WATER_ON_A_WET_DAY && self.chance.is_none_or(|chance| chance >= 0.35)
    }
}

impl Forecast {
    pub(super) fn just_fetched(source: Source, hours: Vec<Hour>) -> Result<Forecast, Error> {
        match hours.len() {
            0 | 1 => Err(Error::empty_forecast()),
            2..HOURS_IN_A_DAY => Err(Error::Bad("The forecast was too short".into())),
            _ => Ok(Forecast::without_extras(source, hours)),
        }
    }

    fn without_extras(source: Source, hours: Vec<Hour>) -> Forecast {
        Forecast {
            source,
            fetched: jiff::Timestamp::now().as_second(),
            expires: None,
            hours,
            current: None,
            soon: None,
            air: None,
            alerts: Vec::new(),
        }
    }

    pub fn is_due_at(&self, seconds_to_keep: i64) -> UnixSeconds {
        let source_has_nothing_newer_before = self.expires.unwrap_or(i64::MIN);
        (self.fetched + seconds_to_keep).max(source_has_nothing_newer_before)
    }

    pub fn is_due(&self, now: UnixSeconds, seconds_to_keep: i64) -> bool {
        now >= self.is_due_at(seconds_to_keep)
    }

    pub fn severe_warning(&self) -> Option<&Alert> {
        self.alerts.iter().find(|alert| alert.severe)
    }

    pub fn at(&self, now: UnixSeconds) -> Hour {
        if let Some(current) = &self.current
            && (now - current.time).abs() < HOUR
        {
            return current.clone();
        }
        self.expected_at(now)
    }

    pub fn expected_at(&self, time: UnixSeconds) -> Hour {
        let next = self.hours.partition_point(|h| h.time <= time).clamp(1, self.hours.len() - 1);
        let (a, b) = (&self.hours[next - 1], &self.hours[next]);
        a.between(b, ((time - a.time) as f32 / (b.time - a.time) as f32).clamp(0.0, 1.0))
    }

    pub fn next_24_hours(&self, now: UnixSeconds) -> &[Hour] {
        let end = self.hours.len();
        let current = self.hours.partition_point(|h| h.time + HOUR <= now);
        let first = current.min(end.saturating_sub(HOURS_IN_A_DAY));
        &self.hours[first..(first + HOURS_IN_A_DAY).min(end)]
    }

    pub fn hours_of(&self, day: &Day) -> &[Hour] {
        &self.hours[day.hours.clone()]
    }

    pub fn hour_nearest_to_noon(&self, day: &Day) -> &Hour {
        self.hours_of(day).iter().min_by_key(|h| (h.time - day.noon()).abs()).expect("a day has hours")
    }

    pub fn days(&self, zone: &Zone, now: UnixSeconds) -> Vec<Day> {
        let today = zone.midnight(now);
        let mut days: Vec<Day> = Vec::new();
        let mut from = self.hours.partition_point(|h| h.time < today);
        while from < self.hours.len() && days.len() < MOST_DAYS {
            let start = zone.midnight(self.hours[from].time);
            let len = self.hours[from..].partition_point(|h| zone.midnight(h.time) == start);
            let is_today = days.is_empty();
            if is_today || len >= HOURS_THAT_MAKE_A_DAY {
                days.push(self.day(zone, start, from..from + len));
            }
            from += len;
        }
        days
    }

    fn day(&self, zone: &Zone, start: UnixSeconds, range: Range<usize>) -> Day {
        let hours = &self.hours[range.clone()];
        let Extent { least: low, most: high } = temperatures(hours);
        let windiest = hours.iter().max_by(|a, b| a.wind.total_cmp(&b.wind)).expect("a day has hours");
        let water: Millimetres = hours.iter().map(|h| h.water).sum();
        let wettest_sky = || {
            let wet = hours.iter().filter(|h| h.sky.is_wet() && h.is_wet());
            wet.max_by(|a, b| a.water.total_cmp(&b.water)).map(|h| h.sky)
        };
        let daytime: Vec<&Hour> = hours.iter().filter(|h| DAYTIME.contains(&zone.hour(h.time))).collect();
        let judged = if daytime.is_empty() { hours.iter().collect() } else { daytime };
        let commonest_of = |skies: &[Sky]| {
            let count = |sky| judged.iter().filter(|h| h.sky == sky).count();
            let counted = skies.iter().map(|&sky| (count(sky), sky)).filter(|&(count, _)| count > 0);
            counted.max_by_key(|&(count, _)| count).map(|(_, sky)| sky)
        };
        let commonest_sky =
            || commonest_of(&Sky::DRY).or_else(|| commonest_of(&Sky::WET)).expect("every sky is listed");
        let has_enough_water = water >= LEAST_WATER_ON_A_WET_DAY;
        Day {
            start,
            high,
            low,
            chance: hours.iter().filter_map(|h| h.chance).reduce(f32::max),
            water,
            snow: hours.iter().map(|h| h.snow).sum(),
            wind: windiest.wind,
            wind_from: windiest.wind_from,
            sky: has_enough_water.then(wettest_sky).flatten().unwrap_or_else(commonest_sky),
            hours: range,
        }
    }
}

pub fn temperatures(hours: &[Hour]) -> Extent {
    Extent::of(hours.iter().map(|h| h.temp))
}

pub fn temperatures_of_days(days: &[Day]) -> Extent {
    Extent::of(days.iter().flat_map(|day| [day.low, day.high]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::tz::TimeZone;

    fn day_with(skies: &[(usize, Sky)], water_each: Millimetres) -> Day {
        let skies = skies.iter().flat_map(|&(count, sky)| std::iter::repeat_n(sky, count));
        let hour = |(i, sky)| Hour { time: i as i64 * HOUR, sky, water: water_each, ..Hour::default() };
        let hours: Vec<Hour> = skies.enumerate().map(hour).collect();
        let count = hours.len();
        Forecast::without_extras(Source::OpenMeteo, hours).day(&Zone::from(TimeZone::UTC), 0, 0..count)
    }

    #[test]
    fn a_day_looks_like_its_wettest_hour_once_there_is_enough_water() {
        assert_eq!(day_with(&[(20, Sky::Clear), (4, Sky::Rain)], 0.1).sky, Sky::Rain);
        assert_eq!(day_with(&[(20, Sky::Clear), (4, Sky::Rain)], 0.01).sky, Sky::Clear);
    }

    #[test]
    fn a_day_with_a_few_flakes_all_day_is_snowy_and_not_foggy() {
        assert_eq!(day_with(&[(24, Sky::Snow)], 0.01).sky, Sky::Snow);
    }

    #[test]
    fn what_is_left_of_a_day_after_sunset_still_has_its_sky() {
        assert_eq!(day_with(&[(3, Sky::Partly)], 0.0).sky, Sky::Partly);
    }

    #[test]
    fn less_than_a_day_is_no_forecast() {
        let lasts = |hours| Forecast::just_fetched(Source::MetNorway, vec![Hour::default(); hours]).is_ok();
        assert_eq!([0, 1, 23, 24].map(lasts), [false, false, false, true]);
    }

    #[test]
    fn what_was_measured_says_nothing_about_what_is_expected() {
        let hours = (0..24).map(|i| Hour { time: i * HOUR, temp: i as f32, ..Hour::default() }).collect();
        let measured = Hour { time: 2 * HOUR, temp: 30.0, ..Hour::default() };
        let forecast = Forecast { current: Some(measured), ..Forecast::without_extras(Source::OpenMeteo, hours) };
        let half_past_two = 2 * HOUR + HOUR / 2;
        assert_eq!((forecast.at(half_past_two).temp, forecast.expected_at(half_past_two).temp), (30.0, 2.5));
        assert_eq!(forecast.at(4 * HOUR).temp, 4.0);
    }

    #[test]
    fn a_dry_hour_without_a_chance_has_no_water_to_draw() {
        assert_eq!(Hour::default().wetness(), 0.0);
        assert_eq!(Hour { chance: Some(0.1), ..Hour::default() }.wetness(), 0.0);
        let without_a_chance = Hour { water: 1.0, ..Hour::default() };
        assert_eq!(without_a_chance.wetness(), Hour { chance: Some(1.0), ..without_a_chance.clone() }.wetness());
    }
}
