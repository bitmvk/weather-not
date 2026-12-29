mod album;
pub mod ascii;
mod bars;
mod cells;
mod chart;
pub mod classic;
mod floating_card;
pub mod grouped;
mod hours_on_a_page;
pub mod ink;
pub mod kept;
pub mod letterpress;
mod material;
mod noise;
mod numbers_in_pixels;
pub mod one_ui;
pub mod pixel;
mod rhythm;
mod rows_of_hours;
pub mod scroll;
pub mod shadow_box;
pub mod sight;
pub mod slide;
pub mod small_pictures;
pub mod split_flap;
mod teletext;
mod two_hours;
mod typist;
mod wrapping;

use super::app::{AdBreak, Page, State};
use super::parts::FeltPress;
use super::theme::Theme;
use super::widget::Widget;
use crate::map::look::Look;
use crate::net::Error;
use crate::report::Report;
use crate::units::UnixSeconds;
use crate::weather::{Day, Forecast, Hour, Source};
use rune::{Cx, El, Tx, col, el, row};
use scroll::{SceneAtTheTop, Scroll};

pub struct Design {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub theme: fn(&State) -> Theme,
    pub home: fn(&State, &Cx<State>, &Home, bool) -> El,
    pub bar: fn(&State, &Cx<State>) -> El,
    pub day: fn(&State, &Cx<State>, &Report, usize) -> El,
    pub example_of_the_hours: fn(&State, &Cx<State>, &Report, &[Hour]) -> El,
    pub widget: fn(&Widget, [f32; 2], PixelsPerPoint) -> El,
    pub step: fn(&mut State, Seconds, &mut Tx) -> bool,
    pub small_picture_by_day_and_by_night: [&'static [u8]; 2],
    pub map_by_day_and_by_night: [&'static Look; 2],
    pub is_dark_behind_the_clock: fn(&State, PageWithASky) -> bool,
    pub is_handwritten: bool,
}

#[derive(Clone, Copy)]
pub enum PageWithASky<'a> {
    Home,
    Day(&'a Forecast, &'a Day),
}

pub fn as_dark_as_the_page(s: &State, _: PageWithASky) -> bool {
    s.appearance_on_screen().is_dark
}

impl Design {
    pub fn small_picture(&self, is_dark: bool) -> &'static [u8] {
        let [by_day, by_night] = self.small_picture_by_day_and_by_night;
        if is_dark { by_night } else { by_day }
    }

    pub fn map(&self, is_dark: bool) -> &'static Look {
        let [by_day, by_night] = self.map_by_day_and_by_night;
        if is_dark { by_night } else { by_day }
    }
}

pub const LETTERS_THIS_MUCH_LARGER_NEED_THE_WHOLE_WIDTH: f32 = 1.3;

pub fn times_the_letters<S>(cx: &Cx<S>) -> f32 {
    const SMALLEST: f32 = 0.85;
    const LARGEST: f32 = 2.0;
    cx.system_text_scale().clamp(SMALLEST, LARGEST)
}

pub type PixelsPerPoint = f32;
pub type Seconds = f64;

#[derive(Default)]
pub struct Designs {
    pub classic: classic::Own,
    pub pixel: pixel::Own,
    pub ascii: ascii::Own,
    pub split_flap: split_flap::Own,
    pub ink: ink::Own,
    pub shadow_box: shadow_box::Own,
    pub one_ui: one_ui::Own,
    pub top_of_home: SceneAtTheTop,
    pub top_of_the_day: SceneAtTheTop,
}

impl Designs {
    pub fn close_what_is_open(&mut self) -> bool {
        std::mem::take(&mut self.one_ui.is_menu_open)
    }

    pub fn scene_at_the_top_of(&self, scroll: Scroll) -> &SceneAtTheTop {
        if scroll == Scroll::Day { &self.top_of_the_day } else { &self.top_of_home }
    }

    fn scene_at_the_top_of_mut(&mut self, scroll: Scroll) -> &mut SceneAtTheTop {
        if scroll == Scroll::Day { &mut self.top_of_the_day } else { &mut self.top_of_home }
    }
}

pub enum Home<'a> {
    Weather(Box<Report<'a>>),
    WaitingForAForecast(Option<&'a Error>),
    AdBreak(&'a AdBreak),
}

pub static DESIGNS: &[Design] = &[
    classic::DESIGN,
    teletext::DESIGN,
    pixel::DESIGN,
    material::DESIGN,
    one_ui::DESIGN,
    ascii::DESIGN,
    split_flap::DESIGN,
    ink::DESIGN,
    shadow_box::DESIGN,
];
static DESIGN_EVERYONE_STARTS_WITH: &Design = &DESIGNS[0];

pub fn find(id: &str) -> Option<&'static Design> {
    DESIGNS.iter().find(|design| design.id == id)
}

pub fn find_or_first(id: &str) -> &'static Design {
    find(id).unwrap_or(DESIGN_EVERYONE_STARTS_WITH)
}

