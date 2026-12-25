pub mod classic;
mod teletext;

use super::app::{AdBreak, State};
use super::palette::Mood;
use super::parts::FeltPress;
use super::theme::Theme;
use super::widget::Widget;
use crate::barry::{Scene, Spoken};
use crate::net::Error;
use crate::report::Report;
use crate::weather::Source;
use rune::{Cx, El, col, el};

pub struct Design {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub theme: fn(Mood) -> Theme,
    pub home: fn(&State, &Cx<State>, &Home, bool) -> El,
    pub bar: fn(&State, &Cx<State>) -> El,
    pub day: fn(&State, &Cx<State>, &Report, usize) -> El,
    pub line: fn(&State, &Cx<State>, Scene, &Spoken) -> El,
    pub widget: fn(&Widget, [f32; 2]) -> El,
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

pub fn button_that_updates_and_its_words(s: &State, report: &Report) -> (El, String) {
    let words = if s.is_fetching() { "Updating".to_owned() } else { report.credit() };
    let button =
        el().w_full().role("button").label(format!("{words}. Tap to update.")).tap(|s: &mut State, _| s.refresh(true));
    (button, words)
}

pub fn tab_of_a_day(report: &Report, index: usize, is_shown: bool) -> El {
    let start = report.days[index].start;
    col()
        .grow(1.0)
        .flex_basis(0.0)
        .center()
        .role("tab")
        .checked(is_shown)
        .label(format!("{}, {}", report.day_name(index), report.date_of(index)))
        .pick(move |s, _| s.open_day(start))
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
            (None, None) => Home::WaitingForAForecast(self.error()),
        }
    }
}
