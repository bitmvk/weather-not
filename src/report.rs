use crate::barry::{Conditions, Scene, Spoken, lines};
use crate::net::Error;
use crate::place::{Place, Zone};
use crate::shown::{Fact, PlaceForFacts, Shown};
use crate::units::{
    Celsius, DegreesFromNorth, Extent, KilometresPerHour, Percent, Units, UnixSeconds, ZeroToOne, chance_worth_saying,
    compass, initials_of_the_compass, percent,
};
use crate::weather::moon::{Phase, share_of_the_moon_that_is_lit};
use crate::weather::sun::{Daylight, SunHeight};
use crate::weather::{Alert, DAY, Day, Forecast, HOUR, Hour, MINUTE, Sky, Source};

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
    Moon,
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
            Subject::Moon => "Moon",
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
    pub fn value_with_unit(&self) -> String {
        match self.subject {
            Subject::GustsNow | Subject::TopGust | Subject::WindNow | Subject::StrongestWind => {
                format!("{} {}", self.value, self.note)
            }
            _ => self.value.clone(),
        }
    }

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
        with_its_unit(&self.value, self.unit)
    }

    pub fn in_words(&self) -> String {
        format!("{} {}", self.name, self.value_with_unit())
    }
}

fn with_its_unit(value: &str, unit: &str) -> String {
    format!("{value} {unit}").trim_end().to_owned()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub fact: Fact,
    pub head: &'static str,
    pub values: Vec<String>,
    head_is_its_unit: bool,
}

impl Column {
    pub fn has_nothing_to_say(&self) -> bool {
        self.values.iter().all(String::is_empty)
    }

