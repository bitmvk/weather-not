//! What there is to say about the weather at a place, ready to be drawn: the numbers, and the words
//! that go with them. Every design draws the same report, so none of them works anything out, and
//! nothing here knows what it will look like.

use crate::barry::{Scene, Script, lines};
use crate::net::Error;
use crate::place::{Place, Zone};
use crate::units::{Units, compass};
use crate::weather::{Air, Alert, Day, Forecast, HOUR, Hour, Sky, Source, sun};
use std::rc::Rc;

/// What stands at the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Headline<'a> {
    /// Barry's line, by its rows, and his remark.
    Barry(&'a [String], &'a str),
    /// A severe official warning, which goes before any joke: its name, and what to make of it. Set it
    /// in plain letters.
    Warning(&'a str, &'a str),
}

/// A detail: its value, its name, and a word about it, which may be empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    pub value: String,
    pub name: &'static str,
    pub note: String,
}

fn detail(value: String, name: &'static str, note: impl Into<String>) -> Detail {
    Detail { value, name, note: note.into() }
}

/// Rain in the next two hours.
#[derive(Clone, Debug, PartialEq)]
pub struct Soon {
    pub sentence: String,
    /// How hard it falls every quarter of an hour, in mm per hour.
    pub rates: Vec<f32>,
}

/// What an hour has to say about rain or snow.
pub struct Fall {
    pub is_snow: bool,
    /// With its unit.
    pub amount: String,
    pub chance: Option<String>,
}

pub struct Report<'a> {
    pub place: &'a Place,
    pub forecast: &'a Rc<Forecast>,
    pub script: &'a Script,
    pub units: Units,
    pub zone: Zone,
    /// Unix seconds.
    pub time: i64,
    pub now: Hour,
    /// The sun's height in degrees, and whether it is climbing.
    pub sun: (f32, bool),
    pub scene: Scene,
    /// The next 24 hours. The first has the temperature of now.
    pub ahead: Vec<Hour>,
    pub days: Vec<Day>,
    /// The highest and the lowest temperature of the next 24 hours.
    pub high: f32,
    pub low: f32,
    /// Nothing when it stays dry, or when the source has no such detail.
    pub soon: Option<Soon>,
}

impl<'a> Report<'a> {
    pub fn new(place: &'a Place, forecast: &'a Rc<Forecast>, script: &'a Script, units: Units, time: i64) -> Self {
        let zone = place.zone();
        let now = forecast.at(time);
        let sun = sun::height(place.lat, place.lon, time);
        let next = &forecast.hours[forecast.next_day(time)];
        let scene = Scene::read(&now, next, sun.0 < -3.0);
        let high = next.iter().map(|h| h.temp).fold(now.temp, f32::max);
        let low = next.iter().map(|h| h.temp).fold(now.temp, f32::min);
        let mut ahead = next.to_vec();
        (ahead[0].temp, ahead[0].feels) = (now.temp, now.feels);
        let days = forecast.days(&zone, time);
        let soon = soon(forecast, &now, time);
        Report { place, forecast, script, units, zone, time, now, sun, scene, ahead, days, high, low, soon }
    }

