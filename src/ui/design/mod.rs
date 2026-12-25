pub mod classic;
mod teletext;

use super::app::{AdBreak, State};
use super::palette::Mood;
use super::theme::Theme;
use super::widget::Widget;
use crate::barry::{Scene, Spoken};
use crate::net::Error;
use crate::report::Report;
use crate::weather::Source;
use rune::{Cx, El};

pub type SavedId = &'static str;
pub type IsCovered = bool;
pub type DayOfTheReport = usize;
pub type SizeInPoints = [f32; 2];

pub struct Design {
    pub id: SavedId,
    pub name: &'static str,
    pub about: &'static str,
    pub theme: fn(Mood) -> Theme,
    pub home: fn(&State, &Cx<State>, &Home, IsCovered) -> El,
    pub bar: fn(&State, &Cx<State>) -> El,
    pub day: fn(&State, &Cx<State>, &Report, DayOfTheReport) -> El,
    pub line: fn(&State, &Cx<State>, Scene, &Spoken) -> El,
    pub widget: fn(&Widget, SizeInPoints) -> El,
    pub is_handwritten: bool,
}

pub enum Home<'a> {
    Weather(Box<Report<'a>>),
    WaitingForAForecast(Option<&'a Error>),
    AdBreak(&'a AdBreak),
}

pub static DESIGNS: &[Design] = &[classic::DESIGN, teletext::DESIGN];
static DESIGN_EVERYONE_STARTS_WITH: &Design = &DESIGNS[0];

pub fn find_or_first(id: &str) -> &'static Design {
    DESIGNS.iter().find(|design| design.id == id).unwrap_or(DESIGN_EVERYONE_STARTS_WITH)
}

pub fn button_that_may_help(s: &State, error: &Error) -> El {
    match error {
        Error::NotCovered => s.theme().button("Use Open-Meteo instead", |s, _| s.set_source(Source::OpenMeteo)),
        _ => s.theme().button("Try again", |s, _| s.refresh(true)),
    }
}

impl State {
    pub fn design(&self) -> &'static Design {
        find_or_first(&self.settings.design_id)
    }

    pub fn theme(&self) -> Theme {
        let mood_of_an_ad_break = Mood::Clear;
        let look = if self.ad.is_none() { self.look() } else { None };
        (self.design().theme)(look.map_or(mood_of_an_ad_break, |look| look.mood))
    }

    pub fn report(&self) -> Option<Report<'_>> {
        Some(Report::new(self.place()?, self.forecast()?, &self.desk.script, self.units(), self.now))
    }

    pub fn home(&self) -> Home<'_> {
        match (&self.ad, self.report()) {
            (Some(ad), _) => Home::AdBreak(ad),
            (None, Some(report)) => Home::Weather(Box::new(report)),
            (None, None) => Home::WaitingForAForecast(self.error.as_ref()),
        }
    }
}
