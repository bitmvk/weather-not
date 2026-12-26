use super::{Kind, Painter, Phone, Picture, PictureSize, Placed, Spot, Widget};
use crate::appearance::Appearance;
use crate::barry::{Briefing, Level};
use crate::place::Place;
use crate::store::{self, Settings};
use crate::ui::design;
use crate::ui::desk::Desk;
use crate::ui::failures::Failures;
use crate::units::UnixSeconds;
use crate::weather::{FORECAST_GETS_STALE_AFTER, Forecast, Source};
use serde::{Deserialize, Serialize};
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

const PLACED_FILE: &str = "widgets.json";

fn notes_file(id: i32) -> String {
    format!("widget_{id}.json")
}

type Listener = Box<dyn Fn(Vec<Placed>) + Send>;
static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

pub fn placed() -> Vec<Placed> {
    store::read(PLACED_FILE).unwrap_or_default()
}

pub fn on_placed(listener: impl Fn(Vec<Placed>) + Send + 'static) {
    *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(listener));
}

fn set_placed(now: Vec<Placed>) {
    let before = placed();
    if before == now {
        return;
    }
    for gone in before.iter().filter(|old| now.iter().all(|new| new.id != old.id)) {
        store::remove(&notes_file(gone.id));
    }
    store::write(PLACED_FILE, &now);
    if let Some(listener) = &*LISTENER.lock().unwrap_or_else(PoisonError::into_inner) {
        listener(now);
    }
}

pub struct Wanted {
    pub size: PictureSize,
    pub is_dark: bool,
}

pub struct ToDraw {
    pub id: i32,
    pub kind: Kind,
    pub pictures: Vec<Wanted>,
}

impl ToDraw {
    fn placed(&self) -> Placed {
        let points = self.pictures.iter().map(|wanted| wanted.size.in_points());
        let on_a_phone_held_upright = points.min_by(|a, b| a[0].total_cmp(&b[0])).expect("a widget has a size");
        Placed { id: self.id, kind: self.kind, size_in_points: on_a_phone_held_upright }
    }
}

pub fn draw_every_widget(
    all: &[ToDraw],
    phone: Phone,
    mut show: impl FnMut(&ToDraw, Vec<Picture>) -> Result<(), String>,
) -> Result<Option<i64>, String> {
    let placed: Vec<Placed> = all.iter().map(ToDraw::placed).collect();
    set_placed(placed.clone());
    if all.is_empty() {
        return Ok(None);
    }
    let (home, mut painter, mut first_due) = (HomeScreen::read(), Painter::new()?, None);
    let mut all_shown = Ok(());
    for (to_draw, placed) in all.iter().zip(&placed) {
        let (widget, due) = home.widget(placed, phone);
        first_due = first_due.into_iter().chain(due).min();
        let mut draw = |wanted: &Wanted| {
            let appearance = Appearance { is_dark: wanted.is_dark, ..phone.appearance };
            let widget = Widget { phone: Phone { appearance, ..phone }, ..widget.clone() };
            Rc::new(widget).draw(&mut painter, &wanted.size)
        };
        let shown = show(to_draw, to_draw.pictures.iter().map(&mut draw).collect());
        all_shown = all_shown.and(shown.inspect_err(|error| eprintln!("widget {}: {error}", placed.id)));
    }
    all_shown.map(|()| first_due)
}

pub fn follows_the_phone() -> bool {
    design::find_or_first(&Settings::load().design_id).follows_the_phone()
}

