use crate::barry::{Conditions, Scene, Script, lines};
use crate::net::Error;
use crate::place::{Place, Zone};
use crate::units::{
    Celsius, DegreesFromNorth, Extent, KilometresPerHour, Percent, Units, UnixSeconds, ZeroToOne, chance_worth_saying,
    compass, percent,
};
use crate::weather::sun::{Daylight, SunHeight};
use crate::weather::{Alert, DAY, Day, Forecast, HOUR, Hour, MINUTE, Sky, Source};

const MOST_DETAILS: usize = 6;
pub const MOST_FACTS_OF_AN_HOUR: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Headline<'a> {
    Barry { rows: &'a [String], remark: &'a str },
    Warning { title: &'a str, remark: &'a str },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Humidity,
    DewPoint,
    PeakUv,
    AirQuality,
    Pressure,
    Visibility,
    GustsNow,
    TopGust,
    WindNow,
    StrongestWind,
    CloudCover,
    Daylight,
    NextSunrise,
    LikelyRange,
    RainAndSnow,
}

impl Subject {
    pub fn name(self) -> &'static str {
        match self {
            Subject::Humidity => "Humidity",
            Subject::DewPoint => "Dew point",
            Subject::PeakUv => "Peak UV",
            Subject::AirQuality => "Air quality",
            Subject::Pressure => "Pressure",
            Subject::Visibility => "Visibility",
            Subject::GustsNow => "Gusts now",
            Subject::TopGust => "Top gust",
            Subject::WindNow => "Wind now",
            Subject::StrongestWind => "Strongest wind",
            Subject::CloudCover => "Cloud cover",
            Subject::Daylight => "Daylight",
            Subject::NextSunrise => "Next sunrise",
            Subject::LikelyRange => "Likely range",
            Subject::RainAndSnow => "Rain and snow",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    pub subject: Subject,
    pub value: String,
    pub note: String,
    pub share_of_its_scale: Option<ZeroToOne>,
}

fn detail(value: String, subject: Subject, note: impl Into<String>) -> Detail {
    Detail { subject, value, note: note.into(), share_of_its_scale: None }
}

impl Detail {
    fn reaching(self, share: f32) -> Detail {
        Detail { share_of_its_scale: Some(share.clamp(0.0, 1.0)), ..self }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FactOfAnHour {
    pub name: &'static str,
    pub name_in_short: &'static str,
    pub value: String,
    pub unit: &'static str,
}

impl FactOfAnHour {
    pub fn value_with_unit(&self) -> String {
        format!("{} {}", self.value, self.unit).trim_end().to_owned()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NextTwoHours {
    pub sentence: String,
    pub millimetres_per_hour_by_quarter: Vec<f32>,
}

impl NextTwoHours {
    pub const HALF_HOURS: [&str; 4] = ["Now", "30 min", "1 hour", "90 min"];

    pub fn rate_that_fills_the_height(&self) -> f32 {
        const LEAST: f32 = 2.0;
        self.millimetres_per_hour_by_quarter.iter().copied().fold(LEAST, f32::max)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SunEvent {
    pub time: UnixSeconds,
    pub is_sunset: bool,
}

const LEAST_TO_COUNT: f32 = 0.05;

pub struct Fall {
    pub is_snow: bool,
    pub amount_with_unit: String,
    pub chance: Option<String>,
}

pub struct Report<'a> {
    pub place: &'a Place,
    pub forecast: &'a Forecast,
    pub script: &'a Script,
    pub units: Units,
    pub zone: Zone,
    pub time: UnixSeconds,
    pub now: Hour,
    pub sun: SunHeight,
    pub scene: Scene,
    pub ahead: Vec<Hour>,
    pub days: Vec<Day>,
    pub high: Celsius,
    pub low: Celsius,
    pub soon: Option<NextTwoHours>,
}

impl Fall {
    pub fn name(&self) -> &'static str {
        if self.is_snow { "snow" } else { "rain" }
    }
}

impl<'a> Report<'a> {
    pub fn new(place: &'a Place, forecast: &'a Forecast, script: &'a Script, units: Units, time: UnixSeconds) -> Self {
        let zone = place.zone();
        let Conditions { now, next_24_hours: next, sun, scene, .. } = Conditions::over(place, forecast, time);
        let Extent { least: low, most: high } = Extent::of(next.iter().chain([&now]).map(|h| h.temp));
        let mut ahead = next.to_vec();
        (ahead[0].temp, ahead[0].feels) = (now.temp, now.feels);
        let days = forecast.days(&zone, time);
        let soon = soon(forecast, &now, time);
        Report { place, forecast, script, units, zone, time, now, sun, scene, ahead, days, high, low, soon }
    }

    pub fn headline(&self) -> Headline<'a> {
        match self.warning() {
            Some(alert) => Headline::Warning { title: &alert.title, remark: lines::SEVERE_WARNING },
            None => Headline::Barry { rows: &self.script.head, remark: &self.script.tail },
        }
    }

    pub fn warning(&self) -> Option<&'a Alert> {
        self.forecast.severe_warning()
    }

    pub fn advisory(&self) -> Option<&'a Alert> {
        self.forecast.alerts.first().filter(|_| self.warning().is_none())
    }

    pub fn about_hours(&self) -> Option<&'a str> {
        self.warning().is_none().then_some(&self.script.hours)
    }

