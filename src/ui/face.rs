use super::sky::Look;
use super::widget::{Tap, Widget};
use crate::report::{FactBesideTheTemperature, FactOnAWidget, Headline, Report};
use crate::shown::{Fact, Shown};
use crate::units::{Celsius, Extent, ZeroToOne, chance_worth_saying};
use crate::weather::forecast::temperatures;
use crate::weather::{Day, Hour, Sky};
use rune::{El, el};
use std::ops::Range;

pub const ROUND: f32 = 26.0;
pub const WIDE_FROM: f32 = 220.0;
pub const SPACE_AT_THE_SIDES: f32 = 16.0;
pub const LEAST_WIDTH_OF_AN_HOUR: f32 = 46.0;
const HOURS_TOGETHER: usize = 3;
const CLEAR_OF_THE_NEXT_FACT: f32 = 6.0;

pub struct Face<'a> {
    pub widget: &'a Widget,
    pub report: Report<'a>,
    pub look: Look,
    pub size: [f32; 2],
}

pub struct Part {
    pub name: String,
    pub sky: Sky,
    pub is_dark: bool,
    pub chance: Option<ZeroToOne>,
    pub high: Celsius,
    pub low: Option<Celsius>,
    pub tap: Tap,
    pub label: String,
    pub fact: Option<FactOnAWidget>,
}

impl Part {
    pub fn has_a_fact(&self) -> bool {
        self.fact.is_some()
    }

    pub fn chance_worth_saying(&self) -> Option<String> {
        chance_worth_saying(self.chance)
    }
}

pub fn facts_as_wide_as(width_of_each: f32, parts: &[Part], width_of: impl Fn(&str) -> f32) -> Option<Vec<String>> {
    let has_something_to_say = parts.iter().any(Part::has_a_fact);
    let fits = |fact: &FactOnAWidget| width_of(&fact.in_full) + CLEAR_OF_THE_NEXT_FACT <= width_of_each;
    let fits_in_full = parts.iter().all(|part| part.fact.as_ref().is_none_or(fits));
    let form = |fact: &FactOnAWidget| if fits_in_full { fact.in_full.clone() } else { fact.in_short.clone() };
    let form = |part: &Part| part.fact.as_ref().map_or_else(String::new, form);
    has_something_to_say.then(|| parts.iter().map(form).collect())
}

pub fn temperatures_of(parts: &[Part]) -> Extent {
    Extent::of(parts.iter().flat_map(|part| [part.low.unwrap_or(part.high), part.high]))
}