    pub fn headline(&self) -> Headline<'a> {
        match self.warning() {
            Some(alert) => Headline::Warning(&alert.title, lines::SERIOUS),
            None => Headline::Barry(&self.script.head, &self.script.tail),
        }
    }

    /// A severe warning, while which Barry keeps quiet.
    pub fn warning(&self) -> Option<&'a Alert> {
        self.forecast.alerts.iter().find(|alert| alert.severe)
    }

    /// The first warning that is not severe, when no other one is.
    pub fn advisory(&self) -> Option<&'a Alert> {
        self.forecast.alerts.first().filter(|_| self.warning().is_none())
    }

    /// Barry's comment on the next 24 hours, if he may speak.
    pub fn about_hours(&self) -> Option<&'a str> {
        self.warning().is_none().then_some(&self.script.hours)
    }

    /// Barry's comment on the week, if he may speak.
    pub fn about_week(&self) -> Option<&'a str> {
        self.warning().is_none().then_some(&self.script.week)
    }

    /// `9 km/h south west wind`
    pub fn wind(&self, speed: f32, from: f32) -> String {
        format!("{} {} {} wind", self.units.wind(speed), self.units.wind_unit(), compass(from))
    }

    /// The hours of a day.
    pub fn hours_of(&self, day: &Day) -> &'a [Hour] {
        &self.forecast.hours[day.hours.clone()]
    }

    /// Sunrises and sunsets between two times: when, and whether it is a sunset.
    pub fn suns(&self, from: i64, to: i64) -> Vec<(i64, bool)> {
        let first = self.zone.midnight(from);
        let mut suns = Vec::new();
        for midnight in [first, first + 24 * HOUR] {
            if let sun::Sun::Rises { rise, set } = sun::day(self.place.lat, self.place.lon, midnight) {
                suns.extend([(rise, false), (set, true)].into_iter().filter(|(time, _)| (from..to).contains(time)));
            }
        }
        suns
    }

    // Hours

    /// `Now`, or when it starts.
    pub fn name_of(&self, hour: &Hour) -> String {
        if (hour.time..hour.time + HOUR).contains(&self.time) {
            "Now".to_owned()
        } else {
            self.units.clock(self.zone.hour(hour.time))
        }
    }

    /// The chance of rain in one of `hours`, or the amount for a source without percentages. Empty when
    /// it stays dry.
    pub fn rain_of(&self, hour: &Hour, hours: &[Hour]) -> String {
        let has_chance = hours.iter().any(|h| h.chance.is_some());
        let rain = match hour.chance {
            Some(chance) if chance >= 0.05 && hour.wetness() > 0.0 => format!("{:.0}%", chance * 100.0),
            None if !has_chance && hour.water >= 0.05 => {
                self.units.rain(hour.water).replace(" mm", "").replace(" in", "")
            }
            _ => String::new(),
        };
        // Too little to show in these units.
        if rain.contains(|c: char| matches!(c, '1'..='9')) { rain } else { String::new() }
    }

    /// Whether the sun is down in the middle of an hour.
    pub fn is_dark(&self, hour: &Hour) -> bool {
        sun::height(self.place.lat, self.place.lon, hour.time + HOUR / 2).0 < 0.0
    }

    // Days

    /// `Today`, or the first three letters of the day's name.
    pub fn short_name(&self, index: usize) -> &'static str {
        if index == 0 { "Today" } else { &self.day_name(index)[..3] }
    }

    pub fn day_name(&self, index: usize) -> &'static str {
        self.zone.weekday(self.days[index].start + 12 * HOUR)
    }

    /// `24 Dec`
    pub fn date_of(&self, index: usize) -> String {
        self.zone.date(self.days[index].start + 12 * HOUR)
    }

    /// `today`, `tomorrow` or `in 3 days`
    pub fn away(&self, index: usize) -> String {
        match index {
            0 => "today".to_owned(),
            1 => "tomorrow".to_owned(),
            days => format!("in {days} days"),
        }
    }

    /// The chance of rain on a day, or the amount for a source without percentages. Empty when it stays
    /// dry.
    pub fn rain_on(&self, day: &Day) -> String {
        match day.chance {
            Some(chance) if chance >= 0.05 => format!("{:.0}%", chance * 100.0),
            None if day.water >= 0.5 && self.units == Units::American => format!("{:.1}\"", day.water / 25.4),
            None if day.water >= 0.5 => format!("{:.0} mm", day.water),
            _ => String::new(),
        }
    }

    /// `Rain, 3.2 mm, 80% chance`, or `Dry`
    pub fn fall_on(&self, day: &Day) -> String {
        let chance = day.chance.map_or(String::new(), |c| format!(", {:.0}% chance", c * 100.0));
        if day.snow >= 1.0 {
            format!("Snow, {}{chance}", self.units.snow(day.snow))
        } else if day.is_wet() {
            format!("Rain, {}{chance}", self.units.rain(day.water))
        } else {
            "Dry".to_owned()
        }
    }

    /// `Sun from 07:12 to 16:40`
    pub fn sun_on(&self, day: &Day) -> String {
        match sun::day(self.place.lat, self.place.lon, day.start) {
            sun::Sun::Rises { rise, set } => {
                let clock = |time| self.units.clock(self.zone.hour(time));
                format!("Sun from {} to {}", clock(rise), clock(set))
            }
            sun::Sun::Up => "The sun never sets".to_owned(),
            sun::Sun::Down => "The sun never rises".to_owned(),
        }
    }

    // Details

    /// Six details about now. Sources differ in what they publish, so these are the first six that are
    /// known.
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
            details.push(detail(units.temp(dew), "Dew point", feel));
        }
        details.extend(peak_uv(&self.ahead));
        if let Some(air) = self.forecast.air {
            let (Air::European(index) | Air::American(index)) = air;
            details.push(detail(air.word().into(), "Air quality", format!("{index:.0}")));
        }
        if let Some(pressure) = now.pressure {
            let later = self.ahead.get(3).and_then(|h| h.pressure).unwrap_or(pressure) - pressure;
            let trend = if later > 0.8 {
                "Rising"
            } else if later < -0.8 {
                "Falling"
            } else {
                "Steady"
            };
            details.push(detail(format!("{pressure:.0} hPa"), "Pressure", trend));
        }
        if let Some(km) = now.visibility {
            let word = match km {
                km if km < 1.0 => "Fog",
                km if km < 5.0 => "Poor",
                km if km < 15.0 => "Fair",
                _ => "Clear",
            };
            details.push(detail(units.distance(km), "Visibility", word));
        }
        if let Some(gust) = now.gust {
            details.push(detail(units.wind(gust), "Gusts now", units.wind_unit()));
        }
        if let Some(cloud) = now.cloud {
            details.push(detail(format!("{:.0}%", cloud * 100.0), "Cloud cover", ""));
        }
        details.push(self.daylight(self.time));
        details.push(detail(units.wind(now.wind), "Wind now", units.wind_unit()));
        details.truncate(6);
        details
    }

    /// Six details about a day, again the first that are known.
    pub fn details_of(&self, day: &Day) -> Vec<Detail> {
        let (units, hours) = (self.units, self.hours_of(day));
        let known = |value: fn(&Hour) -> Option<f32>| hours.iter().filter_map(value).collect::<Vec<_>>();
        let mean = |value: fn(&Hour) -> Option<f32>| {
            let values = known(value);
            (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32)
        };
        let gust = known(|h| h.gust).into_iter().reduce(f32::max);
        let details = [
            mean(|h| Some(h.humidity)).map(humidity),
            peak_uv(hours),
            gust.map(|g| detail(units.wind(g), "Top gust", units.wind_unit())),
            Some(self.daylight(day.start)),
            mean(|h| h.cloud).map(|c| detail(format!("{:.0}%", c * 100.0), "Cloud cover", "")),
            mean(|h| h.margin).map(|m| detail(units.margin(m), "Likely range", "")),
            mean(|h| h.pressure).map(|p| detail(format!("{p:.0} hPa"), "Pressure", "")),
            mean(|h| h.dew).map(|d| detail(units.temp(d), "Dew point", "")),
            Some(detail(units.wind(day.wind), "Strongest wind", units.wind_unit())),
            Some(detail(units.rain(day.water), "Rain and snow", "")),
        ];
        details.into_iter().flatten().take(6).collect()
    }

    /// The rain or snow in an hour.
    pub fn fall_in(&self, hour: &Hour) -> Fall {
        let units = self.units;
        let is_snow = hour.snow >= 0.05 || hour.sky == Sky::Snow;
        let amount = if is_snow && hour.snow >= 0.05 {
            units.snow(hour.snow)
        } else if !is_snow && hour.water >= 0.05 {
            units.rain(hour.water)
        } else {
            let unit = match (units == Units::American, is_snow) {
                (true, _) => "in",
                (false, true) => "cm",
                (false, false) => "mm",
            };
            format!("0 {unit}")
        };
        Fall { is_snow, amount, chance: hour.chance.map(|c| format!("{:.0}%", c * 100.0)) }
    }

    /// Up to five more facts about an hour, a short name and a value each: the first that are known.
    pub fn facts_of(&self, hour: &Hour) -> Vec<(&'static str, String)> {
        let units = self.units;
        let facts = [
            hour.gust.map(|g| ("gusts", units.wind(g))),
            Some(("humid", format!("{:.0}%", hour.humidity))),
            hour.uv.map(|uv| ("UV", format!("{uv:.0}"))),
            hour.cloud.map(|c| ("cloud", format!("{:.0}%", c * 100.0))),
            hour.dew.map(|dew| ("dew", units.temp(dew))),
            hour.pressure.map(|p| ("hPa", format!("{p:.0}"))),
            hour.visibility.map(|v| ("sight", units.distance(v))),
        ];
        facts.into_iter().flatten().take(5).collect()
    }

    /// Length of the day, or the next sunrise during a polar night.
    fn daylight(&self, time: i64) -> Detail {
        let (place, midnight) = (self.place, self.zone.midnight(time));
        match sun::day(place.lat, place.lon, midnight) {
            sun::Sun::Rises { rise, set } => {
                let minutes = (set - rise) / 60;
                detail(format!("{} h {:02}", minutes / 60, minutes % 60), "Daylight", "")
            }
            sun::Sun::Up => detail("24 h".into(), "Daylight", "Midnight sun"),
            sun::Sun::Down => {
                let next = (1..200)
                    .map(|day| midnight + day * 24 * HOUR)
                    .find(|&day| sun::day(place.lat, place.lon, day) != sun::Sun::Down);
                detail(next.map_or("None".into(), |day| self.zone.date(day)), "Next sunrise", "")
            }
        }
    }

    /// Whose forecast it is and from when.
    pub fn credit(&self) -> String {
        let updated = self.units.clock(self.zone.hour(self.forecast.fetched));
        format!("Forecast from {}, updated {updated}", self.forecast.source.name())
    }
}