    pub fn value_that_needs_no_head(&self, row: usize) -> String {
        let value = &self.values[row];
        match self.head_is_its_unit {
            _ if value.is_empty() => String::new(),
            true => format!("{value} {}", self.head),
            false => format!("{} {value}", self.head),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FactOnAWidget {
    pub in_full: String,
    pub in_short: String,
    pub read_aloud: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FactBesideTheTemperature {
    pub name: &'static str,
    pub value: String,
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
    pub script: &'a Spoken,
    pub units: Units,
    pub shown: &'a Shown,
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
    pub fn new(
        place: &'a Place,
        forecast: &'a Forecast,
        script: &'a Spoken,
        units: Units,
        shown: &'a Shown,
        time: UnixSeconds,
    ) -> Self {
        let zone = place.zone();
        let Conditions { now, ahead, temperatures_ahead, sun, scene, .. } = Conditions::over(place, forecast, time);
        let Extent { least: low, most: high } = temperatures_ahead;
        let days = forecast.days(&zone, time);
        let soon = soon(forecast, &now, time);
        Report { place, forecast, script, units, shown, zone, time, now, sun, scene, ahead, days, high, low, soon }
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

    pub fn sky_and_fall_of(&self, hour: &Hour) -> [String; 2] {
        let fall = self.fall_in(hour);
        let likely = self.likely_range_of(hour);
        let likely = likely.map_or(String::new(), |fact| format!(", {} {}", fact.name_in_short, fact.value));
        let chance = fall.chance.as_ref().map_or(String::new(), |chance| format!(", {chance} chance"));
        [format!("{}{likely}", hour.sky.name()), format!("{} of {}{chance}", fall.amount_with_unit, fall.name())]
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

    fn rain_of(&self, hour: &Hour, hours: &[Hour]) -> Option<String> {
        const LEAST_WATER: f32 = 0.05;
        let source_gives_chances = hours.iter().any(|h| h.chance.is_some());
        match hour.chance {
            Some(_) if hour.wetness() > 0.0 => chance_worth_saying(hour.chance),
            None if !source_gives_chances && hour.water >= LEAST_WATER => {
                self.units.rain_rounded(hour.water).if_more_than_nothing()
            }
            _ => None,
        }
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
            None if day.water >= LEAST_WATER => self.units.rain_in_short_if_more_than_nothing(day.water),
            None => None,
        };
        rain.unwrap_or_default()
    }

    pub fn fall_on(&self, day: &Day) -> String {
        let chance = day.chance.map_or(String::new(), |chance| format!(", {} chance", percent(chance)));
        if day.is_snowy() || day.is_wet() {
            let (name, amount) = self.what_falls_on(day);
            format!("{name}, {amount}{chance}")
        } else {
            "Dry".to_owned()
        }
    }

    fn what_falls_on(&self, day: &Day) -> (&'static str, String) {
        let amount = if day.is_snowy() { self.units.snow(day.snow) } else { self.units.rain(day.water) };
        (snow_or_rain(day.is_snowy()), amount)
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

    pub fn value_right_now(&self, place: PlaceForFacts, fact: Fact) -> Option<String> {
        match place {
            PlaceForFacts::TheHours | PlaceForFacts::AnOpenHour => {
                let is_given = |hour| self.value_at(fact, hour).is_some();
                self.ahead.iter().any(is_given).then(|| self.value_of_this_hour(fact))
            }
            PlaceForFacts::BelowTheWeek => self.detail_of_now(fact).map(|detail| detail.value_with_unit()),
            PlaceForFacts::ADaysPage => {
                self.detail_of_a_day(fact, self.days.first()?).map(|detail| detail.value_with_unit())
            }
        }
    }

    fn value_of_this_hour(&self, fact: Fact) -> String {
        let value = self.value_at(fact, &self.ahead[0]);
        value.map(|(value, unit)| with_its_unit(&value, unit)).unwrap_or_default()
    }

    pub fn details(&self) -> Vec<Detail> {
        self.shown.known_facts(PlaceForFacts::BelowTheWeek, |fact| self.detail_of_now(fact))
    }

    fn detail_of_now(&self, fact: Fact) -> Option<Detail> {
        let subject = subject_of_a_card(fact, PlaceForFacts::BelowTheWeek)?;
        let (units, now) = (self.units, &self.now);
        match fact {
            Fact::Humidity => Some(humidity(subject, now.humidity)),
            Fact::DewPoint => now.dew.map(|dew| {
                let feel = match dew {
                    d if d < 10.0 => "Crisp",
                    d if d < 16.0 => "Pleasant",
                    d if d < 21.0 => "Sticky",
                    _ => "Swampy",
                };
                detail(units.temp(dew), subject, feel)
            }),
            Fact::Uv => peak_uv(subject, &self.ahead),
            Fact::AirQuality => self.forecast.air.map(|air| {
                detail(air.word().into(), subject, format!("{:.0}", air.index())).reaching(air.share_of_the_worst())
            }),
            Fact::Pressure => now.pressure.map(|pressure| {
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
                detail(units.pressure(pressure), subject, trend)
            }),
            Fact::Visibility => now.visibility.map(|km| {
                let word = match km {
                    km if km < 1.0 => "Fog",
                    km if km < 5.0 => "Poor",
                    km if km < 15.0 => "Fair",
                    _ => "Clear",
                };
                detail(units.distance(km), subject, word)
            }),
            Fact::Gusts => now.gust.map(|gust| detail(units.wind(gust), subject, units.wind_unit())),
            Fact::Cloud => now.cloud.map(|share| cloud_cover(subject, share)),
            Fact::Daylight => Some(self.daylight(subject, self.time)),
            Fact::Moon => Some(self.moon(subject, self.time)),
            Fact::Wind => Some(detail(units.wind(now.wind), subject, units.wind_unit())),
            Fact::FeelsLike | Fact::ChanceOfRain | Fact::AmountOfRain | Fact::LikelyRange => None,
        }
    }

    pub fn details_of(&self, day: &Day) -> Vec<Detail> {
        self.shown.known_facts(PlaceForFacts::ADaysPage, |fact| self.detail_of_a_day(fact, day))
    }

    fn detail_of_a_day(&self, fact: Fact, day: &Day) -> Option<Detail> {
        let subject = subject_of_a_card(fact, PlaceForFacts::ADaysPage)?;
        let (units, hours) = (self.units, self.forecast.hours_of(day));
        let known = |value: fn(&Hour) -> Option<f32>| hours.iter().filter_map(value).collect::<Vec<_>>();
        let mean = |value: fn(&Hour) -> Option<f32>| {
            let values = known(value);
            (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32)
        };
        match fact {
            Fact::Humidity => mean(|h| Some(h.humidity)).map(|percent| humidity(subject, percent)),
            Fact::Uv => peak_uv(subject, hours),
            Fact::Gusts => {
                let gust = known(|h| h.gust).into_iter().reduce(f32::max);
                gust.map(|g| detail(units.wind(g), subject, units.wind_unit()))
            }
            Fact::Daylight => Some(self.daylight(subject, day.start)),
            Fact::Moon => Some(self.moon(subject, day.start)),
            Fact::Cloud => mean(|h| h.cloud).map(|share| cloud_cover(subject, share)),
            Fact::LikelyRange => mean(|h| h.margin).map(|m| detail(units.margin(m), subject, "")),
            Fact::Pressure => mean(|h| h.pressure).map(|p| detail(units.pressure(p), subject, "")),
            Fact::DewPoint => mean(|h| h.dew).map(|d| detail(units.temp(d), subject, "")),
            Fact::Wind => Some(detail(units.wind(day.wind), subject, units.wind_unit())),
            Fact::AmountOfRain => Some(detail(units.rain(day.water), subject, "")),
            Fact::FeelsLike | Fact::ChanceOfRain | Fact::Visibility | Fact::AirQuality => None,
        }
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

    pub fn likely_range_of(&self, hour: &Hour) -> Option<FactOfAnHour> {
        self.fact_of_an_hour(Fact::LikelyRange, hour)
    }

    pub fn facts_and_likely_range_of(&self, hour: &Hour) -> impl Iterator<Item = FactOfAnHour> {
        self.facts_of(hour).into_iter().chain(self.likely_range_of(hour))
    }

    pub fn details_read_aloud(&self, hour: &Hour) -> String {
        let (sky, amount) = self.sky_and_amount(hour);
        let chance = hour.chance.map(|chance| format!("{} chance", percent(chance)));
        let sky = [Some(sky.to_owned()), amount, chance].into_iter().flatten().collect::<Vec<_>>().join(", ");
        let wind = format!("Wind {}", self.units.wind_with_unit(hour.wind));
        let is_said_already = |fact: &&Fact| matches!(fact, Fact::FeelsLike | Fact::Wind);
        let known = PlaceForFacts::AnOpenHour.facts_from_the_most_usual_on().iter();
        let known = known.filter(|fact| !is_said_already(fact)).filter_map(|&fact| self.fact_of_an_hour(fact, hour));
        let facts = known.map(|fact| fact.in_words());
        let likely = self.likely_range_of(hour).map(|fact| fact.in_words());
        let all = [self.label_of(hour), sky, wind].into_iter().chain(facts).chain(likely);
        all.map(|words| format!("{words}.")).collect::<Vec<_>>().join(" ")
    }

    pub fn facts_of(&self, hour: &Hour) -> Vec<FactOfAnHour> {
        self.shown.known_facts(PlaceForFacts::AnOpenHour, |fact| self.fact_of_an_hour(fact, hour))
    }

    pub fn most_facts_in_any_of(&self, hours: &[Hour]) -> usize {
        hours.iter().map(|hour| self.facts_of(hour).len()).max().unwrap_or(0)
    }

    fn fact_of_an_hour(&self, fact: Fact, hour: &Hour) -> Option<FactOfAnHour> {
        let [name, name_in_short] = names_in_an_open_hour(fact, self.units)?;
        let (value, unit) = self.value_at(fact, hour)?;
        Some(FactOfAnHour { name, name_in_short, value, unit })
    }

    fn value_at(&self, fact: Fact, hour: &Hour) -> Option<(String, &'static str)> {
        let units = self.units;
        let without_a_unit = |value| Some((value, ""));
        match fact {
            Fact::Gusts => Some((units.wind(hour.gust?), units.wind_unit())),
            Fact::Humidity => without_a_unit(format!("{:.0}%", hour.humidity)),
            Fact::Uv => without_a_unit(format!("{:.0}", hour.uv?)),
            Fact::Cloud => without_a_unit(percent(hour.cloud?)),
            Fact::DewPoint => without_a_unit(units.temp(hour.dew?)),
            Fact::Pressure => Some((units.pressure_number(hour.pressure?), units.pressure_unit())),
            Fact::Visibility => without_a_unit(units.distance(hour.visibility?)),
            Fact::Wind => Some((units.wind(hour.wind), units.wind_unit())),
            Fact::FeelsLike => without_a_unit(units.temp(hour.feels)),
            Fact::ChanceOfRain => without_a_unit(hour.chance.map_or_else(|| units.rain(hour.water), percent)),
            Fact::AmountOfRain => Some((units.rain_number(hour.water), units.rain_unit())),
            Fact::LikelyRange => without_a_unit(units.margin(hour.margin?)),
            Fact::AirQuality | Fact::Daylight | Fact::Moon => None,
        }
    }

    pub fn columns(&self, hours: &[Hour]) -> Vec<Column> {
        self.shown.known_facts(PlaceForFacts::TheHours, |fact| self.column(fact, hours))
    }

    fn column(&self, fact: Fact, hours: &[Hour]) -> Option<Column> {
        let units = self.units;
        let (name, unit) = (|name| (name, false), |unit| (unit, true));
        let (head, head_is_its_unit) = match fact {
            Fact::FeelsLike => name("Feels"),
            Fact::ChanceOfRain => name(name_of_what_falls(hours)),
            Fact::AmountOfRain => unit(units.rain_unit()),
            Fact::Wind => unit(units.wind_unit()),
            Fact::Gusts => name("Gusts"),
            Fact::Humidity => name("Hum"),
            Fact::DewPoint => name("Dew"),
            Fact::Uv => name("UV"),
            Fact::Cloud => name("Cloud"),
            Fact::Pressure => unit(units.pressure_unit()),
            Fact::Visibility => unit(units.distance_unit()),
            Fact::LikelyRange => name("Likely"),
            Fact::AirQuality | Fact::Daylight | Fact::Moon => return None,
        };
        let value = |hour: &Hour| {
            let (value, _) = self.value_at(fact, hour)?;
            Some(match fact {
                Fact::ChanceOfRain => self.rain_of(hour, hours),
                Fact::AmountOfRain => units.rain_rounded(hour.water).if_more_than_nothing(),
                Fact::Visibility => hour.visibility.map(|distance| units.distance_number(distance)),
                _ => Some(value),
            })
        };
        let values: Vec<Option<Option<String>>> = hours.iter().map(value).collect();
        let is_known = values.iter().any(Option::is_some);
        let values = values.into_iter().map(|value| value.flatten().unwrap_or_default()).collect();
        is_known.then_some(Column { fact, head, values, head_is_its_unit })
    }

    pub fn fact_under_an_hour(&self, fact: Fact, hour: &Hour) -> Option<FactOnAWidget> {
        let units = self.units;
        match fact {
            Fact::AmountOfRain => {
                let fall = self.fall_in(hour);
                let (number, unit) = if fall.is_snow {
                    (units.snow_rounded(hour.snow), units.snow_unit())
                } else {
                    (units.rain_rounded_where_room_is_short(hour.water), units.rain_unit())
                };
                let number = number.if_more_than_nothing()?;
                let read_aloud = format!("{} of {}", fall.amount_with_unit, fall.name());
                Some(FactOnAWidget { in_full: format!("{number} {unit}"), in_short: number, read_aloud })
            }
            Fact::Wind => Some(self.wind_on_a_widget(hour.wind, hour.wind_from)),
            Fact::Uv => uv_on_a_widget(hour.uv),
            _ => chance_on_a_widget(hour.chance),
        }
    }

    pub fn fact_under_a_day(&self, fact: Fact, day: &Day) -> Option<FactOnAWidget> {
        match fact {
            Fact::AmountOfRain => {
                let (name, amount_in_full) = self.what_falls_on(day);
                let amount = if day.is_snowy() {
                    self.units.snow_rounded(day.snow).if_more_than_nothing().map(|_| amount_in_full.clone())
                } else {
                    self.units.rain_in_short_if_more_than_nothing(day.water)
                }?;
                let read_aloud = format!("{amount_in_full} of {}", name.to_lowercase());
                Some(FactOnAWidget { in_full: amount.clone(), in_short: amount, read_aloud })
            }
            Fact::Wind => Some(self.wind_on_a_widget(day.wind, day.wind_from)),
            Fact::Uv => uv_on_a_widget(greatest_uv(self.forecast.hours_of(day))),
            _ => chance_on_a_widget(day.chance),
        }
    }

    pub fn fact_beside_the_temperature(&self, fact: Fact) -> Option<FactBesideTheTemperature> {
        let (units, now, today) = (self.units, &self.now, self.days.first()?);
        let (name, value) = match fact {
            Fact::FeelsLike => ("Feels", units.temp(now.feels)),
            Fact::ChanceOfRain => ("Rain", percent(today.chance?)),
            Fact::AmountOfRain if today.is_snowy() => self.what_falls_on(today),
            Fact::AmountOfRain => ("Rain", units.rain_in_short(today.water)),
            Fact::Wind => ("Wind", wind_with_initials(units, now.wind, now.wind_from)),
            Fact::Uv => ("UV", format!("{:.0}", greatest_uv(self.forecast.hours_of(today))?)),
            _ => return None,
        };
        Some(FactBesideTheTemperature { name, value })
    }

    fn wind_on_a_widget(&self, speed: KilometresPerHour, from: DegreesFromNorth) -> FactOnAWidget {
        FactOnAWidget {
            in_full: wind_with_initials(self.units, speed, from),
            in_short: self.units.wind(speed),
            read_aloud: self.wind(speed, from),
        }
    }

    fn daylight(&self, subject: Subject, time: UnixSeconds) -> Detail {
        const LONGEST_POLAR_NIGHT_IN_DAYS: i64 = 200;
        let midnight = self.zone.midnight(time);
        match self.place.daylight(midnight) {
            Daylight::Between { sunrise, sunset } => {
                let minutes = (sunset - sunrise) / MINUTE;
                let share_of_a_day = (sunset - sunrise) as f32 / DAY as f32;
                detail(format!("{} h {:02}", minutes / 60, minutes % 60), subject, "").reaching(share_of_a_day)
            }
            Daylight::AllDay => detail("24 h".into(), subject, "Midnight sun").reaching(1.0),
            Daylight::Never => {
                let next = (1..LONGEST_POLAR_NIGHT_IN_DAYS)
                    .map(|day| midnight + day * DAY)
                    .find(|&day| self.place.daylight(day) != Daylight::Never);
                detail(next.map_or("None".into(), |day| self.zone.date(day)), Subject::NextSunrise, "")
            }
        }
    }

    fn moon(&self, subject: Subject, time: UnixSeconds) -> Detail {
        let midnight = self.zone.midnight(time);
        let noon = midnight + DAY / 2;
        let next_midnight_even_when_the_clocks_change = self.zone.midnight(noon + DAY);
        let phase = Phase::on_the_day_between([midnight, next_midnight_even_when_the_clocks_change]);
        let lit = share_of_the_moon_that_is_lit(noon);
        detail(format!("{} lit", percent(lit)), subject, phase.name()).reaching(lit)
    }

    pub fn updated(&self) -> String {
        format!("Updated {}", self.clock(self.forecast.fetched))
    }

    pub fn credit(&self) -> String {
        let updated = self.clock(self.forecast.fetched);
        format!("Forecast from {}, updated {updated}", self.forecast.source.name())
    }
}

fn names_in_an_open_hour(fact: Fact, units: Units) -> Option<[&'static str; 2]> {
    Some(match fact {
        Fact::Gusts => ["Gusts", "gusts"],
        Fact::Humidity => ["Humidity", "humid"],
        Fact::Uv => ["UV", "UV"],
        Fact::Cloud => ["Cloud", "cloud"],
        Fact::DewPoint => ["Dew point", "dew"],
        Fact::Pressure => ["Pressure", units.pressure_unit()],
        Fact::Visibility => ["Visibility", "sight"],
        Fact::Wind => ["Wind", "wind"],
        Fact::FeelsLike => ["Feels like", "feels"],
        Fact::LikelyRange => ["Likely", "likely"],
        Fact::ChanceOfRain | Fact::AmountOfRain | Fact::AirQuality | Fact::Daylight | Fact::Moon => return None,
    })
}

pub fn name_of_what_falls_on(days: &[Day]) -> &'static str {
    snow_or_rain(days.iter().any(Day::is_snowy))
}

pub fn name_of_what_falls(hours: &[Hour]) -> &'static str {
    snow_or_rain(hours.iter().any(Hour::is_snowy))
}

pub fn name_of_a_fact(fact: Fact, place: PlaceForFacts) -> &'static str {
    subject_of_a_card(fact, place).map_or(fact.name(), Subject::name)
}

fn subject_of_a_card(fact: Fact, place: PlaceForFacts) -> Option<Subject> {
    let is_about_now = match place {
        PlaceForFacts::TheHours | PlaceForFacts::AnOpenHour => return None,
        PlaceForFacts::BelowTheWeek => true,
        PlaceForFacts::ADaysPage => false,
    };
    Some(match fact {
        Fact::Humidity => Subject::Humidity,
        Fact::DewPoint => Subject::DewPoint,
        Fact::Uv => Subject::PeakUv,
        Fact::AirQuality => Subject::AirQuality,
        Fact::Pressure => Subject::Pressure,
        Fact::Visibility => Subject::Visibility,
        Fact::Gusts if is_about_now => Subject::GustsNow,
        Fact::Gusts => Subject::TopGust,
        Fact::Wind if is_about_now => Subject::WindNow,
        Fact::Wind => Subject::StrongestWind,
        Fact::Cloud => Subject::CloudCover,
        Fact::Daylight => Subject::Daylight,
        Fact::LikelyRange => Subject::LikelyRange,
        Fact::AmountOfRain => Subject::RainAndSnow,
        Fact::Moon => Subject::Moon,
        Fact::FeelsLike | Fact::ChanceOfRain => return None,
    })
}

fn snow_or_rain(is_snowy: bool) -> &'static str {
    if is_snowy { "Snow" } else { "Rain" }
}

pub fn greatest_chance_in(hours: &[Hour]) -> Option<String> {
    chance_worth_saying(hours.iter().filter_map(|hour| hour.chance).reduce(f32::max))
}

fn humidity(subject: Subject, percent: Percent) -> Detail {
    let word = match percent {
        h if h < 35.0 => "Dry",
        h if h < 65.0 => "Normal",
        h if h < 85.0 => "Damp",
        _ => "Humid",
    };
    detail(format!("{percent:.0}%"), subject, word).reaching(percent / 100.0)
}

fn cloud_cover(subject: Subject, share: ZeroToOne) -> Detail {
    detail(percent(share), subject, "").reaching(share)
}

fn wind_with_initials(units: Units, speed: KilometresPerHour, from: DegreesFromNorth) -> String {
    format!("{} {}", units.wind(speed), initials_of_the_compass(from))
}

fn chance_on_a_widget(chance: Option<ZeroToOne>) -> Option<FactOnAWidget> {
    chance_worth_saying(chance).map(|chance| FactOnAWidget {
        read_aloud: format!("{chance} chance of rain"),
        in_short: chance.clone(),
        in_full: chance,
    })
}

fn uv_on_a_widget(uv: Option<f32>) -> Option<FactOnAWidget> {
    uv.map(|uv| {
        let in_full = format!("UV {uv:.0}");
        FactOnAWidget { read_aloud: in_full.clone(), in_full, in_short: format!("{uv:.0}") }
    })
}

fn greatest_uv(hours: &[Hour]) -> Option<f32> {
    hours.iter().filter_map(|hour| hour.uv).reduce(f32::max)
}

fn peak_uv(subject: Subject, hours: &[Hour]) -> Option<Detail> {
    let uv = greatest_uv(hours)?;
    let word = match uv.round() as i32 {
        ..=2 => "Low",
        3..=5 => "Moderate",
        6..=7 => "High",
        8..=10 => "Very high",
        _ => "Extreme",
    };
    const EXTREME: f32 = 11.0;
    Some(detail(format!("{uv:.0}"), subject, word).reaching(uv / EXTREME))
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
    use crate::shown::FactsToShow;
    use crate::units::SetOfUnits;
    use crate::weather::{Air, RainByQuarterHour};

    const HOURS_OF_THE_FORECAST: i64 = 72;

    fn forecast_with(hour: Hour) -> Forecast {
        Forecast {
            source: Source::OpenMeteo,
            fetched: 0,
            expires: None,
            hours: (0..HOURS_OF_THE_FORECAST).map(|i| Hour { time: i * HOUR, ..hour.clone() }).collect(),
            current: None,
            soon: None,
            air: Some(Air::European(18.0)),
            alerts: Vec::new(),
        }
    }

    fn hour_with_every_fact() -> Hour {
        Hour {
            temp: 9.0,
            feels: 6.0,
            margin: Some(1.0),
            chance: Some(0.6),
            water: 1.2,
            wind: 20.0,
            gust: Some(32.0),
            wind_from: 270.0,
            humidity: 85.0,
            dew: Some(4.0),
            uv: Some(2.0),
            cloud: Some(0.9),
            pressure: Some(998.0),
            visibility: Some(6.0),
            ..Hour::default()
        }
    }

    fn hour_with_only_what_every_source_gives() -> Hour {
        let every_fact = hour_with_every_fact();
        Hour { temp: every_fact.temp, feels: every_fact.feels, wind: 20.0, humidity: 85.0, ..Hour::default() }
    }

    fn with_a_report<T>(hour: Hour, shown: &Shown, look: impl FnOnce(&Report) -> T) -> T {
        let glasgow = crate::place::nearest_built_in_town(55.86, -4.25).unwrap();
        let (forecast, script) = (forecast_with(hour), Spoken::default());
        look(&Report::new(&glasgow, &forecast, &script, SetOfUnits::Metric.units(), shown, 600))
    }

    fn subjects(details: Vec<Detail>) -> Vec<Subject> {
        details.into_iter().map(|detail| detail.subject).collect()
    }

    fn heads(report: &Report) -> Vec<&'static str> {
        report.columns(&report.ahead).iter().map(|column| column.head).collect()
    }

    fn names_in_an_hour(report: &Report) -> Vec<&'static str> {
        report.facts_of(&report.ahead[0]).iter().map(|fact| fact.name).collect()
    }

    #[test]
    fn nothing_chosen_shows_what_alpha_41_showed() {
        use Subject::*;
        with_a_report(hour_with_every_fact(), Shown::THE_USUAL, |report| {
            assert_eq!(heads(report), ["Feels", "Rain", "km/h"]);
            assert_eq!(names_in_an_hour(report), ["Gusts", "Humidity", "UV", "Cloud", "Dew point"]);
            assert_eq!(subjects(report.details()), [Humidity, DewPoint, PeakUv, AirQuality, Pressure, Visibility]);
            let of_a_day = subjects(report.details_of(&report.days[1]));
            assert_eq!(of_a_day, [Humidity, PeakUv, TopGust, Daylight, CloudCover, LikelyRange]);
        });
    }

    #[test]
    fn nothing_chosen_shows_what_alpha_41_showed_of_a_source_that_gives_little() {
        use Subject::*;
        with_a_report(hour_with_only_what_every_source_gives(), Shown::THE_USUAL, |report| {
            assert_eq!(heads(report), ["Feels", "Rain", "km/h"]);
            assert_eq!(names_in_an_hour(report), ["Humidity"]);
            assert_eq!(subjects(report.details()), [Humidity, AirQuality, Daylight, WindNow]);
            assert_eq!(subjects(report.details_of(&report.days[1])), [Humidity, Daylight, StrongestWind, RainAndSnow]);
        });
    }

    #[test]
    fn every_fact_of_a_place_can_be_shown_and_a_source_that_lacks_it_leaves_no_hole() {
        let only = |fact| {
            let fact = FactsToShow::Chosen(vec![fact]);
            Shown {
                in_the_hours: fact.clone(),
                in_an_open_hour: fact.clone(),
                below_the_week: fact.clone(),
                on_a_days_page: fact,
            }
        };
        let shown_at = |place: PlaceForFacts, hour: Hour, fact| {
            with_a_report(hour, &only(fact), |report| match place {
                PlaceForFacts::TheHours => {
                    let columns = report.columns(&report.ahead);
                    assert!(columns.iter().all(|column| column.fact == fact && column.values.len() == 24));
                    columns.iter().filter(|column| !column.has_nothing_to_say()).count()
                }
                PlaceForFacts::AnOpenHour => report.facts_of(&report.ahead[0]).len(),
                PlaceForFacts::BelowTheWeek => report.details().len(),
                PlaceForFacts::ADaysPage => report.details_of(&report.days[1]).len(),
            })
        };
        use Fact::*;
        const NOT_FROM_EVERY_SOURCE: [Fact; 7] = [Gusts, DewPoint, Uv, Cloud, Pressure, Visibility, LikelyRange];
        for place in PlaceForFacts::ALL {
            for &fact in place.facts_from_the_most_usual_on() {
                assert_eq!(shown_at(place, hour_with_every_fact(), fact), 1, "{place:?} {fact:?}");
                let is_lacking = NOT_FROM_EVERY_SOURCE.contains(&fact);
                if is_lacking {
                    let shown = shown_at(place, hour_with_only_what_every_source_gives(), fact);
                    assert_eq!(shown, 0, "{place:?} {fact:?}");
                }
            }
        }
    }

    #[test]
    fn the_page_for_the_hours_lists_what_the_hours_show_whatever_the_source_gives() {
        let only_a_later_hour_knows = |hours: &mut [Hour]| hours[3].gust = Some(40.0);
        for hour in [hour_with_every_fact(), hour_with_only_what_every_source_gives()] {
            with_a_report(hour, Shown::THE_USUAL, |report| {
                let is_known = |fact| report.value_right_now(PlaceForFacts::TheHours, fact).is_some();
                let listed = report.shown.facts_to_choose_from(PlaceForFacts::TheHours, is_known).shown;
                let drawn: Vec<Fact> = report.columns(&report.ahead).iter().map(|column| column.fact).collect();
                assert_eq!(listed, drawn);
            });
        }
        let glasgow = crate::place::nearest_built_in_town(55.86, -4.25).unwrap();
        let (mut forecast, script) = (forecast_with(hour_with_only_what_every_source_gives()), Spoken::default());
        only_a_later_hour_knows(&mut forecast.hours);
        let report = Report::new(&glasgow, &forecast, &script, SetOfUnits::Metric.units(), Shown::THE_USUAL, 600);
        for place in [PlaceForFacts::TheHours, PlaceForFacts::AnOpenHour] {
            assert_eq!(report.value_right_now(place, Fact::Gusts).as_deref(), Some(""), "{place:?}");
            assert_eq!(report.value_right_now(place, Fact::Uv), None, "{place:?}");
        }
    }

    #[test]
    fn an_amount_that_rounds_to_nothing_is_left_out_in_every_unit() {
        let drizzle = Hour { water: 0.1, ..hour_with_every_fact() };
        let amount = |units: Units| {
            let glasgow = crate::place::nearest_built_in_town(55.86, -4.25).unwrap();
            let (forecast, script) = (forecast_with(drizzle.clone()), Spoken::default());
            let report = Report::new(&glasgow, &forecast, &script, units, Shown::THE_USUAL, 600);
            report.column(Fact::AmountOfRain, &report.ahead).unwrap().values[0].clone()
        };
        assert_eq!(amount(SetOfUnits::Metric.units()), "0.1");
        assert_eq!(amount(SetOfUnits::American.units()), "");
    }

    #[test]
    fn a_widget_calls_snow_snow() {
        let snowy = Hour { sky: Sky::Snow, snow: 0.8, water: 0.6, ..hour_with_every_fact() };
        with_a_report(snowy, Shown::THE_USUAL, |report| {
            let under_an_hour = report.fact_under_an_hour(Fact::AmountOfRain, &report.ahead[0]).unwrap();
            assert_eq!(under_an_hour.read_aloud, "0.8 cm of snow");
            assert_eq!([under_an_hour.in_full, under_an_hour.in_short], ["0.8 cm", "0.8"]);
            let under_a_day = report.fact_under_a_day(Fact::AmountOfRain, &report.days[1]).unwrap();
            assert!(under_a_day.read_aloud.ends_with("cm of snow"));
            assert_eq!(report.fact_beside_the_temperature(Fact::AmountOfRain).unwrap().name, "Snow");
        });
    }

    #[test]
    fn a_fact_on_a_widget_says_what_it_is_and_says_nothing_when_the_source_lacks_it() {
        with_a_report(hour_with_every_fact(), Shown::THE_USUAL, |report| {
            let in_an_hour = |fact| report.fact_under_an_hour(fact, &report.ahead[0]).unwrap();
            let in_full = [Fact::ChanceOfRain, Fact::AmountOfRain, Fact::Wind, Fact::Uv].map(|f| in_an_hour(f).in_full);
            assert_eq!(in_full, ["60%", "1.2 mm", "20 W", "UV 2"]);
            let in_a_day = |fact| report.fact_under_a_day(fact, &report.days[1]).unwrap().in_full;
            assert_eq!([Fact::AmountOfRain, Fact::Wind, Fact::Uv].map(in_a_day), ["29 mm", "20 W", "UV 2"]);
        });
        with_a_report(hour_with_only_what_every_source_gives(), Shown::THE_USUAL, |report| {
            for fact in [Fact::ChanceOfRain, Fact::AmountOfRain, Fact::Uv] {
                assert_eq!(report.fact_under_an_hour(fact, &report.ahead[0]), None, "{fact:?}");
                assert_eq!(report.fact_under_a_day(fact, &report.days[1]), None, "{fact:?}");
            }
            for fact in [Fact::ChanceOfRain, Fact::Uv] {
                assert_eq!(report.fact_beside_the_temperature(fact), None, "{fact:?}");
            }
        });
    }

    #[test]
    fn a_column_without_a_head_still_says_what_it_is() {
        with_a_report(hour_with_every_fact(), Shown::THE_USUAL, |report| {
            let says = |fact| report.column(fact, &report.ahead).unwrap().value_that_needs_no_head(0);
            use Fact::*;
            let words = PlaceForFacts::TheHours.facts_from_the_most_usual_on().iter().map(|&fact| says(fact));
            assert_eq!(
                words.collect::<Vec<_>>(),
                [
                    "Feels 6°",
                    "Rain 60%",
                    "20 km/h",
                    "1.2 mm",
                    "Gusts 32",
                    "Hum 85%",
                    "Dew 4°",
                    "UV 2",
                    "Cloud 90%",
                    "998 hPa",
                    "6 km",
                    "Likely ±1°"
                ]
            );
            assert_eq!(says(FeelsLike), "Feels 6°");
        });
    }

    #[test]
    fn a_screen_reader_hears_every_known_fact_of_an_hour_whatever_is_shown() {
        let nothing = Shown { in_an_open_hour: FactsToShow::Chosen(vec![]), ..Shown::default() };
        let [usual, nothing] = [Shown::THE_USUAL, &nothing].map(|shown| {
            with_a_report(hour_with_every_fact(), shown, |report| report.details_read_aloud(&report.ahead[1]))
        });
        assert_eq!(usual, nothing);
        for words in
            ["Gusts 32 km/h", "Humidity 85%", "UV 2", "Cloud 90%", "Pressure 998 hPa", "Visibility 6 km", "Likely ±1°"]
        {
            assert!(usual.contains(words), "{words} is not in {usual}");
        }
        assert_eq!(usual.matches("Wind").count(), 1, "{usual}");
    }

    fn raining(quarters: &[f32]) -> Option<String> {
        let quarters = Some(RainByQuarterHour { start: 0, amounts: quarters.to_vec() });
        let forecast = Forecast { soon: quarters, ..forecast_with(Hour::default()) };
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
        const LONDON_NEW_YORK_AND_SYDNEY: [(f64, f64); 3] = [(51.51, -0.13), (40.71, -74.01), (-33.87, 151.21)];
        const HOURS_IN_A_YEAR: i64 = 365 * 24;
        const START_OF_2026: UnixSeconds = 1_767_225_600;
        let (forecast, script) = (forecast_with(Hour::default()), Spoken::default());
        for (lat, lon) in LONDON_NEW_YORK_AND_SYDNEY {
            let town = crate::place::nearest_built_in_town(lat, lon).unwrap();
            let report = Report::new(&town, &forecast, &script, SetOfUnits::Metric.units(), Shown::THE_USUAL, 600);
            for time in (0..HOURS_IN_A_YEAR).map(|i| START_OF_2026 + i * HOUR) {
                let [is_night, will_be_night] =
                    [time, time + HOUR].map(|time| report.is_between_sunset_and_sunrise(time));
                let suns = report.suns(time, time + HOUR);
                let turns = suns.iter().map(|sun| sun.is_sunset);
                let expected = (is_night != will_be_night).then_some(will_be_night);
                assert!(turns.eq(expected), "{} at {time}: {is_night}, then {will_be_night}", town.name);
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