impl<'a> Face<'a> {
    pub fn once_there_is_a_forecast(widget: &'a Widget, size: [f32; 2]) -> Option<Face<'a>> {
        let (place, forecast) = (widget.place.as_ref()?, widget.forecast.as_deref()?);
        let report = Report::new(place, forecast, &widget.desk.script, widget.units, Shown::THE_USUAL, widget.now);
        let look = Look::of_report(&report);
        Some(Face { widget, report, look, size })
    }

    pub fn week(&self) -> Vec<Part> {
        let part = |(i, day): (usize, &Day)| {
            let in_an_hour_or_day = |fact| self.report.fact_under_a_day(fact, day);
            Part {
                name: self.report.short_name(i).to_owned(),
                sky: day.sky,
                is_dark: false,
                label: self.report.label_of_day(i) + &self.facts_read_aloud(in_an_hour_or_day),
                chance: day.chance,
                high: day.high,
                low: Some(day.low),
                tap: Tap::Day(day.start),
                fact: in_an_hour_or_day(self.widget.choice.fact_under_every_hour_or_day()),
            }
        };
        self.report.days.iter().enumerate().map(part).collect()
    }

    pub fn hours(&self) -> Vec<Part> {
        let part = |hour: &Hour| {
            let name = self.report.name_of(hour);
            let in_an_hour_or_day = |fact| self.report.fact_under_an_hour(fact, hour);
            let facts = self.facts_read_aloud(in_an_hour_or_day);
            Part {
                label: format!("{name}, {}{facts}", self.report.units.temp(hour.temp)),
                name,
                sky: self.report.sky_measured_now_if_it_is_the_first(hour),
                is_dark: self.report.is_dark(hour),
                chance: hour.chance,
                high: hour.temp,
                low: None,
                tap: Tap::Hour(hour.time),
                fact: in_an_hour_or_day(self.widget.choice.fact_under_every_hour_or_day()),
            }
        };
        self.report.ahead.iter().map(part).collect()
    }

    fn facts_read_aloud(&self, in_an_hour_or_day: impl Fn(Fact) -> Option<FactOnAWidget>) -> String {
        let chosen = self.widget.choice.fact().filter(|fact| *fact != Fact::ChanceOfRain);
        let facts = std::iter::once(Fact::ChanceOfRain).chain(chosen).filter_map(in_an_hour_or_day);
        facts.map(|fact| format!(", {}", fact.read_aloud)).collect()
    }

    pub fn chosen_fact_beside_the_temperature(&self) -> Option<FactBesideTheTemperature> {
        self.report.fact_beside_the_temperature(self.widget.choice.fact()?)
    }

    pub fn facts_or_the_room_for_the_usual_ones(
        &self,
        width_of_each: f32,
        parts: &[Part],
        width_of: impl Fn(&str) -> f32,
    ) -> Option<Vec<String>> {
        let shows_the_usual = self.widget.choice.fact().is_none();
        let only_room = || shows_the_usual.then(|| vec![String::new(); parts.len()]);
        facts_as_wide_as(width_of_each, parts, width_of).or_else(only_room)
    }

    pub fn width_of_an_hour_with_the_chosen_fact(&self, least: f32, width_of: impl Fn(&str) -> f32) -> f32 {
        let Some(fact) = self.widget.choice.fact() else { return least };
        let facts = self.report.ahead.iter().filter_map(|hour| self.report.fact_under_an_hour(fact, hour));
        facts.map(|fact| width_of(&fact.in_full) + CLEAR_OF_THE_NEXT_FACT).fold(least, f32::max)
    }

    pub fn every_third_hour_that_fits(&self, room: f32, least_width_of_an_hour: f32) -> Vec<Part> {
        let most = self.report.ahead.len().div_ceil(HOURS_TOGETHER);
        let count = ((room / least_width_of_an_hour) as usize).clamp(1, most);
        self.hours().into_iter().step_by(HOURS_TOGETHER).take(count).collect()
    }

    pub fn taps_on_three_hours_each(&self, hours: &[Hour], area_of: impl Fn(Range<usize>) -> El) -> Vec<El> {
        self.taps_on(hours, hours.len().div_ceil(HOURS_TOGETHER), |i| i * HOURS_TOGETHER, area_of)
    }

    pub fn taps_on_equal_parts(&self, hours: &[Hour], most: usize, area_of: impl Fn(Range<usize>) -> El) -> Vec<El> {
        let hours_in_the_smallest_part = hours.len().div_ceil(most);
        let count = hours.len() / hours_in_the_smallest_part;
        self.taps_on(hours, count, |i| i * hours.len() / count, area_of)
    }

    fn taps_on(
        &self,
        hours: &[Hour],
        count: usize,
        start_of: impl Fn(usize) -> usize,
        area_of: impl Fn(Range<usize>) -> El,
    ) -> Vec<El> {
        let tap = |i: usize| {
            let from = start_of(i);
            let first = &hours[from];
            let label = format!("{}, {}", self.report.name_of(first), self.report.units.temp(first.temp));
            on_tap(area_of(from..start_of(i + 1).min(hours.len())), Tap::Hour(first.time), label)
        };
        (0..count).map(tap).collect()
    }

    pub fn is_low(&self) -> bool {
        self.size[1] < 155.0
    }

    pub fn has_room_for_a_chart(&self) -> bool {
        self.warning().is_none() || !self.is_low()
    }

    pub fn is_wide(&self) -> bool {
        self.size[0] >= WIDE_FROM
    }

    pub fn warning(&self) -> Option<&'a str> {
        match self.report.headline() {
            Headline::Warning { title, .. } => Some(title),
            Headline::Barry { .. } => None,
        }
    }

    pub fn temperatures_of_the_next(&self, count_of_hours: usize) -> Extent {
        temperatures(&self.report.ahead[..count_of_hours])
    }

    pub fn temperature_now(&self) -> String {
        self.report.units.temp(self.report.now.temp)
    }

    pub fn sheet_that_opens_the_app(&self, ground: impl FnOnce() -> El) -> El {
        let label = format!("weather not. {}, {}", self.report.place.name, self.temperature_now());
        on_tap(sheet(self.widget, self.size, ground), Tap::Open, label)
    }
}

pub fn on_tap(part: El, tap: Tap, label: String) -> El {
    part.key(tap.link()).label(label)
}

pub fn sheet(widget: &Widget, [width, height]: [f32; 2], ground: impl FnOnce() -> El) -> El {
    let page = el().size(width, height).clip_rounded(widget.corner());
    if widget.choice.see_through { page } else { page.child(ground()) }
}