fn humidity(percent: f32) -> Detail {
    let word = match percent {
        h if h < 35.0 => "Dry",
        h if h < 65.0 => "Normal",
        h if h < 85.0 => "Damp",
        _ => "Humid",
    };
    detail(format!("{percent:.0}%"), "Humidity", word)
}

/// The strongest sun in some hours, if the source knows.
fn peak_uv(hours: &[Hour]) -> Option<Detail> {
    let uv = hours.iter().filter_map(|h| h.uv).reduce(f32::max)?;
    let word = match uv.round() as i32 {
        ..=2 => "Low",
        3..=5 => "Moderate",
        6..=7 => "High",
        8..=10 => "Very high",
        _ => "Extreme",
    };
    Some(detail(format!("{uv:.0}"), "Peak UV", word))
}

/// A sentence about rain in the next two hours, and how hard it will fall.
pub fn soon(forecast: &Forecast, now: &Hour, time: i64) -> Option<Soon> {
    let (start, quarters) = forecast.soon.as_ref()?;
    let passed = usize::try_from((time - start) / 900).ok()?;
    let rates: Vec<f32> = quarters.get(passed..)?.iter().map(|q| q * 4.0).collect();
    if rates.len() < 4 || rates.iter().all(|&r| r < 0.3) {
        return None;
    }
    let what = if matches!(now.sky, Sky::Snow) || now.temp <= 0.0 { "Snow" } else { "Rain" };
    let minutes = |quarter: usize| quarter * 15;
    let wet = |r: &f32| *r >= 0.3;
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
    Some(Soon { sentence, rates })
}

