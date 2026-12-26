use super::sky::Look;
use super::widget::{Tap, Widget};
use crate::report::{Headline, Report};
use crate::shown::Shown;
use crate::units::{Celsius, Extent, ZeroToOne, chance_worth_saying};
use crate::weather::{Day, Hour, Sky};
use rune::{El, el};
use std::ops::Range;

pub const ROUND: f32 = 26.0;
pub const WIDE_FROM: f32 = 220.0;
pub const SPACE_AT_THE_SIDES: f32 = 16.0;
pub const LEAST_WIDTH_OF_AN_HOUR: f32 = 46.0;
const HOURS_TOGETHER: usize = 3;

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
}

impl Part {
    pub fn chance_worth_saying(&self) -> Option<String> {
        chance_worth_saying(self.chance)
    }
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
        let part = |(i, day): (usize, &Day)| Part {
            name: self.report.short_name(i).to_owned(),
            sky: day.sky,
            is_dark: false,
            label: self.report.label_of_day(i) + &spoken(day.chance),
            chance: day.chance,
            high: day.high,
            low: Some(day.low),
            tap: Tap::Day(day.start),
        };
        self.report.days.iter().enumerate().map(part).collect()
    }

    pub fn hours(&self) -> Vec<Part> {
        let part = |(i, hour): (usize, &Hour)| {
            let name = self.report.name_of(hour);
            Part {
                label: format!("{name}, {}{}", self.report.units.temp(hour.temp), spoken(hour.chance)),
                name,
                sky: if i == 0 { self.report.now.sky } else { hour.sky },
                is_dark: self.report.is_dark(hour),
                chance: hour.chance,
                high: hour.temp,
                low: None,
                tap: Tap::Hour(hour.time),
            }
        };
        self.report.ahead.iter().enumerate().map(part).collect()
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
        let report = &self.report;
        let hours = &report.forecast.next_24_hours(report.time)[..count_of_hours];
        Extent::of(hours.iter().chain([&report.now]).map(|hour| hour.temp))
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

fn spoken(chance: Option<ZeroToOne>) -> String {
    chance_worth_saying(chance).map_or(String::new(), |chance| format!(", {chance} chance of rain"))
}