pub fn button_that_may_help(t: &Theme, error: &Error) -> El {
    match error {
        Error::NotCovered => t.button("Use Open-Meteo instead", |s, _| s.set_source(Source::OpenMeteo)),
        _ => t.button("Try again", |s, _| s.refresh(true)),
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
        .key(key_of_the_tab(start))
        .pick(move |s, tx| s.open_day_and_bring_its_tab_into_view(start, tx))
}

fn key_of_the_tab(start: UnixSeconds) -> String {
    format!("tab{start}")
}

pub fn row_that_opens_an_hour(report: &Report, hour: &Hour, is_open: bool) -> El {
    let time = hour.time;
    row_of_an_hour(time, report.label_of(hour), is_open)
        .pick(move |s, _| s.hour = if s.hour == Some(time) { None } else { Some(time) })
}

fn row_of_an_hour(time: UnixSeconds, label: String, is_open: bool) -> El {
    row().key(format!("hour{time}")).role("button").label(label).expanded(is_open)
}

pub fn button_that_closes_the_details_and_reads_them_aloud(report: &Report, hour: &Hour) -> El {
    let everywhere = Some(0.0);
    let details =
        el().pin(everywhere, everywhere, everywhere, everywhere).inert().label(report.details_read_aloud(hour));
    col().role("button").label("Close the details").tap(|s, _| s.hour = None).child(details)
}

pub fn details_of_the_hour(
    s: &State,
    time: fn(&State) -> Option<UnixSeconds>,
    details: impl Fn(&State, &mut Cx<State>, &Report, &Hour) -> El + 'static,
) -> El {
    s.bubble.details.view("details", move |s: &State, cx: &mut Cx<State>| {
        let Some(report) = s.report() else { return el() };
        let hour = time(s).and_then(|time| report.forecast.hours.iter().find(|hour| hour.time == time));
        hour.map_or_else(el, |hour| details(s, cx, &report, hour))
    })
}

pub fn row_that_opens_a_day(report: &Report, index: usize) -> El {
    let start = report.days[index].start;
    row()
        .role("button")
        .label(report.label_of_day(index))
        .tap(move |s, tx| s.open_day_and_bring_its_tab_into_view(start, tx))
}

pub fn sign_that_opens_the_warnings(look: El, words: String) -> El {
    look.role("button").label(words).tap(|s, _| s.open(Page::Alerts))
}

pub fn severe_sign_that_opens_the_warnings(look: El, title: &str, advice: &str) -> El {
    sign_that_opens_the_warnings(look, format!("{title}. {advice}"))
}

pub fn name_of_the_city(s: &State) -> &str {
    s.place().map_or("City", |place| place.name.as_str())
}

pub fn bar_across_the_bottom([settings, city, map]: [El; 3], name_of_the_city: &str) -> El {
    row()
        .key("bar")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .claims_drag_axis(true)
        .on_drag(State::swipe_to_another_city)
        .child(button_that_opens_the_settings(settings).h_full())
        .child(button_that_opens_the_cities(city, name_of_the_city).h_full().grow(1.0).min_w(0.0))
        .child(button_that_opens_the_map(map).h_full())
}

pub fn button_that_opens_the_settings(look: El) -> El {
    look.center().role("button").label("Settings").tap(|s, _| s.open(Page::Settings))
}

pub fn button_that_opens_the_cities(look: El, name_of_the_city: &str) -> El {
    look.center().role("button").label(format!("{name_of_the_city}. Choose a city.")).tap(|s, _| s.open_cities())
}

pub fn button_that_opens_the_map(look: El) -> El {
    look.center().role("button").label("Open the map").tap(|s, _| s.open_map())
}

pub const KEY_OF_THE_PAGE_OF_A_DAY: &str = "day page";

pub fn page_of_a_day(page: El) -> El {
    let everywhere = Some(0.0);
    page.key(KEY_OF_THE_PAGE_OF_A_DAY).pin(everywhere, everywhere, everywhere, everywhere)
}

pub fn button_that_leaves_the_day(look: El) -> El {
    look.center().role("button").label("Back to now").tap(|s, _| {
        s.leave_the_day();
    })
}

impl State {
    pub fn open_day_and_bring_its_tab_into_view(&mut self, start: UnixSeconds, tx: &mut Tx) {
        self.open_day(start);
        tx.scroll_into_view(key_of_the_tab(start));
    }

    pub fn design(&self) -> &'static Design {
        find_or_first(&self.settings.design_id)
    }

    pub fn theme(&self, cx: &Cx<State>) -> Theme {
        Theme { times_the_letters: times_the_letters(cx), ..(self.design().theme)(self) }
    }

    pub fn report(&self) -> Option<Report<'_>> {
        let (place, forecast, settings) = (self.place()?, self.forecast()?, &self.settings);
        Some(Report::new(place, forecast, &self.desk.script, self.units(), &settings.shown, self.now))
    }

    pub fn home(&self) -> Home<'_> {
        match (&self.ad, self.report()) {
            (Some(ad), _) => Home::AdBreak(ad),
            (None, Some(report)) => Home::Weather(Box::new(report)),
            (None, None) => Home::WaitingForAForecast(self.error()),
        }
    }
}
