//! What every design needs to draw a widget: the weather for it, and the parts that can be tapped.

use super::sky::Look;
use super::widget::{Tap, Widget};
use crate::place::Place;
use crate::units::Units;
use crate::weather::{Day, Forecast, HOUR, Hour, Sky, sun};
use rune::{El, el};

/// How round the corners are.
pub const ROUND: f32 = 26.0;
/// What is lower than this has no room for the smaller things.
pub const LOW: f32 = 155.0;
/// What is narrower than this has no room for words beside a number.
pub const NARROW: f32 = 220.0;

/// Everything a drawing is made from.
pub struct Face<'a> {
    pub widget: &'a Widget,
    pub place: &'a Place,
    pub forecast: &'a Forecast,
    pub now: Hour,
    pub look: Look,
    pub size: [f32; 2],
}

/// A day or an hour, for the kinds that have them side by side.
pub struct Part {
    pub name: String,
    pub sky: Sky,
    pub is_dark: bool,
    pub chance: Option<f32>,
    pub high: f32,
    /// Only days have one.
    pub low: Option<f32>,
    pub tap: Tap,
    /// For screen readers.
    pub label: String,
}

impl<'a> Face<'a> {
    /// Nothing before there is a forecast.
    pub fn new(widget: &'a Widget, size: [f32; 2]) -> Option<Face<'a>> {
        let (place, forecast) = (widget.place.as_ref()?, widget.forecast.as_ref()?);
        let (now, look) = Look::over(place, forecast, widget.now);
        Some(Face { widget, place, forecast, now, look, size })
    }

    /// The next 24 hours.
    pub fn ahead(&self) -> &'a [Hour] {
        &self.forecast.hours[self.forecast.next_day(self.widget.now)]
    }

    pub fn week(&self) -> Vec<Part> {
        let (zone, units) = (self.place.zone(), self.units());
        let days = self.forecast.days(&zone, self.widget.now);
        let part = |(i, day): (usize, &Day)| {
            let name = zone.weekday(day.start + 12 * HOUR);
            Part {
                name: if i == 0 { "Today".into() } else { name[..3].into() },
                sky: day.sky,
                is_dark: false,
                chance: day.chance,
                high: day.high,
                low: Some(day.low),
                tap: Tap::Day(day.start),
                label: format!("{name}, {} to {}{}", units.temp(day.low), units.temp(day.high), rainy(day.chance)),
            }
        };
        days.iter().enumerate().map(part).collect()
    }

    /// The next 24 hours, one by one.
    pub fn hours(&self) -> Vec<Part> {
        let (zone, units) = (self.place.zone(), self.units());
        let part = |(i, hour): (usize, &Hour)| {
            let (name, now) =
                if i == 0 { ("Now".into(), &self.now) } else { (units.clock(zone.hour(hour.time)), hour) };
            Part {
                label: format!("{name}, {}{}", units.temp(now.temp), rainy(hour.chance)),
                name,
                sky: now.sky,
                is_dark: sun::height(self.place.lat, self.place.lon, hour.time + HOUR / 2).0 < 0.0,
                chance: hour.chance,
                high: now.temp,
                low: None,
                tap: Tap::Hour(hour.time),
            }
        };
        self.ahead().iter().enumerate().map(part).collect()
    }

    pub fn units(&self) -> Units {
        self.widget.settings.units
    }

    pub fn is_low(&self) -> bool {
        self.size[1] < LOW
    }

    /// The widget with nothing on it yet. It opens the app wherever nothing else is tapped.
    pub fn sheet(&self, under: impl FnOnce() -> El) -> El {
        let label = format!("weather not. {}, {}", self.place.name, self.units().temp(self.now.temp));
        on_tap(sheet(self.widget, self.size, under), Tap::Open, label)
    }

    /// The title of a severe warning, which goes before any joke.
    pub fn warning(&self) -> Option<&'a str> {
        self.forecast.alerts.iter().find(|alert| alert.severe).map(|alert| alert.title.as_str())
    }
}

/// Marks a part as one that can be tapped.
pub fn on_tap(part: El, tap: Tap, label: String) -> El {
    part.key(tap.link()).label(label)
}

/// The whole widget, on `under`, or on the wallpaper if that is to show.
pub fn sheet(widget: &Widget, [width, height]: [f32; 2], under: impl FnOnce() -> El) -> El {
    let page = el().size(width, height).clip_rounded(ROUND);
    if widget.choice.see_through { page } else { page.child(under()) }
}

/// How likely rain is, unless it hardly is.
pub fn chance(chance: Option<f32>) -> Option<String> {
    chance.filter(|&c| c >= 0.05).map(|c| format!("{:.0}%", c * 100.0))
}

/// The same for a label.
fn rainy(likely: Option<f32>) -> String {
    chance(likely).map_or(String::new(), |rain| format!(", {rain} chance of rain"))
}
