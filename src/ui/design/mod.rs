//! The designs of the app. Each draws the whole forecast its own way, and everything they need to
//! know is in a `Report`, so a design is about looks alone.
//!
//! To add one, write a module with a `Design` in it and put it in `DESIGNS`: settings offers it, and
//! the tests run it through every kind of weather. What a design leaves to `..classic::DESIGN` looks
//! like Classic, so it can begin with nothing but its forecast.

pub mod classic;
mod teletext;

use super::app::{AdBreak, State};
use super::palette::Mood;
use super::theme::Theme;
use super::widget::Widget;
use crate::barry::Scene;
use crate::net::Error;
use crate::report::Report;
use crate::weather::Source;
use rune::{Cx, El};

pub struct Design {
    /// What settings are saved with. It must never change.
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// How the shared pages look. The weather's mood may show in it.
    pub theme: fn(Mood) -> Theme,
    /// The page under everything. Its scrolling part has the key `forecast`, and each hour of the next
    /// 24 has `hour` and when it starts, so that a widget can open the app at an hour. The hour in
    /// `State::hour` shows its details. The last thing is whether another page is on top.
    pub home: fn(&State, &Cx<State>, &Home, bool) -> El,
    /// The ways to the settings, the cities and the map, over the foot of that page.
    pub bar: fn(&State, &Cx<State>) -> El,
    /// The page of one of the report's days.
    pub day: fn(&State, &Cx<State>, &Report, usize) -> El,
    /// Something Barry said, by its rows, and his remark, as the forecast would show them.
    pub line: fn(&State, &Cx<State>, Scene, &[String], &str) -> El,
    /// A widget on the home screen, of any `Kind` and size. The name of a place that was chosen for it and
    /// a severe warning have to show in the smallest, and `on_tap` marks what can be tapped.
    pub widget: fn(&Widget, [f32; 2]) -> El,
    /// Whether it has Barry's handwriting, which settings can turn off.
    pub by_hand: bool,
}

/// What the page under everything has to show.
pub enum Home<'a> {
    Weather(Box<Report<'a>>),
    /// No forecast yet, or none to be had.
    Waiting(Option<&'a Error>),
    /// Barry talks while a new forecast is on its way.
    Break(&'a AdBreak),
}

/// The first is what everyone starts with.
pub static DESIGNS: &[Design] = &[classic::DESIGN, teletext::DESIGN];

/// The design with this id, or the first one if there is none.
pub fn find(id: &str) -> &'static Design {
    DESIGNS.iter().find(|design| design.id == id).unwrap_or(&DESIGNS[0])
}

/// The button that may help when there is no forecast.
pub fn remedy(s: &State, error: &Error) -> El {
    match error {
        Error::NotCovered => s.theme().button("Use Open-Meteo instead", |s, _| s.set_source(Source::OpenMeteo)),
        _ => s.theme().button("Try again", |s, _| s.refresh(true)),
    }
}

impl State {
    pub fn design(&self) -> &'static Design {
        find(&self.settings.design)
    }

    /// How the shared pages look now.
    pub fn theme(&self) -> Theme {
        // The ad break has the sky of a clear night.
        let shown = self.place().filter(|_| self.ad.is_none()).and_then(|place| self.conditions(place));
        (self.design().theme)(shown.map_or(Mood::Clear, |(_, look)| look.mood))
    }

    pub fn report(&self) -> Option<Report<'_>> {
        Some(Report::new(self.place()?, self.forecast()?, &self.desk.script, self.units(), self.now))
    }

    pub fn home(&self) -> Home<'_> {
        match (&self.ad, self.report()) {
            (Some(ad), _) => Home::Break(ad),
            (None, Some(report)) => Home::Weather(Box::new(report)),
            (None, None) => Home::Waiting(self.error.as_ref()),
        }
    }
}