pub fn fetch_what_is_due_blocking() {
    let home = HomeScreen::read();
    let (source, server) = (home.settings.source, &home.settings.open_meteo_server);
    let choices: Vec<_> = placed().iter().map(|placed| home.settings.widget(placed)).collect();
    let mut places: Vec<&Place> = Vec::new();
    for place in choices.iter().filter_map(|choice| home.wanted(&choice.spot)) {
        if places.iter().all(|other| other.key() != place.key()) {
            places.push(place);
        }
    }
    let mut failures = Failures::default();
    for place in places {
        if let Err(error) = store::update_forecast_blocking(place, source, server, FORECAST_GETS_STALE_AFTER) {
            failures.note(place, source, error);
        }
    }
    failures.save_for_the_widgets();
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Notes {
    desk: Desk,
    #[serde(rename = "level")]
    wrote_at: Option<Level>,
    shown: Option<(Place, Source)>,
}

#[derive(Default)]
struct Showing {
    place: Option<Place>,
    forecast: Option<Rc<Forecast>>,
}

struct HomeScreen {
    settings: Settings,
    failures: Failures,
    now: UnixSeconds,
}

impl HomeScreen {
    fn read() -> HomeScreen {
        HomeScreen {
            settings: Settings::load(),
            failures: Failures::read_those_of_the_widgets(),
            now: jiff::Timestamp::now().as_second(),
        }
    }

    fn wanted<'a>(&'a self, spot: &'a Spot) -> Option<&'a Place> {
        self.settings.place_of(spot).filter(|_| self.settings.onboarded)
    }

    fn widget(&self, placed: &Placed, phone: Phone) -> (Widget, Option<i64>) {
        let (settings, choice, file) = (&self.settings, self.settings.widget(placed), notes_file(placed.id));
        let mut notes: Notes = store::read(&file).unwrap_or_default();
        let find = |place: &Place, source| store::load_forecast(place, source, self.now).map(Rc::new);
        let showing = self.show(&choice.spot, notes.shown.as_ref(), find);
        let level = choice.level.unwrap_or(settings.level);
        if self.update(&mut notes, &showing, level, &choice.spot) {
            store::write(&file, &notes);
        }
        let due = self.seconds_until_due(&choice.spot, &showing);
        let widget = Widget {
            design: design::find_or_first(&settings.design_id),
            always_print: settings.always_print,
            units: settings.units(),
            choice,
            now: self.now,
            place: showing.place,
            forecast: showing.forecast,
            desk: notes.desk,
            phone,
        };
        (widget, due)
    }

    fn show(
        &self,
        spot: &Spot,
        before: Option<&(Place, Source)>,
        find: impl Fn(&Place, Source) -> Option<Rc<Forecast>>,
    ) -> Showing {
        let Some(wanted) = self.wanted(spot) else { return Showing::default() };
        let found = |place: &Place, source| {
            find(place, source).map(|forecast| Showing { place: Some(place.clone()), forecast: Some(forecast) })
        };
        let what_was_shown_before = || before.and_then(|(place, source)| found(place, *source));
        let nothing_yet = || Showing { place: Some(wanted.clone()), forecast: None };
        found(wanted, self.settings.source).or_else(what_was_shown_before).unwrap_or_else(nothing_yet)
    }

    fn seconds_until_due(&self, spot: &Spot, showing: &Showing) -> Option<i64> {
        let wanted = self.wanted(spot)?;
        let is_what_is_wanted = |forecast: &&Rc<Forecast>| {
            let is_here = showing.place.as_ref().is_some_and(|place| place.key() == wanted.key());
            is_here && forecast.source == self.settings.source
        };
        let forecast = showing.forecast.as_ref().filter(is_what_is_wanted);
        Some(forecast.map_or(0, |f| (f.is_due_at(FORECAST_GETS_STALE_AFTER) - self.now).max(0)))
    }

    fn update(&self, notes: &mut Notes, showing: &Showing, level: Level, spot: &Spot) -> bool {
        let known = showing.place.as_ref().zip(showing.forecast.as_deref());
        let briefing = known.map(|(place, f)| Briefing::new(f, place, self.settings.units(), self.now));
        let has_no_story_to_stick_to = briefing.is_none();
        let is_news = has_no_story_to_stick_to || briefing != notes.desk.briefing || notes.wrote_at != Some(level);
        if is_news {
            let error = self.wanted(spot).and_then(|place| self.failures.of(place, self.settings.source));
            notes.desk.briefing = briefing;
            notes.desk.write(level, error);
            notes.wrote_at = Some(level);
        }
        let shown = known.map(|(place, forecast)| (place.clone(), forecast.source));
        let shows_something_else = shown != notes.shown;
        notes.shown = shown;
        is_news || shows_something_else
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Choice, sample};
    use super::*;
    use crate::net::Error;
    use crate::weather::HOUR;

    fn home_screen_in_the_rain() -> (HomeScreen, Widget) {
        let widget = sample("rain", "", Choice::default()).unwrap();
        let (places, source) = (vec![widget.place.clone().unwrap()], widget.forecast.as_ref().unwrap().source);
        let settings = Settings { onboarded: true, places, source, ..Settings::default() };
        (HomeScreen { settings, failures: Failures::default(), now: widget.now }, widget)
    }

    #[test]
    fn choices_are_kept() {
        let mut settings =
            Settings { level_of_widgets_from_before_alpha_32: Some(Level::OnAir), ..Settings::default() };
        let placed = Placed { kind: Kind::Graph, ..Placed::not_drawn_yet(4) };
        assert_eq!(settings.widget(&placed).level, Some(Level::OnAir), "from before each had its own");
        assert_eq!(settings.widget(&placed).kind(), Kind::Graph, "as in Android's list");
        let spot = Spot::of(&home_screen_in_the_rain().1.place.unwrap());
        let choice = Choice { kind: Some(Kind::Week), spot, level: None, see_through: true, fact: None };
        settings.widgets.insert(4, choice.clone());
        let read: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(read.widget(&placed), choice);
    }

    #[test]
    fn the_old_forecast_stays_until_the_new_one_is_there() {
        let (mut home, widget) = home_screen_in_the_rain();
        let (old, mut forecast) = (widget.place.unwrap(), Forecast::clone(&widget.forecast.unwrap()));
        (forecast.fetched, forecast.expires) = (home.now, None);
        let (source, forecast) = (forecast.source, Rc::new(forecast));
        let new = Place { name: "Elsewhere".into(), lat: old.lat + 1.0, ..old.clone() };
        home.settings.places = vec![new.clone()];
        let before = Some((old.clone(), source));
        let show = |home: &HomeScreen, before: Option<&(Place, Source)>, saved: &[&Place]| {
            let find = |place: &Place, from| (from == source && saved.contains(&place)).then(|| forecast.clone());
            let showing = home.show(&Spot::App, before, find);
            let due = home.seconds_until_due(&Spot::App, &showing);
            (showing.place.map(|place| place.name), showing.forecast.is_some(), due)
        };

        let (old_name, new_name) = (Some(old.name.clone()), Some(new.name.clone()));
        assert_eq!(show(&home, before.as_ref(), &[&old]), (old_name.clone(), true, Some(0)));
        assert_eq!(
            show(&home, before.as_ref(), &[&old, &new]),
            (new_name.clone(), true, Some(FORECAST_GETS_STALE_AFTER))
        );
        assert_eq!(show(&home, before.as_ref(), &[]), (new_name.clone(), false, Some(0)));
        assert_eq!(show(&home, None, &[&old]), (new_name, false, Some(0)));

        home.settings.places = vec![old.clone()];
        home.settings.source = Source::ALL.into_iter().find(|&other| other != source).unwrap();
        assert_eq!(show(&home, before.as_ref(), &[&old]), (old_name, true, Some(0)), "another source");
        home.settings.onboarded = false;
        assert_eq!(show(&home, before.as_ref(), &[&old]), (None, false, None));
    }

    #[test]
    fn barry_only_writes_again_when_there_is_news() {
        let (mut home, widget) = home_screen_in_the_rain();
        let showing = Showing { place: widget.place, forecast: widget.forecast };
        let mut notes = Notes::default();
        let update = |home: &HomeScreen, notes: &mut Notes, level| home.update(notes, &showing, level, &Spot::App);
        assert!(update(&home, &mut notes, Level::OffAir));
        let written = notes.desk.writing;
        assert!(!update(&home, &mut notes, Level::OffAir), "nothing has changed");
        assert_eq!(notes.desk.writing, written);
        assert!(update(&home, &mut notes, Level::Drunk));
        home.now += 6 * HOUR;
        assert!(update(&home, &mut notes, Level::Drunk));
        assert!(!update(&home, &mut notes, Level::Drunk));
        let read: Notes = serde_json::from_str(&serde_json::to_string(&notes).unwrap()).unwrap();
        assert_eq!(
            (read.desk.briefing, read.desk.script),
            (notes.desk.briefing, notes.desk.script),
            "lost in the file"
        );
    }

    #[test]
    fn a_widget_without_a_forecast_says_why() {
        let (mut home, widget) = home_screen_in_the_rain();
        let (place, source) = (widget.place.unwrap(), home.settings.source);
        let waiting = Showing { place: Some(place.clone()), forecast: None };
        let words = |home: &HomeScreen| {
            let mut notes = Notes::default();
            assert!(home.update(&mut notes, &waiting, Level::OffAir, &Spot::App));
            notes.desk.script
        };
        let while_loading = words(&home);
        home.failures.note(&place, source, Error::NotCovered);
        assert_ne!(words(&home), while_loading);
        home.settings.source = Source::ALL.into_iter().find(|&other| other != source).unwrap();
        assert_eq!(words(&home), while_loading, "the other source has not failed");
    }

    #[test]
    fn a_widget_is_placed_in_the_size_it_has_on_a_phone_held_upright() {
        let size = |width, height| PictureSize { pixels: [width, height], pixels_per_point: 2.0 };
        let (upright, sideways) = ([720, 400], [1000, 220]);
        for sizes in [[upright, sideways], [sideways, upright]] {
            let pictures = sizes.map(|[width, height]| Wanted { size: size(width, height), is_dark: false }).into();
            assert_eq!(ToDraw { id: 1, kind: Kind::Week, pictures }.placed().size_in_points, [360.0, 200.0]);
        }
    }
}