    pub fn about_week(&self) -> Option<&'a str> {
        self.warning().is_none().then_some(&self.script.week)
    }

    pub fn sky_and_fall_of(&self, hour: &Hour) -> [String; 2] {
        let fall = self.fall_in(hour);
        let margin = hour.margin.map_or(String::new(), |margin| format!(", {}", self.units.margin(margin)));
        let chance = fall.chance.as_ref().map_or(String::new(), |chance| format!(", {chance} chance"));
        [format!("{}{margin}", hour.sky.name()), format!("{} of {}{chance}", fall.amount_with_unit, fall.name())]
    }

    pub fn wind(&self, speed: KilometresPerHour, from: DegreesFromNorth) -> String {
        format!("{} {} wind", self.units.wind_with_unit(speed), compass(from))
    }

    pub fn suns(&self, from: UnixSeconds, to: UnixSeconds) -> Vec<SunEvent> {
        let first = self.zone.midnight(from);
        let mut suns = Vec::new();
        for midnight in [first, first + DAY] {
            if let Daylight::Between { sunrise, sunset } = self.place.daylight(midnight) {
                let events = [(sunrise, false), (sunset, true)].map(|(time, is_sunset)| SunEvent { time, is_sunset });
                suns.extend(events.into_iter().filter(|event| (from..to).contains(&event.time)));
            }
        }
        suns
    }

    pub fn is_between_sunset_and_sunrise(&self, time: UnixSeconds) -> bool {
        let today = self.zone.midnight(time);
        let is_light = |midnight: UnixSeconds| match self.place.daylight(midnight) {
            Daylight::Between { sunrise, sunset } => (sunrise..sunset).contains(&time),
            Daylight::AllDay => midnight == today,
            Daylight::Never => false,
        };
        ![today - DAY, today, today + DAY].into_iter().any(is_light)
    }

    pub fn clock(&self, time: UnixSeconds) -> String {
        self.units.clock(self.zone.hour(time))
    }

    pub fn is_now(&self, hour: &Hour) -> bool {
        let first_that_has_not_ended = self.ahead.iter().find(|ahead| ahead.time + HOUR > self.time);
        first_that_has_not_ended.is_some_and(|first| first.time == hour.time)
    }

    pub fn name_of(&self, hour: &Hour) -> String {
        if self.is_now(hour) { "Now".to_owned() } else { self.clock(hour.time) }
    }

