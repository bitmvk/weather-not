mod ad_break;
mod bars_of_the_phone;
mod forecasts;
mod navigation;
mod places;
mod search;
mod widgets;

pub use ad_break::AdBreak;
pub use search::{Found, Search};

use super::design::Designs;
use super::design::sight::WeatherInSight;
use super::design::slide::Bubble;
use super::design::small_pictures::{self, SmallPictures, Subject};
use super::desk::{self, Desk, News};
use super::failures::Failures;
use super::hand::Hand;
use super::map::Map;
use super::widget::{self, Placed};
use crate::appearance::{self, Appearance, LightOrDark};
use crate::barry::Level;
use crate::net::Error;
use crate::place::Place;
use crate::shown::{FactsToShow, PlaceForFacts};
use crate::store::Settings;
use crate::ui::what_is_shown::HeldFact;
use crate::units::{SetOfUnits, Units, UnitsChosenOneByOne, UnixSeconds};
use crate::weather::{Forecast, HOUR, MINUTE, Source};
use rune::{AppHandle, TextEdit, Tx};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Map,
    Day(UnixSeconds),
    Settings,
    Designs,
    MapThemes,
    Barry,
    Source,
    PlacesForFacts,
    WhatIsShown(PlaceForFacts),
    Units,
    Alerts,
    About,
    Widget(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Level,
    Place,
    Source,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Locating {
    #[default]
    Idle,
    Busy,
    Denied,
    Unavailable,
}

pub struct State {
    handle: Option<AppHandle<State>>,
    pub settings: Settings,
    pub appearance_of_the_phone: Appearance,
    phone_knows_it_is_dark_behind_the_clock: Option<bool>,
    pub now: UnixSeconds,
    pub is_in_front: bool,
    pub frozen: bool,
    pub plays_the_opening: bool,

    pub step: Option<Step>,
    pub pages: Vec<Page>,
    pub cities_open: bool,

    forecasts: HashMap<String, Rc<Forecast>>,
    fetching: HashSet<String>,
    pub failures: Failures,
    pub ad: Option<AdBreak>,

    pub desk: Desk,
    news_is_made_from: Option<WhatTheNewsIsMadeFrom>,

    pub hour: Option<UnixSeconds>,
    hour_to_open: Option<UnixSeconds>,
    pub bubble: Bubble,
    pub designs: Designs,
    pub small_pictures: SmallPictures,
    pub map: Map,

    pub search: Search,
    pub locating: Locating,
    pub server: TextEdit,
    pub widgets: Vec<Placed>,
    pub held_fact: Option<HeldFact>,
}

impl State {
    pub fn new(handle: Option<AppHandle<State>>, settings: Settings) -> State {
        let mut state = State {
            handle,
            appearance_of_the_phone: appearance::of_the_phone(),
            phone_knows_it_is_dark_behind_the_clock: None,
            now: jiff::Timestamp::now().as_second(),
            is_in_front: true,
            frozen: false,
            plays_the_opening: true,
            step: (!settings.onboarded).then_some(Step::Level),
            pages: Vec::new(),
            cities_open: false,
            forecasts: HashMap::new(),
            fetching: HashSet::new(),
            failures: Failures::default(),
            ad: None,
            desk: Desk::default(),
            news_is_made_from: None,
            hour: None,
            hour_to_open: None,
            bubble: Bubble::default(),
            designs: Designs::default(),
            small_pictures: SmallPictures::default(),
            map: Map::new(),
            search: Search::default(),
            locating: Locating::Idle,
            server: TextEdit::new(settings.open_meteo_server.clone()),
            held_fact: None,
            widgets: widget::placed(),
            settings,
        };
        state.load_forecasts_that_a_widget_updated();
        state.keep_barry_up();
        state.hide_a_stale_forecast_behind_an_ad_break();
        state
    }

    pub fn handle(&self) -> Option<AppHandle<State>> {
        self.handle.clone().filter(|_| !self.frozen)
    }

    pub(super) fn in_background<T: Send + 'static>(
        &self,
        name: &str,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
    ) -> bool {
        let Some(handle) = self.handle() else { return false };
        let task = move || {
            let result = work();
            handle.update(move |s: &mut State, tx| then(s, result, tx));
        };
        rune::task::spawn(name, task).is_ok()
    }

    pub fn hand(&self) -> &'static Hand {
        self.hand_of(self.desk.hand)
    }

    pub fn hand_of(&self, index: usize) -> &'static Hand {
        desk::hand(index, self.settings.always_print)
    }

    pub fn units(&self) -> Units {
        self.settings.units()
    }

    pub fn level(&self) -> Level {
        self.settings.level
    }

    pub fn place(&self) -> Option<&Place> {
        self.settings.place()
    }

    pub fn forecast(&self) -> Option<&Rc<Forecast>> {
        self.forecast_for(self.place()?)
    }

    pub fn forecast_for(&self, place: &Place) -> Option<&Rc<Forecast>> {
        self.forecasts.get(&place.key()).filter(|f| f.source == self.settings.source)
    }

    pub fn error(&self) -> Option<&Error> {
        self.failures.of(self.place()?, self.settings.source)
    }

    fn forget_the_error(&mut self) {
        if let Some(place) = self.settings.place() {
            self.failures.forget(place, self.settings.source);
        }
    }

    pub fn is_serious(&self) -> bool {
        self.forecast().is_some_and(|f| f.severe_warning().is_some())
    }

    pub fn is_fetching(&self) -> bool {
        self.place().is_some_and(|p| self.fetching.contains(&p.key()))
    }

    pub fn weather_in_sight(&self) -> WeatherInSight<'_> {
        let forecast = self.forecast().filter(|_| self.ad.is_none());
        WeatherInSight::over(self.place(), forecast.map(Rc::as_ref), self.now)
    }

    fn what_the_news_is_made_from(&self) -> WhatTheNewsIsMadeFrom {
        let forecast = self.place().zip(self.forecast()).map(|(place, f)| (place.key(), f.source, f.fetched));
        WhatTheNewsIsMadeFrom {
            failure: forecast.is_none().then(|| self.error().cloned()).flatten(),
            forecast,
            units: self.units(),
            hour: self.now / HOUR,
            level: self.level(),
        }
    }

    pub(in crate::ui) fn keep_barry_up(&mut self) -> bool {
        let made_from = self.what_the_news_is_made_from();
        if self.news_is_made_from.as_ref() == Some(&made_from) {
            return false;
        }
        self.news_is_made_from = Some(made_from);
        self.desk.keep_up(self.news())
    }

    pub(in crate::ui) fn news(&self) -> News {
        let known = self.place().zip(self.forecast().map(Rc::as_ref));
        News::about(known, self.error(), self.units(), self.now, self.level())
    }

    pub fn set_level(&mut self, level: Level) {
        self.settings.level = level;
        self.settings.save();
    }

    pub fn set_print(&mut self, on: bool) {
        self.settings.always_print = on;
        self.settings.save();
        self.desk.writing += 1;
    }

    pub fn set_design(&mut self, id: &str) {
        self.settings.design_id = id.to_owned();
        self.settings.save();
        (self.hour, self.designs) = (None, Designs::default());
        self.tend_map();
    }

    pub fn appearance(&self) -> Appearance {
        self.settings.light_or_dark.over(self.appearance_of_the_phone)
    }

    pub fn set_light_or_dark(&mut self, chosen: LightOrDark) {
        self.settings.light_or_dark = chosen;
        self.settings.save();
        self.tend_map();
    }

    pub fn the_phone_changes_to(&mut self, new: Appearance) {
        self.appearance_of_the_phone = new;
        self.tend_map();
    }

    pub fn use_the_set_of_units(&mut self, set: SetOfUnits) {
        self.settings.use_the_set(set);
        self.settings.save();
    }

    pub fn set_units(&mut self, units: Units) {
        self.settings.units_chosen_one_by_one = UnitsChosenOneByOne::that_turn(self.settings.set_of_units, units);
        self.settings.save();
    }

    pub fn show_facts(&mut self, place: PlaceForFacts, facts: FactsToShow) {
        self.settings.shown.show(place, facts);
        self.settings.save();
    }

    pub fn appearance_on_screen(&self) -> Appearance {
        let is_over_the_night_of_the_onboarding = self.step.is_some();
        let appearance = self.appearance();
        Appearance { is_dark: appearance.is_dark || is_over_the_night_of_the_onboarding, ..appearance }
    }

    pub fn finish_onboarding(&mut self) {
        self.step = None;
        self.settings.onboarded = true;
        self.settings.save();
        self.refresh(false);
        self.hide_a_stale_forecast_behind_an_ad_break();
    }

    pub fn has_every_picture(&self) -> bool {
        !self.is_map_incomplete() && small_pictures::nothing_is_still_drawn_in_the_background()
    }

    pub fn before_every_frame(&mut self, clock: f64, tx: &mut Tx) -> bool {
        if !tx.window_visible() {
            return false;
        }
        self.forget_small_pictures_out_of_sight();
        self.keep_the_clock_of_the_phone_readable(tx);
        let has_moved = self.tick(clock, tx) | self.open_the_hour_tapped_on_the_home_screen(tx);
        has_moved | self.keep_barry_up()
    }

    fn forget_small_pictures_out_of_sight(&mut self) {
        let is_open = [Page::Settings, Page::Designs, Page::MapThemes].map(|page| self.pages.contains(&page));
        let [shows_the_settings, shows_every_design, shows_every_map] = is_open;
        let (design, map) = (self.design(), self.map_style());
        self.small_pictures.forget_all_but(|subject| match subject {
            Subject::Design { id, .. } => shows_every_design || (shows_the_settings && *id == design.id),
            Subject::Map(style) => shows_every_map || (shows_the_settings && *style == map),
        });
    }

    fn tick(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let has_moved = self.search_when_typing_stops(clock, tx)
            | self.move_map(clock, tx)
            | self.has_ended_the_ad_break(clock, tx)
            | (self.design().step)(self, clock, tx);
        let has_a_new_minute = !self.frozen && self.start_a_new_minute();
        tx.wake_after(Duration::from_secs((MINUTE - unix_time().rem_euclid(MINUTE)) as u64));
        has_moved | has_a_new_minute
    }

    fn start_a_new_minute(&mut self) -> bool {
        let now = unix_time();
        if now / MINUTE == self.now / MINUTE {
            return false;
        }
        let hour_passed = now / HOUR != self.now / HOUR;
        self.now = now;
        if hour_passed {
            self.hour = None;
        }
        self.refresh(false);
        self.tend_map();
        true
    }

    pub fn on_focus(&mut self, is_in_front: bool, _: &mut Tx) {
        self.is_in_front = is_in_front;
    }

    pub fn on_visible(&mut self, visible: bool, tx: &mut Tx) {
        if !visible {
            return;
        }
        self.tick(tx.clock(), tx);
        self.refresh(false);
        self.hide_a_stale_forecast_behind_an_ad_break();
        self.follow_the_phone_if_it_is_on_screen();
    }

    pub fn show_sample(&mut self, place: Place, forecast: Forecast, now: UnixSeconds, hand: usize) {
        self.now = now;
        self.frozen = true;
        self.plays_the_opening = false;
        self.desk.forget_the_news_and_draw_from(crate::barry::SplitMix64(3));
        self.news_is_made_from = None;
        self.step = None;
        self.settings.source = forecast.source;
        self.settings.places.clear();
        self.add_sample(place, forecast);
        self.settings.current = 0;
        self.keep_barry_up();
        self.desk.hand = hand;
    }

    pub fn add_sample(&mut self, place: Place, forecast: Forecast) {
        self.forecasts.insert(place.key(), Rc::new(forecast));
        self.settings.places.push(place);
    }

    pub fn forget(&mut self) {
        self.forecasts.clear();
        if let Some(place) = self.place().cloned() {
            self.failures.note(&place, self.settings.source, Error::Offline("not asked".into()));
        }
        self.keep_barry_up();
    }
}

