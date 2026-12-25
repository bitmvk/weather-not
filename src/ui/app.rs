//! The app's state and everything that changes it. Drawing lives in the other files here.

use super::design::classic;
use super::desk::{self, Desk};
use super::hand::Hand;
use super::map::Map;
use super::sky::Look;
use super::widget::{self, Choice, Placed, Spot, Tap};
use crate::barry::{self, Briefing, Facts, Level, Scene, lines};
use crate::location;
use crate::net::Error;
use crate::place::{self, Place};
use crate::store::{self, Settings};
use crate::units::Units;
use crate::weather::{Forecast, HOUR, Hour, STALE, Source};
use rune::{AppHandle, Haptic, HapticOutcome, Key, KeyEvent, NetworkStatus, TextEdit, Tx};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

/// How long an ad break lasts at least, in seconds, which is time to read what Barry says.
const BREAK: f64 = 2.0;

/// The ad break nobody bought. It stands in for a forecast that is out of date until the new one
/// is in, so the old one is never seen only to be swapped out.
pub struct AdBreak {
    pub head: Vec<String>,
    pub tail: String,
    /// Kept apart from the forecast's, which Barry may rewrite meanwhile.
    pub hand: usize,
    pub writing: u64,
    /// The clock when it was first on screen.
    since: Option<f64>,
    /// It has lasted long enough.
    over: bool,
}

/// A page that covers the forecast. Back closes the top one.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Map,
    /// One day of the week, by when it starts.
    Day(i64),
    Settings,
    /// Every line Barry has.
    Lines,
    /// One of those lines, as it would look on the forecast.
    Preview(Scene, usize),
    Alerts,
    About,
    /// The settings of the widget with this number.
    Widget(i32),
}

/// The first-run questions, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Level,
    Place,
    Source,
}

/// Finding a place by name.
#[derive(Default)]
pub struct Search {
    pub text: TextEdit,
    /// What `results` belongs to, or is being fetched for.
    asked: String,
    due: Option<f64>,
    pub busy: bool,
    pub failed: bool,
    pub results: Vec<Place>,
}

impl Search {
    /// The answer to what is typed now has yet to come.
    pub fn is_waiting(&self) -> bool {
        let text = self.text.text.trim();
        text.chars().count() >= 2 && (self.busy || self.due.is_some() || self.asked != text)
    }
}

/// What is known about finding the phone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Locating {
    #[default]
    Idle,
    Busy,
    /// Only a phone can say no.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Denied,
    /// Location is switched off, or no fix arrived in time.
    Unavailable,
}

pub struct State {
    handle: Option<AppHandle<State>>,
    pub settings: Settings,
    pub now: i64,
    /// Fixed clock for screenshots.
    pub frozen: bool,

    pub step: Option<Step>,
    pub pages: Vec<Page>,
    pub cities_open: bool,

    forecasts: HashMap<String, Rc<Forecast>>,
    fetching: HashSet<String>,
    pub error: Option<Error>,
    pub ad: Option<AdBreak>,

    pub desk: Desk,

    /// The hour whose details are open, on the forecast or on the day page over it, by when it starts.
    pub hour: Option<i64>,
    /// The hour that was tapped on the home screen, until there is a forecast to open it in.
    wanted: Option<i64>,
    pub classic: classic::Own,
    pub map: Map,

    pub search: Search,
    pub locating: Locating,
    pub server: TextEdit,
    pub lines_level: Level,
    pub lines_scene: Option<Scene>,
    /// The widgets on the home screen.
    pub widgets: Vec<Placed>,
}

impl State {
    pub fn new(handle: Option<AppHandle<State>>, settings: Settings) -> State {
        let mut state = State {
            handle,
            now: jiff::Timestamp::now().as_second(),
            frozen: false,
            step: (!settings.onboarded).then_some(Step::Level),
            pages: Vec::new(),
            cities_open: false,
            forecasts: HashMap::new(),
            fetching: HashSet::new(),
            error: None,
            ad: None,
            desk: Desk::default(),
            hour: None,
            wanted: None,
            classic: classic::Own::new(),
            map: Map::new(settings.map_style, settings.map_layers),
            search: Search::default(),
            locating: Locating::Idle,
            server: TextEdit::new(settings.open_meteo_server.clone()),
            lines_level: settings.level,
            lines_scene: None,
            widgets: widget::placed(),
            settings,
        };
        state.load_saved();
        state.brief();
        state.take_break();
        state
    }