    pub fn rain_of(&self, hour: &Hour, hours: &[Hour]) -> String {
        const LEAST_WATER: f32 = 0.05;
        let source_gives_chances = hours.iter().any(|h| h.chance.is_some());
        let rain = match hour.chance {
            Some(_) if hour.wetness() > 0.0 => chance_worth_saying(hour.chance),
            None if !source_gives_chances && hour.water >= LEAST_WATER => Some(self.units.rain_number(hour.water)),
            _ => None,
        };
        rain.filter(|rain| is_more_than_nothing(rain)).unwrap_or_default()
    }

    pub fn what_falls_in(&self, hours: &[Hour]) -> Option<&'static str> {
        hours.iter().any(|hour| hour.wetness() > 0.0).then(|| name_of_what_falls(hours))
    }

    pub fn label_of(&self, hour: &Hour) -> String {
        let [temp, feels] = [hour.temp, hour.feels].map(|celsius| self.units.temp(celsius));
        format!("{}, {temp}, feels like {feels}", self.name_of(hour))
    }

    pub fn label_of_day(&self, index: usize) -> String {
        let [low, high] = [self.days[index].low, self.days[index].high].map(|celsius| self.units.temp(celsius));
        format!("{}, {low} to {high}", self.day_name(index))
    }

    pub fn words_of(&self, sun: &SunEvent) -> String {
        format!("{} {}", if sun.is_sunset { "Sunset" } else { "Sunrise" }, self.clock(sun.time))
    }

    pub fn is_dark(&self, hour: &Hour) -> bool {
        self.place.sun_at(hour.middle()).is_down()
    }

    pub fn short_name(&self, index: usize) -> &'static str {
        if index == 0 { "Today" } else { &self.day_name(index)[..3] }
    }

    pub fn day_name(&self, index: usize) -> &'static str {
        self.zone.weekday(self.days[index].noon())
    }

    pub fn date_of(&self, index: usize) -> String {
        self.zone.date(self.days[index].noon())
    }

    pub fn away(&self, index: usize) -> String {
        match index {
            0 => "today".to_owned(),
            1 => "tomorrow".to_owned(),
            days => format!("in {days} days"),
        }
    }

    pub fn rain_on(&self, day: &Day) -> String {
        const LEAST_WATER: f32 = 0.5;
        let rain = match day.chance {
            Some(_) => chance_worth_saying(day.chance),
            None if day.water >= LEAST_WATER => Some(self.units.rain_in_short(day.water)),
            None => None,
        };
        rain.filter(|rain| is_more_than_nothing(rain)).unwrap_or_default()
    }

    pub fn fall_on(&self, day: &Day) -> String {
        let chance = day.chance.map_or(String::new(), |chance| format!(", {} chance", percent(chance)));
        if day.is_snowy() {
            format!("Snow, {}{chance}", self.units.snow(day.snow))
        } else if day.is_wet() {
            format!("Rain, {}{chance}", self.units.rain(day.water))
        } else {
            "Dry".to_owned()
        }
    }

    pub fn sunrise_to_sunset(&self, day: &Day) -> String {
        match self.place.daylight(day.start) {
            Daylight::Between { sunrise, sunset } => format!("{} to {}", self.clock(sunrise), self.clock(sunset)),
            Daylight::AllDay | Daylight::Never => String::new(),
        }
    }

    pub fn sun_on(&self, day: &Day) -> String {
        match self.place.daylight(day.start) {
            Daylight::Between { .. } => format!("Sun from {}", self.sunrise_to_sunset(day)),
            Daylight::AllDay => "The sun never sets".to_owned(),
            Daylight::Never => "The sun never rises".to_owned(),
        }
    }

    pub fn details(&self) -> Vec<Detail> {
        let (units, now) = (self.units, &self.now);
        let mut details = vec![humidity(now.humidity)];
        if let Some(dew) = now.dew {
            let feel = match dew {
                d if d < 10.0 => "Crisp",
                d if d < 16.0 => "Pleasant",
                d if d < 21.0 => "Sticky",
                _ => "Swampy",
            };
            details.push(detail(units.temp(dew), Subject::DewPoint, feel));
        }
        details.extend(peak_uv(&self.ahead));
        if let Some(air) = self.forecast.air {
            details.push(
                detail(air.word().into(), Subject::AirQuality, format!("{:.0}", air.index()))
                    .reaching(air.share_of_the_worst()),
            );
        }
        if let Some(pressure) = now.pressure {
            const STEADY_WITHIN: f32 = 0.8;
            let in_three_hours = self.ahead.get(3).and_then(|h| h.pressure).unwrap_or(pressure);
            let change = in_three_hours - pressure;
            let trend = if change > STEADY_WITHIN {
                "Rising"
            } else if change < -STEADY_WITHIN {
                "Falling"
            } else {
                "Steady"
            };
            details.push(detail(format!("{pressure:.0} hPa"), Subject::Pressure, trend));
        }
        if let Some(km) = now.visibility {
            let word = match km {
                km if km < 1.0 => "Fog",
                km if km < 5.0 => "Poor",
                km if km < 15.0 => "Fair",
                _ => "Clear",
            };
            details.push(detail(units.distance(km), Subject::Visibility, word));
        }
        if let Some(gust) = now.gust {
            details.push(detail(units.wind(gust), Subject::GustsNow, units.wind_unit()));
        }
        if let Some(cloud) = now.cloud {
            details.push(cloud_cover(cloud));
        }
        details.push(self.daylight(self.time));
        details.push(detail(units.wind(now.wind), Subject::WindNow, units.wind_unit()));
        details.truncate(MOST_DETAILS);
        details
    }

    pub fn details_of(&self, day: &Day) -> Vec<Detail> {
        let (units, hours) = (self.units, self.forecast.hours_of(day));
        let known = |value: fn(&Hour) -> Option<f32>| hours.iter().filter_map(value).collect::<Vec<_>>();
        let mean = |value: fn(&Hour) -> Option<f32>| {
            let values = known(value);
            (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32)
        };
        let gust = known(|h| h.gust).into_iter().reduce(f32::max);
        let details = [
            mean(|h| Some(h.humidity)).map(humidity),
            peak_uv(hours),
            gust.map(|g| detail(units.wind(g), Subject::TopGust, units.wind_unit())),
            Some(self.daylight(day.start)),
            mean(|h| h.cloud).map(cloud_cover),
            mean(|h| h.margin).map(|m| detail(units.margin(m), Subject::LikelyRange, "")),
            mean(|h| h.pressure).map(|p| detail(format!("{p:.0} hPa"), Subject::Pressure, "")),
            mean(|h| h.dew).map(|d| detail(units.temp(d), Subject::DewPoint, "")),
            Some(detail(units.wind(day.wind), Subject::StrongestWind, units.wind_unit())),
            Some(detail(units.rain(day.water), Subject::RainAndSnow, "")),
        ];
        details.into_iter().flatten().take(MOST_DETAILS).collect()
    }

    pub fn fall_in(&self, hour: &Hour) -> Fall {
        let units = self.units;
        let has_snow = hour.snow >= LEAST_TO_COUNT;
        let is_snow = has_snow || hour.sky == Sky::Snow;
        let amount_with_unit = if has_snow {
            units.snow(hour.snow)
        } else if is_snow {
            format!("0 {}", units.snow_unit())
        } else if hour.water >= LEAST_TO_COUNT {
            units.rain(hour.water)
        } else {
            format!("0 {}", units.rain_unit())
        };
        Fall { is_snow, amount_with_unit, chance: hour.chance.map(percent) }
    }

    pub fn sky_and_amount(&self, hour: &Hour) -> (&'static str, Option<String>) {
        if hour.wetness() == 0.0 {
            return (hour.sky.name(), None);
        }
        let fall = self.fall_in(hour);
        let name = match fall.is_snow {
            _ if hour.sky.is_wet() => hour.sky.name(),
            true => "Snow",
            false => "Rain",
        };
        let fallen = if fall.is_snow { hour.snow } else { hour.water };
        (name, (fallen >= LEAST_TO_COUNT).then_some(fall.amount_with_unit))
    }

    pub fn likely_from_and_to(&self, hour: &Hour) -> Option<[String; 2]> {
        let margin = hour.margin?;
        Some([hour.temp - margin, hour.temp + margin].map(|celsius| self.units.temp(celsius)))
    }

    pub fn details_read_aloud(&self, hour: &Hour) -> String {
        let (sky, amount) = self.sky_and_amount(hour);
        let chance = hour.chance.map(|chance| format!("{} chance", percent(chance)));
        let sky = [Some(sky.to_owned()), amount, chance].into_iter().flatten().collect::<Vec<_>>().join(", ");
        let wind = format!("Wind {}", self.units.wind_with_unit(hour.wind));
        let facts = self.facts_of(hour).into_iter().map(|fact| format!("{} {}", fact.name, fact.value_with_unit()));
        let likely = self.likely_from_and_to(hour).map(|[least, most]| format!("Likely {least} to {most}"));
        let all = [self.label_of(hour), sky, wind].into_iter().chain(facts).chain(likely);
        all.map(|words| format!("{words}.")).collect::<Vec<_>>().join(" ")
    }

    pub fn facts_of(&self, hour: &Hour) -> Vec<FactOfAnHour> {
        let units = self.units;
        let fact =
            |[name, name_in_short]: [&'static str; 2], value, unit| FactOfAnHour { name, name_in_short, value, unit };
        let facts = [
            hour.gust.map(|g| fact(["Gusts", "gusts"], units.wind(g), units.wind_unit())),
            Some(fact(["Humidity", "humid"], format!("{:.0}%", hour.humidity), "")),
            hour.uv.map(|uv| fact(["UV", "UV"], format!("{uv:.0}"), "")),
            hour.cloud.map(|cloud| fact(["Cloud", "cloud"], percent(cloud), "")),
            hour.dew.map(|dew| fact(["Dew point", "dew"], units.temp(dew), "")),
            hour.pressure.map(|p| fact(["Pressure", "hPa"], format!("{p:.0}"), "hPa")),
            hour.visibility.map(|v| fact(["Visibility", "sight"], units.distance(v), "")),
        ];
        facts.into_iter().flatten().take(MOST_FACTS_OF_AN_HOUR).collect()
    }

    fn daylight(&self, time: UnixSeconds) -> Detail {
        const LONGEST_POLAR_NIGHT_IN_DAYS: i64 = 200;
        let midnight = self.zone.midnight(time);
        match self.place.daylight(midnight) {
            Daylight::Between { sunrise, sunset } => {
                let minutes = (sunset - sunrise) / MINUTE;
                let share_of_a_day = (sunset - sunrise) as f32 / DAY as f32;
                detail(format!("{} h {:02}", minutes / 60, minutes % 60), Subject::Daylight, "")
                    .reaching(share_of_a_day)
            }
            Daylight::AllDay => detail("24 h".into(), Subject::Daylight, "Midnight sun").reaching(1.0),
            Daylight::Never => {
                let next = (1..LONGEST_POLAR_NIGHT_IN_DAYS)
                    .map(|day| midnight + day * DAY)
                    .find(|&day| self.place.daylight(day) != Daylight::Never);
                detail(next.map_or("None".into(), |day| self.zone.date(day)), Subject::NextSunrise, "")
            }
        }
    }

    pub fn updated(&self) -> String {
        format!("Updated {}", self.clock(self.forecast.fetched))
    }

    pub fn credit(&self) -> String {
        let updated = self.clock(self.forecast.fetched);
        format!("Forecast from {}, updated {updated}", self.forecast.source.name())
    }
}