/// What went wrong, in plain words.
pub fn problem(error: &Error, source: Source) -> String {
    match error {
        Error::Offline(_) => "The forecast could not be reached.".to_owned(),
        Error::NotCovered => format!("{} has no forecast for this place.", source.name()),
        Error::Bad(why) => format!("{} is having trouble. {why}.", source.name()),
    }
}

/// Breaks a warning's name into at most two rows.
pub fn in_rows(title: &str) -> Vec<String> {
    let words: Vec<&str> = title.split_whitespace().collect();
    let per_row = words.len().div_ceil(2).max(1);
    words.chunks(per_row).map(|row| row.join(" ")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raining(quarters: &[f32]) -> Option<String> {
        let forecast = Forecast {
            source: Source::OpenMeteo,
            fetched: 0,
            expires: None,
            hours: Vec::new(),
            current: None,
            soon: Some((0, quarters.to_vec())),
            air: None,
            alerts: Vec::new(),
        };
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
    fn warnings_fit_in_three_rows() {
        assert_eq!(in_rows("Tornado Warning"), ["Tornado", "Warning"]);
        assert_eq!(in_rows("Extreme Cold Warning Now"), ["Extreme Cold", "Warning Now"]);
        assert!(in_rows("A very long name of a warning").len() <= 3);
    }
}