    /// For the map's work in the background. Tests and screenshots do without.
    pub fn handle(&self) -> Option<AppHandle<State>> {
        self.handle.clone().filter(|_| !self.frozen)
    }

    // What to show

    pub fn hand(&self) -> &'static Hand {
        self.hand_of(self.desk.hand)
    }

    /// The hand with this number, unless handwriting is turned off.
    pub fn hand_of(&self, index: usize) -> &'static Hand {
        desk::hand(index, self.settings.always_print)
    }

    pub fn units(&self) -> Units {
        self.settings.units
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

    /// A severe official warning is in force, so Barry keeps quiet.
    pub fn is_serious(&self) -> bool {
        self.forecast().is_some_and(|f| f.alerts.iter().any(|a| a.severe))
    }

    pub fn forecast_for(&self, place: &Place) -> Option<&Rc<Forecast>> {
        self.forecasts.get(&place.key()).filter(|f| f.source == self.settings.source)
    }

    /// Whether the current place is being fetched.
    pub fn is_fetching(&self) -> bool {
        self.place().is_some_and(|p| self.fetching.contains(&p.key()))
    }

    /// Conditions and sky for a place, once its forecast is here.
    pub fn conditions(&self, place: &Place) -> Option<(Hour, Look)> {
        Some(Look::over(place, self.forecast_for(place)?, self.now))
    }

    // Barry

    fn briefing(&self) -> Option<Briefing> {
        Some(Briefing::new(self.forecast()?, self.place()?, self.units(), self.now))
    }

    /// Tells Barry about the current forecast and has him write.
    fn brief(&mut self) {
        self.desk.briefing = self.briefing();
        self.write();
    }

    /// Updates the facts, and rewrites only if the story has changed.
    fn rebrief(&mut self) {
        let fresh = self.briefing();
        if fresh.is_some() && fresh != self.desk.briefing {
            self.desk.briefing = fresh;
            self.write();
        }
    }

    fn write(&mut self) {
        self.desk.write(self.settings.level, self.error.as_ref());
    }

    /// In the preview the words stay and only the handwriting changes.
    pub fn rewrite_hand(&mut self) {
        self.desk.change_hand();
    }

    pub fn set_level(&mut self, level: Level) {
        self.settings.level = level;
        self.lines_level = level;
        self.settings.save();
        self.write();
    }

    /// A widget on the home screen, by its number.
    pub fn placed(&self, id: i32) -> Placed {
        self.widgets.iter().find(|widget| widget.id == id).copied().unwrap_or(Placed::unknown(id))
    }

    /// Changes what was chosen for a widget. It is drawn again when the app is left.
    pub fn set_widget(&mut self, id: i32, change: impl FnOnce(&mut Choice)) {
        let mut choice = self.settings.chosen(id);
        change(&mut choice);
        self.settings.widgets.insert(id, choice);
        // Those that were taken off the home screen since.
        self.settings.widgets.retain(|old, _| *old == id || self.widgets.iter().any(|widget| widget.id == *old));
        self.settings.save();
    }

    pub fn open_widget(&mut self, id: i32) {
        self.search = Search::default();
        self.open(Page::Widget(id));
        self.show_widget_city();
    }

    /// Which place a widget is about from now on.
    pub fn set_widget_spot(&mut self, id: i32, spot: Spot) {
        self.search = Search::default();
        self.set_widget(id, |choice| choice.spot = spot);
        self.show_widget_city();
    }

    /// The city that the widget on the open page has of its own.
    fn widget_city(&self) -> Option<Place> {
        let Some(Page::Widget(id)) = self.pages.last() else { return None };
        self.settings.chosen(*id).spot.city().cloned()
    }

    /// Gets the forecast for the drawing on the widget's page.
    fn show_widget_city(&mut self) {
        if self.widget_city().is_some() {
            self.refresh(false);
        }
    }

    pub fn set_print(&mut self, on: bool) {
        self.settings.always_print = on;
        self.settings.save();
        self.desk.writing += 1;
    }

    pub fn set_design(&mut self, id: &str) {
        self.settings.design = id.to_owned();
        self.settings.save();
        // Another design has not scrolled anything yet.
        (self.hour, self.classic) = (None, classic::Own::new());
    }

    pub fn set_units(&mut self, units: Units) {
        self.settings.units = units;
        self.settings.save();
        self.brief();
    }

    // Moving around

    pub fn open(&mut self, page: Page) {
        self.cities_open = false;
        self.pages.push(page);
    }

    /// Closes whatever is on top. False when there is nothing left to close.
    pub fn back(&mut self) -> bool {
        if self.cities_open {
            self.close_cities();
        } else if self.pages.last() == Some(&Page::Map) && self.map.close() {
            // Closed what was open over the map.
        } else if matches!(self.pages.last(), None | Some(Page::Day(_))) && self.hour.take().is_some() {
            // Closed the hour's details.
        } else if let Some(page) = self.pages.pop() {
            if page == Page::Settings {
                self.save_server();
            }
        } else {
            match self.step {
                Some(Step::Place) => self.step = Some(Step::Level),
                Some(Step::Source) => self.step = Some(Step::Place),
                _ => return false,
            }
        }
        true
    }

    /// Android's back button and gesture arrive as Escape.
    pub fn on_key(&mut self, event: &KeyEvent, _: &mut Tx) -> bool {
        event.key == Key::Escape && self.back()
    }

    pub fn open_cities(&mut self) {
        self.cities_open = true;
        self.search = Search::default();
        self.locating = Locating::Idle;
    }

    pub fn close_cities(&mut self) {
        self.cities_open = false;
        self.search = Search::default();
    }

    /// Opens the page of the day that begins at `start`, in place of any other day's.
    pub fn open_day(&mut self, start: i64) {
        self.pages.retain(|page| !matches!(page, Page::Day(_)));
        (self.hour, self.classic.sky_hidden) = (None, false);
        self.open(Page::Day(start));
    }

    /// Something on the home screen was tapped. Anyone can send a link, so it only ever goes places.
    pub fn on_link(&mut self, link: &str, _: &mut Tx) {
        if self.step.is_some() {
            return;
        }
        let Some((tap, city)) = widget::read_link(link) else { return };
        // Only one of the places that are followed already, or that a widget is about.
        if let Some(key) = city.filter(|key| self.place().is_none_or(|place| place.key() != *key)) {
            if let Some(index) = self.settings.places.iter().position(|place| place.key() == key) {
                self.go_home();
                self.show_place(index);
            } else {
                let city = self.settings.pinned().find(|city| city.key() == key).cloned();
                if let Some(city) = city {
                    self.go_home();
                    self.add_place(city);
                }
            }
        }
        match tap {
            Tap::Hour(time) => {
                self.go_home();
                self.wanted = Some(time);
            }
            Tap::Day(start) if self.forecast().is_some() => {
                self.go_home();
                self.open_day(start);
            }
            Tap::Setup(id) => {
                self.go_home();
                self.open_widget(id);
            }
            Tap::Alerts if self.forecast().is_some_and(|f| !f.alerts.is_empty()) => {
                self.go_home();
                self.open(Page::Alerts);
            }
            _ => {}
        }
    }

    /// Closes everything that covers the forecast.
    fn go_home(&mut self) {
        while self.cities_open || !self.pages.is_empty() {
            self.back();
        }
    }

    /// Opens the hour that was tapped on the home screen, if it is not over yet.
    fn open_wanted(&mut self, tx: &mut Tx) -> bool {
        let Some(forecast) = self.forecast().filter(|_| self.ad.is_none()) else { return false };
        let ahead = &forecast.hours[forecast.next_day(self.now)];
        let Some(time) = self.wanted else { return false };
        if ahead.iter().any(|hour| hour.time == time) {
            self.hour = Some(time);
            (self.classic.above, self.classic.held) = (true, None);
            tx.scroll_center_in_instant("forecast", format!("hour{time}"));
        }
        self.wanted = None;
        true
    }

    // Places

    pub fn show_place(&mut self, index: usize) {
        self.settings.current = index;
        self.settings.save();
        (self.hour, self.error) = (None, None);
        self.close_cities();
        self.brief();
        self.refresh(false);
        self.ad = None;
        self.take_break();
        self.center_map();
        self.tend_map();
    }

    /// Steps through the places, as swiping the bottom bar does.
    pub fn step_place(&mut self, by: isize, tx: &mut Tx) {
        let count = self.settings.places.len();
        if count > 1 {
            tx.haptic(Haptic::Selection);
            self.show_place((self.settings.current as isize + by).rem_euclid(count as isize) as usize);
        }
    }

    pub fn add_place(&mut self, place: Place) {
        if self.settings.places.is_empty() {
            self.settings.units = Units::of_country(&place.country);
        }
        let places = &mut self.settings.places;
        let known = places.iter().position(|p| if place.here { p.here } else { !p.here && p.key() == place.key() });
        let index = match known {
            Some(index) => {
                places[index] = place;
                index
            }
            // Where you are comes first.
            None if place.here => {
                places.insert(0, place);
                0
            }
            None => {
                places.push(place);
                places.len() - 1
            }
        };
        self.show_place(index);
        if self.step == Some(Step::Place) {
            self.step = Some(Step::Source);
        }
    }

    pub fn remove_place(&mut self, index: usize) {
        if self.settings.places.len() < 2 {
            return;
        }
        self.settings.places.remove(index);
        if self.settings.current >= index {
            self.settings.current = self.settings.current.saturating_sub(1);
        }
        self.settings.save();
        store::tidy(&self.settings);
        (self.hour, self.error) = (None, None);
        self.brief();
        self.refresh(false);
        self.ad = None;
        self.take_break();
    }

    pub fn locate(&mut self) {
        let Some(handle) = &self.handle else { return };
        self.locating = Locating::Busy;
        location::find(handle.clone());
    }

    /// The phone answered. `quiet` updates come from the app itself, not from a tap.
    pub fn located(&mut self, answer: Result<(f64, f64), Locating>, tx: &mut Tx) {
        match answer.map(|(lat, lon)| place::nearest(lat, lon)) {
            Ok(Some(place)) => {
                self.locating = Locating::Idle;
                self.add_place(place);
            }
            Ok(None) => self.locating = Locating::Unavailable,
            Err(problem) => self.locating = problem,
        }
        let found = self.locating == Locating::Idle;
        tx.haptic(Haptic::Notify(if found { HapticOutcome::Success } else { HapticOutcome::Error }));
    }

    /// Searches a moment after typing stops.
    fn watch_search(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let text = self.search.text.text.trim().to_owned();
        if text != self.search.asked {
            self.search.asked = text;
            self.search.due = Some(clock + 0.35);
            tx.wake_after(Duration::from_millis(360));
            if matches!(self.pages.last(), Some(Page::Widget(_))) && !self.search.asked.is_empty() {
                // It is far down that page. This leaves room for the results over the keyboard.
                tx.scroll_center_in("widget", "field");
            }
        }
        if self.search.due.is_none_or(|due| clock < due) {
            return false;
        }
        self.search.due = None;
        self.search_now();
        true
    }

    pub fn search_now(&mut self) {
        let text = self.search.asked.clone();
        self.search.busy = text.chars().count() >= 2;
        if !self.search.busy {
            self.search.results.clear();
            return;
        }
        let Some(handle) = self.handle.clone() else { return };
        let _ = rune::task::spawn("search", move || {
            let found = place::search(&text);
            handle.update(move |s: &mut State, _| {
                // An answer to an older question is of no use.
                if s.search.asked == text {
                    s.search.busy = false;
                    s.search.failed = found.is_err();
                    s.search.results = found.unwrap_or_default();
                }
            });
        });
    }

    // Forecasts

    /// Reads the saved forecast of every place that has none here or an old one, as a widget may have
    /// had it updated. True when that brought a newer one for the place on screen.
    fn load_saved(&mut self) -> bool {
        let mut on_screen = false;
        for place in self.settings.places.iter().chain(&self.widget_city()) {
            let known = self.forecasts.get(&place.key()).filter(|f| f.source == self.settings.source);
            if known.is_some_and(|f| !f.is_due(self.now, STALE)) {
                continue;
            }
            if let Some(saved) = store::load_forecast(place, self.settings.source, self.now)
                && known.is_none_or(|f| f.fetched < saved.fetched)
            {
                on_screen |= self.place().is_some_and(|p| p.key() == place.key());
                self.forecasts.insert(place.key(), Rc::new(saved));
            }
        }
        on_screen
    }

    pub fn set_source(&mut self, source: Source) {
        self.settings.source = source;
        self.settings.save();
        self.error = None;
        self.hour = None;
        self.load_saved();
        self.brief();
        self.refresh(false);
        self.ad = None;
        self.take_break();
    }

    fn save_server(&mut self) {
        let typed = self.server.text.trim().trim_end_matches('/');
        let server = match typed {
            "" => Settings::default().open_meteo_server,
            url if url.starts_with("http://") || url.starts_with("https://") => url.to_owned(),
            name => format!("https://{name}"),
        };
        self.server = TextEdit::new(server.clone());
        if server != self.settings.open_meteo_server {
            self.settings.open_meteo_server = server;
            self.settings.save();
            self.refresh(true);
        }
    }

    /// Fetches every place whose forecast is out of date, the one on screen first, and the city of the
    /// widget whose page is open, unless a widget has already had it updated. `force` is
    /// for when someone asks for it; a source's own "not before" time is still respected.
    pub fn refresh(&mut self, force: bool) {
        if self.step.is_some_and(|step| step != Step::Source) {
            return;
        }
        if !self.frozen && self.load_saved() {
            self.error = None;
            self.rebrief();
        }
        let Some(handle) = self.handle.clone() else { return };
        let source = self.settings.source;
        let age = if force { 60 } else { STALE };
        let current = self.settings.current;
        let mut due: Vec<Place> = Vec::new();
        for (i, place) in self.settings.places.iter().chain(&self.widget_city()).enumerate() {
            let wanted = self.forecast_for(place).is_none_or(|f| f.is_due(self.now, age))
                && !self.fetching.contains(&place.key())
                && due.iter().all(|other| other.key() != place.key());
            if wanted && i == current {
                due.insert(0, place.clone());
            } else if wanted {
                due.push(place.clone());
            }
        }
        if due.is_empty() {
            return;
        }
        self.fetching.extend(due.iter().map(Place::key));
        let server = self.settings.open_meteo_server.clone();
        let _ = rune::task::spawn("forecast", move || {
            for place in due {
                let answer = store::update_forecast(&place, source, &server, age);
                handle.update(move |s: &mut State, _| s.fetched(&place, source, answer));
            }
        });
    }

    fn fetched(&mut self, place: &Place, source: Source, answer: Result<Forecast, Error>) {
        self.fetching.remove(&place.key());
        if source != self.settings.source {
            // The source was changed while this was on its way.
            self.refresh(false);
            return;
        }
        let on_screen = self.place().is_some_and(|p| p.key() == place.key());
        match answer {
            Ok(forecast) => {
                self.forecasts.insert(place.key(), Rc::new(forecast));
                if place.here {
                    // Only now, as the widget shows where the phone was until there is something newer.
                    store::tidy(&self.settings);
                }
                if on_screen {
                    self.error = None;
                    self.rebrief();
                }
            }
            Err(error) if on_screen => {
                self.error = Some(error);
                if self.desk.briefing.is_none() {
                    self.write();
                }
            }
            Err(_) => {}
        }
        self.end_break();
    }

    // The ad break

    /// Cuts to an ad break if what would be on screen is out of date. For the moments of arriving:
    /// a forecast that ages while someone reads it is replaced in place, and an official warning
    /// never waits for a joke.
    pub(super) fn take_break(&mut self) {
        if self.ad.is_some() || self.step.is_some() || self.place().is_none() || self.is_serious() {
            return;
        }
        if self.forecast().is_some_and(|f| !f.is_due(self.now, STALE)) {
            return;
        }
        let lines = lines::LOADING[self.level() as usize];
        let say = &lines[self.desk.random.below(lines.len())];
        let (head, tail) = barry::fill_say(say, &Facts::default()).unwrap_or_default();
        self.desk.change_hand();
        self.ad =
            Some(AdBreak { head, tail, hand: self.desk.hand, writing: self.desk.writing, since: None, over: false });
        (self.hour, self.classic.sky_hidden) = (None, false);
    }

    /// Ends the break once it has lasted long enough and nothing is still on its way.
    fn end_break(&mut self) {
        if self.ad.as_ref().is_some_and(|ad| ad.over) && !self.is_fetching() {
            self.ad = None;
            // Barry writes the forecast as he comes back.
            self.desk.change_hand();
        }
    }

    /// Times the break. True when it has just ended.
    fn time_break(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let Some(ad) = &mut self.ad else { return false };
        let left = *ad.since.get_or_insert(clock) + BREAK - clock;
        if left > 0.0 {
            tx.wake_after(Duration::from_secs_f64(left));
            return false;
        }
        ad.over = true;
        self.end_break();
        self.ad.is_none()
    }

    pub fn finish_onboarding(&mut self) {
        self.step = None;
        self.settings.onboarded = true;
        self.settings.save();
        // He may have written something before the level was picked.
        self.write();
        self.refresh(false);
        self.take_break();
    }

    // Time

    /// Runs at the start of every frame.
    pub fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        self.tick(clock, tx) | self.open_wanted(tx) | self.find_widget(tx)
    }

    /// Settings can open so soon after a widget was placed that it has not been drawn and noted yet.
    fn find_widget(&mut self, tx: &mut Tx) -> bool {
        let Some(&Page::Widget(id)) = self.pages.last() else { return false };
        let is_known = |s: &Self| s.widgets.iter().any(|widget| widget.id == id);
        if self.frozen || is_known(self) {
            return false;
        }
        self.widgets = widget::placed();
        tx.wake_after(Duration::from_millis(300));
        is_known(self)
    }

    fn tick(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = self.watch_search(clock, tx) | self.move_map(clock, tx) | self.time_break(clock, tx);
        // The card draws itself again as this moves; the page stays as it is.
        if self.classic.marks.blend.get_mut().step(clock) {
            self.classic.marks.show_card();
            tx.wake_after(Duration::ZERO);
        }
        let now = jiff::Timestamp::now().as_second();
        if !self.frozen && now / 60 != self.now / 60 {
            let hour_passed = now / HOUR != self.now / HOUR;
            self.now = now;
            if hour_passed {
                self.hour = None;
                self.rebrief();
            }
            self.refresh(false);
            self.tend_map();
            changed = true;
        }
        tx.wake_after(Duration::from_secs(60 - (now.rem_euclid(60)) as u64));
        changed
    }

    /// The app came back on screen.
    pub fn on_visible(&mut self, visible: bool, tx: &mut Tx) {
        if !visible {
            return;
        }
        self.widgets = widget::placed();
        self.tick(tx.clock(), tx);
        self.refresh(false);
        self.take_break();
        // Someone travelling should not have to ask again.
        if self.place().is_some_and(|p| p.here)
            && let Some(handle) = &self.handle
        {
            location::follow(handle.clone());
        }
    }

    /// Moves "where you are" without changing what is on screen, if the phone has travelled far
    /// enough for the weather to differ.
    pub fn followed(&mut self, (lat, lon): (f64, f64)) {
        let Some(index) = self.settings.places.iter().position(|p| p.here) else { return };
        let old = &self.settings.places[index];
        let moved = ((old.lat - lat) * 111.0).hypot((old.lon - lon) * 111.0 * lat.to_radians().cos());
        if moved < 5.0 {
            return;
        }
        if let Some(place) = place::nearest(lat, lon) {
            self.settings.places[index] = place;
            self.settings.save();
            self.brief();
            self.refresh(false);
            self.take_break();
        }
    }

    pub fn on_network(&mut self, status: NetworkStatus, _: &mut Tx) {
        if status.online && matches!(self.error, Some(Error::Offline(_))) {
            self.refresh(true);
        }
        if status.online {
            self.retry_map();
        }
    }

    /// Puts a ready-made forecast on screen. Used for screenshots.
    #[cfg(debug_assertions)]
    pub fn show_sample(&mut self, place: Place, forecast: Forecast, now: i64, hand: usize) {
        self.now = now;
        self.frozen = true;
        self.desk.random = barry::Random(3);
        self.step = None;
        self.settings.source = forecast.source;
        self.forecasts.insert(place.key(), Rc::new(forecast));
        self.settings.places = vec![place];
        self.settings.current = 0;
        self.brief();
        self.desk.hand = hand;
    }

    /// Drops every forecast, as on a first launch with no connection. Used for screenshots.
    #[cfg(debug_assertions)]
    pub fn forget(&mut self) {
        self.forecasts.clear();
        self.error = Some(Error::Offline("not asked".into()));
        self.brief();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{demo, view};
    use rune::{Env, Runtime};

    /// The rain scene, with its forecast downloaded this many seconds ago.
    fn aged(age: i64) -> Runtime<State> {
        let mut state = State::new(None, Settings::default());
        let (_, set) = demo::SCENES.iter().find(|(name, _)| *name == "rain").unwrap();
        set(&mut state);
        let key = state.place().unwrap().key();
        let forecast = Rc::make_mut(state.forecasts.get_mut(&key).unwrap());
        (forecast.fetched, forecast.expires) = (state.now - age, None);
        let mut rt = Runtime::new(state, view, (360.0, 800.0), Env::new(true, 1.0));
        rt.poll = Some(State::poll);
        rt
    }

    fn wait(rt: &mut Runtime<State>, seconds: f64) {
        for _ in 0..(seconds * 60.0) as usize {
            rt.frame(1.0 / 60.0);
        }
    }

    /// Opens the app again, with a download on its way if `fetching`.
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
            s.fetched(&place, s.settings.source, Ok(forecast));
        });
    }

    #[test]
    fn an_old_forecast_waits_behind_the_ad_break_for_the_new_one() {
        let mut rt = aged(STALE + 60);
        reopen(&mut rt, true);
        assert!(rt.state.ad.is_some());
        wait(&mut rt, 5.0);
        assert!(rt.state.ad.is_some(), "ended with the download still out");
        arrive(&mut rt);
        wait(&mut rt, 0.1);
        assert!(rt.state.ad.is_none());
    }

    #[test]
    fn a_forecast_that_a_widget_updated_is_used_without_an_ad_break() {
        let mut rt = aged(0);
        rt.update(|s, _| {
            // A place that no other test saves a forecast for, and the real clock.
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
        let update = |s: &State| store::update_forecast(s.place().unwrap(), s.settings.source, nobody, STALE);
        assert!(update(&rt.state).is_ok(), "downloaded what is already there");

        // What is saved can also be the older one.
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
        store::remove(&format!("forecast_{}_{:?}.json", rt.state.place().unwrap().key(), rt.state.settings.source));
    }

    #[test]
    fn the_ad_break_holds_for_two_seconds() {
        let mut rt = aged(STALE + 60);
        reopen(&mut rt, true);
        wait(&mut rt, 0.1);
        arrive(&mut rt);
        wait(&mut rt, 1.6);
        assert!(rt.state.ad.is_some(), "cut short");
        wait(&mut rt, 0.6);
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