pub fn name_of_what_falls_on(days: &[Day]) -> &'static str {
    snow_or_rain(days.iter().any(Day::is_snowy))
}

pub fn name_of_what_falls(hours: &[Hour]) -> &'static str {
    snow_or_rain(hours.iter().any(Hour::is_snowy))
}

fn snow_or_rain(is_snowy: bool) -> &'static str {
    if is_snowy { "Snow" } else { "Rain" }
}

pub fn greatest_chance_in(hours: &[Hour]) -> Option<String> {
    chance_worth_saying(hours.iter().filter_map(|hour| hour.chance).reduce(f32::max))
}

fn is_more_than_nothing(amount: &str) -> bool {
    amount.contains(|digit: char| matches!(digit, '1'..='9'))
}

fn humidity(percent: Percent) -> Detail {
    let word = match percent {
        h if h < 35.0 => "Dry",
        h if h < 65.0 => "Normal",
        h if h < 85.0 => "Damp",
        _ => "Humid",
    };
    detail(format!("{percent:.0}%"), Subject::Humidity, word).reaching(percent / 100.0)
}

fn cloud_cover(share: ZeroToOne) -> Detail {
    detail(percent(share), Subject::CloudCover, "").reaching(share)
}

fn peak_uv(hours: &[Hour]) -> Option<Detail> {
    let uv = hours.iter().filter_map(|h| h.uv).reduce(f32::max)?;
    let word = match uv.round() as i32 {
        ..=2 => "Low",
        3..=5 => "Moderate",
        6..=7 => "High",
        8..=10 => "Very high",
        _ => "Extreme",
    };
    const EXTREME: f32 = 11.0;
    Some(detail(format!("{uv:.0}"), Subject::PeakUv, word).reaching(uv / EXTREME))
}