#[derive(PartialEq)]
struct WhatTheNewsIsMadeFrom {
    forecast: Option<(String, Source, UnixSeconds)>,
    failure: Option<Error>,
    units: Units,
    hour: i64,
    level: Level,
}

fn unix_time() -> UnixSeconds {
    jiff::Timestamp::now().as_second()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store;
    use crate::ui::demo;
    use crate::ui::tests::{FRAMES_A_SECOND, PHONE, runtime_of, wait};
    use crate::weather::{FORECAST_GETS_STALE_AFTER as STALE, Source};
    use rune::Runtime;

    fn aged(age: i64) -> Runtime<State> {
        let mut state = demo::scene("rain").unwrap().state(Settings::default());
        let key = state.place().unwrap().key();
        let forecast = Rc::make_mut(state.forecasts.get_mut(&key).unwrap());
        (forecast.fetched, forecast.expires) = (state.now - age, None);
        let mut rt = runtime_of(state, PHONE);
        rt.poll = Some(State::before_every_frame);
        rt
    }

    fn reopen(rt: &mut Runtime<State>, fetching: bool) {
        rt.update(|s, tx| {
            s.on_visible(true, tx);
            if fetching {
                s.fetching.insert(s.place().unwrap().key());
            }
        });
    }

    fn arrive(rt: &mut Runtime<State>) {
        rt.update(|s, _| {
            let place = s.place().unwrap().clone();
            let mut forecast = Forecast::clone(s.forecast().unwrap());
            forecast.fetched = s.now;
            s.on_fetched(&place, s.settings.source, Ok(forecast));
        });
    }

    #[test]
    fn barry_writes_again_only_for_another_level_and_not_for_the_one_he_wrote_at() {
        let mut state = demo::scene("rain").unwrap().state(Settings::default());
        let (written, level) = (state.desk.writing, state.level());
        state.set_level(level);
        assert!(!state.keep_barry_up());
        assert_eq!(state.desk.writing, written);
        state.set_level(Level::ALL.into_iter().find(|&other| other != level).unwrap());
        assert!(state.keep_barry_up());
        assert_ne!(state.desk.writing, written);
    }

    #[test]
    fn an_old_forecast_waits_behind_the_ad_break_for_the_new_one() {
        let mut rt = aged(STALE + 60);
        reopen(&mut rt, true);
        assert!(rt.state.ad.is_some());
        wait(&mut rt, 5 * FRAMES_A_SECOND);
        assert!(rt.state.ad.is_some(), "ended with the download still out");
        arrive(&mut rt);
        wait(&mut rt, FRAMES_A_SECOND / 10);
        assert!(rt.state.ad.is_none());
    }

    #[test]
    fn a_hidden_app_does_nothing_and_asks_for_nothing_until_it_shows_again() {
        let mut rt = aged(0);
        rt.update(|s, _| (s.frozen, s.now) = (false, s.now - 2 * MINUTE));
        let time = rt.state.now;
        rt.set_live_visible(false);
        rt.update(|s, tx| assert!(!s.before_every_frame(tx.clock(), tx)));
        assert_eq!(rt.state.now, time);
        rt.set_live_visible(true);
        rt.update(|s, tx| assert!(s.before_every_frame(tx.clock(), tx)));
        assert!(rt.state.now > time);
    }

    #[test]
    fn a_forecast_that_a_widget_updated_is_used_without_an_ad_break() {
        let mut rt = aged(0);
        rt.update(|s, _| {
            (s.settings.places[0].lat, s.settings.places[0].lon) = (-48.88, -123.39);
            let place = s.place().unwrap().clone();
            let mut forecast = Forecast::clone(s.forecasts.values().next().unwrap());
            let now = jiff::Timestamp::now().as_second();
            let later = (now - s.now) / HOUR * HOUR;
            forecast.hours.iter_mut().chain(&mut forecast.current).for_each(|hour| hour.time += later);
            (s.frozen, s.now) = (false, now);
            (forecast.source, s.settings.source) = (Source::OpenMeteo, Source::OpenMeteo);

            forecast.fetched = now - 2 * STALE;
            s.forecasts = HashMap::from([(place.key(), Rc::new(forecast.clone()))]);
            forecast.fetched = now - 60;
            store::save_forecast(&place, &forecast);
        });
        reopen(&mut rt, false);
        let age = rt.state.now - rt.state.forecast().unwrap().fetched;
        assert!(age < STALE, "still the one from {age} seconds ago");
        assert!(rt.state.ad.is_none());
        let nobody = "http://127.0.0.1:9";
        let update = |s: &State| store::update_forecast_blocking(s.place().unwrap(), s.settings.source, nobody, STALE);
        assert!(update(&rt.state).is_ok(), "downloaded what is already there");

        rt.update(|s, _| {
            let place = s.place().unwrap().clone();
            let mut forecast = Forecast::clone(s.forecast().unwrap());
            forecast.fetched = s.now - 3 * STALE;
            store::save_forecast(&place, &forecast);
            forecast.fetched = s.now - 2 * STALE;
            s.forecasts.insert(place.key(), Rc::new(forecast));
        });
        reopen(&mut rt, false);
        assert_eq!(rt.state.now - rt.state.forecast().unwrap().fetched, 2 * STALE);
        assert!(update(&rt.state).is_err(), "took an old one for a new one");
        store::remove(&store::forecast_file(rt.state.place().unwrap(), rt.state.settings.source));
    }

    #[test]
    fn the_ad_break_holds_for_two_seconds() {
        let mut rt = aged(STALE + 60);
        reopen(&mut rt, true);
        wait(&mut rt, FRAMES_A_SECOND / 10);
        arrive(&mut rt);
        wait(&mut rt, FRAMES_A_SECOND * 16 / 10);
        assert!(rt.state.ad.is_some(), "cut short");
        wait(&mut rt, FRAMES_A_SECOND * 6 / 10);
        assert!(rt.state.ad.is_none(), "overran");
    }

    #[test]
    fn a_current_forecast_or_a_warning_gets_no_ad_break() {
        let mut rt = aged(STALE - 60);
        reopen(&mut rt, false);
        assert!(rt.state.ad.is_none());

        let mut rt = aged(STALE + 60);
        rt.update(|s, _| {
            let key = s.place().unwrap().key();
            let forecast = Rc::make_mut(s.forecasts.get_mut(&key).unwrap());
            let words = String::new;
            let (title, text, advice, sender) = (words(), words(), words(), words());
            forecast.alerts.push(crate::weather::Alert { title, text, advice, sender, severe: true });
        });
        reopen(&mut rt, false);
        assert!(rt.state.ad.is_none());
    }
}
