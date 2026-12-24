//! What every design needs to draw a widget: the weather for it, and the parts that can be tapped.

use super::sky::Look;
use super::widget::{Tap, Widget};
use crate::place::Place;
use crate::units::Units;
use crate::weather::{Forecast, Hour};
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