pub fn soon(forecast: &Forecast, now: &Hour, time: UnixSeconds) -> Option<NextTwoHours> {
    const QUARTER: i64 = 15 * MINUTE;
    const QUARTERS_PER_HOUR: f32 = 4.0;
    const FEWEST_QUARTERS: usize = 4;
    const LEAST_RATE: f32 = 0.3;
    let rain = forecast.soon.as_ref()?;
    let passed = usize::try_from((time - rain.start) / QUARTER).ok()?;
    let rates: Vec<f32> = rain.amounts.get(passed..)?.iter().map(|amount| amount * QUARTERS_PER_HOUR).collect();
    if rates.len() < FEWEST_QUARTERS || rates.iter().all(|&rate| rate < LEAST_RATE) {
        return None;
    }
    let what = if matches!(now.sky, Sky::Snow) || now.temp <= 0.0 { "Snow" } else { "Rain" };
    let minutes = |quarter: usize| quarter as i64 * QUARTER / MINUTE;
    let wet = |r: &f32| *r >= LEAST_RATE;
    let sentence = if !wet(&rates[0]) {
        let begins = rates.iter().position(wet)?;
        format!("{what} in about {} minutes", minutes(begins))
    } else if let Some(ends) = rates.iter().position(|r| !wet(r)) {
        format!("{what} stops in about {} minutes", minutes(ends))
    } else {
        let (first, peak) = (rates[0], rates.iter().copied().fold(0.0, f32::max));
        let last = rates[rates.len() - 1];
        if peak > first * 1.6 && peak - first > 0.8 {
            format!("{what} getting heavier")
        } else if last < first * 0.6 {
            format!("{what} easing slowly")
        } else {
            format!("{what} for the next two hours")
        }
    };
    Some(NextTwoHours { sentence, millimetres_per_hour_by_quarter: rates })
}

pub fn problem(error: &Error, source: Source) -> String {
    match error {
        Error::Offline(_) => "The forecast could not be reached.".to_owned(),
        Error::NotCovered => format!("{} has no forecast for this place.", source.name()),
        Error::Bad(why) => format!("{} is having trouble. {why}.", source.name()),
    }
}

pub fn title_in_two_rows(title: &str) -> Vec<String> {
    let words: Vec<&str> = title.split_whitespace().collect();
    let per_row = words.len().div_ceil(2).max(1);
    words.chunks(per_row).map(|row| row.join(" ")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::RainByQuarterHour;

    fn forecast_without_hours() -> Forecast {
        Forecast {
            source: Source::OpenMeteo,
            fetched: 0,
            expires: None,
            hours: Vec::new(),
            current: None,
            soon: None,
            air: None,
            alerts: Vec::new(),
        }
    }

    fn raining(quarters: &[f32]) -> Option<String> {
        let quarters = Some(RainByQuarterHour { start: 0, amounts: quarters.to_vec() });
        let forecast = Forecast { soon: quarters, ..forecast_without_hours() };
        soon(&forecast, &Hour { temp: 9.0, ..Hour::default() }, 60).map(|soon| soon.sentence)
    }

    #[test]
    fn describes_the_next_two_hours() {
        assert_eq!(raining(&[0.0; 9]), None);
        assert_eq!(raining(&[0.0, 0.0, 0.5, 0.5, 0.5]).unwrap(), "Rain in about 30 minutes");
        assert_eq!(raining(&[0.5, 0.5, 0.5, 0.0, 0.0]).unwrap(), "Rain stops in about 45 minutes");
        assert_eq!(raining(&[0.2, 0.4, 0.9, 1.0, 1.0]).unwrap(), "Rain getting heavier");
        assert_eq!(raining(&[0.5; 9]).unwrap(), "Rain for the next two hours");
    }

    #[test]
    fn where_the_sun_sets_every_day_night_begins_and_ends_in_an_hour_that_says_so() {
        const LONDON_NEW_YORK_AND_SYDNEY: [(f64, f64, &str); 3] = [
            (51.51, -0.13, "Europe/London"),
            (40.71, -74.01, "America/New_York"),
            (-33.87, 151.21, "Australia/Sydney"),
        ];
        const HOURS_IN_A_YEAR: i64 = 365 * 24;
        const START_OF_2026: UnixSeconds = 1_767_225_600;
        let hours = (0..48).map(|i| Hour { time: START_OF_2026 + i * HOUR, ..Hour::default() }).collect();
        let forecast = Forecast { hours, ..forecast_without_hours() };
        let script = Script::default();
        for (lat, lon, zone_name) in LONDON_NEW_YORK_AND_SYDNEY {
            let [name, area, country_code] = [const { String::new() }; 3];
            let zone_name = zone_name.to_owned();
            let place = Place { name, area, country_code, lat, lon, zone_name, follows_the_phone: false };
            let report = Report::new(&place, &forecast, &script, Units::default(), START_OF_2026);
            for time in (0..HOURS_IN_A_YEAR).map(|i| START_OF_2026 + i * HOUR) {
                let [is_night, will_be_night] =
                    [time, time + HOUR].map(|time| report.is_between_sunset_and_sunrise(time));
                let suns = report.suns(time, time + HOUR);
                let turns = suns.iter().map(|sun| sun.is_sunset);
                let expected = (is_night != will_be_night).then_some(will_be_night);
                assert!(turns.eq(expected), "{} at {time}: {is_night}, then {will_be_night}", place.zone_name);
            }
        }
    }

    #[test]
    fn the_title_of_a_warning_takes_at_most_two_rows() {
        assert_eq!(title_in_two_rows("Tornado Warning"), ["Tornado", "Warning"]);
        assert_eq!(title_in_two_rows("Extreme Cold Warning Now"), ["Extreme Cold", "Warning Now"]);
        assert!(title_in_two_rows("A very long name of a warning").len() == 2);
    }
}
