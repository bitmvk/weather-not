//! The forecast on the home screen. There can be several widgets, each with its own choice of what it
//! shows and where.
//!
//! Android shows a picture there, not a running app. So this draws one, and lists the parts of it
//! that can be tapped. `crate::home_screen` hands both to Android.

use super::FONTS;
use super::design;
use super::desk::Desk;
pub use super::offscreen::Painter;
use super::parts::family;
use crate::barry::{Briefing, Level};
use crate::net::Error;
use crate::place::Place;
use crate::store::{self, Settings};
use crate::weather::{Forecast, STALE, Source};
use rune::{Cx, El, Env, Runtime};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// The widgets on the home screen, for the app to know.
const PLACED_FILE: &str = "widgets.json";
/// Remembers how the last downloads failed.
const FAILURES_FILE: &str = "widget_failures.json";

/// What a widget shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Forecast,
    Barry,
    Week,
    Hours,
    Graph,
    Small,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Forecast, Kind::Barry, Kind::Week, Kind::Hours, Kind::Graph, Kind::Small];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Forecast => "Forecast",
            Kind::Barry => "Just Barry",
            Kind::Week => "Week",
            Kind::Hours => "Hours",
            Kind::Graph => "Graph",
            Kind::Small => "Small",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Kind::Forecast => "His line, the temperature and the next hours.",
            Kind::Barry => "Only his words, as big as they go.",
            Kind::Week => "Seven days, with their highs, lows and rain.",
            Kind::Hours => "The next hours one by one, with their sky, temperature and rain.",
            Kind::Graph => "Temperature, rain and daylight over the next 24 hours.",
            Kind::Small => "His line and the temperature. Fits two by two.",
        }
    }
}

/// Which place a widget is about.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Spot {
    /// The one the app is on.
    #[default]
    App,
    /// Where the phone is.
    Here,
    /// This one for good, whatever happens to the cities in the app.
    City(Place),
    /// The one with this key, from before widgets kept a city of their own. Loading the settings makes
    /// it one.
    At(String),
}

impl Spot {
    /// The place it is now, or the one the app is on if the phone is not followed any more.
    pub fn find<'a>(&'a self, settings: &'a Settings) -> Option<&'a Place> {
        let known = match self {
            Spot::App | Spot::At(_) => None,
            Spot::Here => settings.places.iter().find(|place| place.here),
            Spot::City(city) => Some(city),
        };
        known.or_else(|| settings.place())
    }

    pub fn city(&self) -> Option<&Place> {
        if let Spot::City(city) = self { Some(city) } else { None }
    }

    pub fn is(&self, place: &Place) -> bool {
        match self {
            Spot::App => false,
            Spot::Here => place.here,
            Spot::City(city) => !place.here && place.key() == city.key(),
            Spot::At(key) => !place.here && place.key() == *key,
        }
    }

    /// The choice of one of the places.
    pub fn of(place: &Place) -> Spot {
        if place.here { Spot::Here } else { Spot::City(place.clone()) }
    }
}

/// What was chosen for one widget.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// The one taken from Android's list if not set.
    pub kind: Option<Kind>,
    pub spot: Spot,
    /// How rude he is there, where others can see him. The same as in the app if not set.
    pub level: Option<Level>,
    /// The wallpaper shows instead of the sky.
    pub see_through: bool,
}

impl Choice {
    pub fn kind(&self) -> Kind {
        self.kind.unwrap_or_default()
    }
}

/// A widget on the home screen: the number Android gave it, which one in Android's list it was, and its
/// size in points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub id: i32,
    #[serde(default)]
    pub kind: Kind,
    pub size: [f32; 2],
}

impl Placed {
    /// What to go by for a widget that nothing is known about yet.
    pub fn unknown(id: i32) -> Placed {
        Placed { id, kind: Kind::Forecast, size: [360.0, 180.0] }
    }
}

/// The widgets there are, as of the last drawing.
pub fn placed() -> Vec<Placed> {
    store::read(PLACED_FILE).unwrap_or_default()
}

/// Notes which widgets there are, and forgets what was written for the others.
pub fn set_placed(now: &[Placed]) {
    let before = placed();
    if before != now {
        for gone in before.iter().filter(|old| now.iter().all(|new| new.id != old.id)) {
            store::remove(&file(gone.id));
        }
        store::write(PLACED_FILE, &now);
    }
}

/// Remembers Barry's line on one widget from one drawing to the next.
fn file(id: i32) -> String {
    format!("widget_{id}.json")
}

/// What a tap does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    /// Opens the app as it was.
    Open,
    /// Opens the app at the hour that starts then.
    Hour(i64),
    /// Opens the page of the day that starts then.
    Day(i64),
    /// Opens the official warnings.
    Alerts,
    /// Opens the settings of the widget with this number.
    Setup(i32),
}

impl Tap {
    /// As a link, which is how it reaches the app.
    pub fn link(self) -> String {
        match self {
            Tap::Open => "weathernot://open".into(),
            Tap::Hour(time) => format!("weathernot://hour/{time}"),
            Tap::Day(start) => format!("weathernot://day/{start}"),
            Tap::Alerts => "weathernot://alerts".into(),
            Tap::Setup(id) => format!("weathernot://widget/{id}"),
        }
    }

    pub fn read(link: &str) -> Option<Tap> {
        let link = link.strip_prefix("weathernot://")?;
        match link.split_once('/') {
            None if link == "open" => Some(Tap::Open),
            None if link == "alerts" => Some(Tap::Alerts),
            Some(("hour", time)) => time.parse().ok().map(Tap::Hour),
            Some(("day", start)) => start.parse().ok().map(Tap::Day),
            Some(("widget", id)) => id.parse().ok().map(Tap::Setup),
            _ => None,
        }
    }
}

/// Comes before the key of the place in a link, when that is not the one the app is on.
const AT: &str = "?at=";

/// Takes a link apart: what to open, and the key of the place.
pub fn read_link(link: &str) -> Option<(Tap, Option<&str>)> {
    let (link, key) = link.split_once(AT).map_or((link, None), |(link, key)| (link, Some(key)));
    Some((Tap::read(link)?, key))
}

/// A part that can be tapped.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Zone {
    /// How far it is from the left, top, right and bottom edge, in pixels.
    pub inset: [i32; 4],
    /// For screen readers.
    pub label: String,
    /// What to open in the app.
    pub link: String,
}

/// One drawing. The last zones are on top.
pub struct Picture {
    pub pixels: Vec<u8>,
    pub zones: Vec<Zone>,
}

/// What Barry wrote for a widget, how rude he was then, and whose forecast it was.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    desk: Desk,
    level: Option<Level>,
    shown: Option<(Place, Source)>,
}

/// A download that failed: the key of the place, the source, and why.
type Failure = (String, Source, Error);

/// Everything that is on a widget.
pub struct Widget {
    pub settings: Settings,
    pub choice: Choice,
    pub now: i64,
    /// Where the forecast is for: the place that is wanted, or the one shown before while there is
    /// nothing for that yet. Nothing before the first questions have been answered.
    pub place: Option<Place>,
    pub forecast: Option<Forecast>,
    pub desk: Desk,
    /// The wallpaper is a light one.
    pub on_light: bool,
}

impl Widget {
    /// Reads what the app saved. Barry writes something else when the weather or his level has
    /// changed.
    pub fn load(placed: &Placed) -> Widget {
        let settings = Settings::load();
        let choice = settings.widget(placed);
        let now = jiff::Timestamp::now().as_second();
        let file = file(placed.id);
        let Saved { desk, level: wrote_at, shown: before } = store::read(&file).unwrap_or_default();
        let find = |place: &Place, source| store::load_forecast(place, source, now);
        let (place, forecast) = pick(&settings, &choice.spot, before.as_ref(), find);
        let mut widget = Widget { settings, choice, now, place, forecast, desk, on_light: false };
        let level = widget.choice.level.unwrap_or(widget.settings.level);
        // Without a forecast there is no story to stick to.
        let is_news = widget.brief() || wrote_at != Some(level) || widget.forecast.is_none();
        if is_news {
            let failures: Vec<Failure> = store::read(FAILURES_FILE).unwrap_or_default();
            let error = failures.iter().find(|failure| widget.is_about(failure)).map(|(_, _, error)| error);
            widget.desk.write(level, error);
        }
        let shown = widget.place.clone().zip(widget.forecast.as_ref().map(|f| f.source));
        if is_news || shown != before {
            store::write(&file, &Saved { desk: widget.desk.clone(), level: Some(level), shown });
        }
        widget
    }

    /// Tells Barry about the forecast. True when that is news to him.
    fn brief(&mut self) -> bool {
        let known = self.place.as_ref().zip(self.forecast.as_ref());
        let fresh = known.map(|(place, f)| Briefing::new(f, place, self.settings.units, self.now));
        let is_news = fresh != self.desk.briefing;
        self.desk.briefing = fresh;
        is_news
    }

    /// The place it should be about.
    fn wanted(&self) -> Option<&Place> {
        wanted(&self.settings, &self.choice.spot)
    }

    /// Whether a failure was for the place and the source that are wanted now.
    fn is_about(&self, (key, source, _): &Failure) -> bool {
        *source == self.settings.source && self.wanted().is_some_and(|place| place.key() == *key)
    }

    /// In how many seconds there should be a newer forecast. None are left if it is time, or if this one
    /// is for another place or source. Nothing when no forecast is wanted.
    pub fn due_in(&self) -> Option<i64> {
        let wanted = self.wanted()?;
        let is_here = self.place.as_ref().is_some_and(|place| place.key() == wanted.key());
        let forecast = self.forecast.as_ref().filter(|f| is_here && f.source == self.settings.source);
        Some(forecast.map_or(0, |f| (f.due_at(STALE) - self.now).max(0)))
    }

    /// Draws it in a size given in pixels. A point is `scale` pixels.
    pub fn draw(self, painter: &mut Painter, size: [u32; 2], scale: f32) -> Picture {
        let widget = Rc::new(self);
        let mut runtime = widget.lay_out(size, scale, |runtime| painter.attach(runtime));
        let zones = zones(&runtime, size, scale);
        let mut pixels = painter.paint(&mut runtime, size);
        if widget.choice.see_through {
            super::offscreen::shade(&mut pixels, size, scale, widget.on_light);
        }
        Picture { pixels, zones }
    }

    /// `prepare` gets the runtime before its first frame.
    fn lay_out(
        self: &Rc<Self>,
        size: [u32; 2],
        scale: f32,
        prepare: impl FnOnce(&mut Runtime<Rc<Widget>>),
    ) -> Runtime<Rc<Widget>> {
        let [width, height] = size.map(|pixels| pixels as f32 / scale);
        let mut runtime = Runtime::new(self.clone(), view, (width, height), Env::new(true, scale));
        for font in FONTS {
            runtime.add_static_font(font);
        }
        runtime.set_font_families(family::PRINT, "ui-monospace");
        // The home screen shows around the round corners.
        runtime.set_transparent(true);
        prepare(&mut runtime);
        // Until the pen has come to rest.
        for _ in 0..240 {
            runtime.frame(1.0 / 60.0);
        }
        runtime
    }
}

fn view(widget: &Rc<Widget>, cx: &mut Cx<Rc<Widget>>) -> El {
    let design = design::find(&widget.settings.design);
    (design.widget)(widget, cx.window_size().into())
}

/// Updates every forecast that a widget is due. Blocks. When one fails, the old one stays.
pub fn fetch() {
    let mut asked = Vec::new();
    let mut failures: Vec<Failure> = Vec::new();
    for placed in placed() {
        let widget = Widget::load(&placed);
        let Some(place) = widget.wanted().filter(|place| widget.due_in() == Some(0) && !asked.contains(&place.key()))
        else {
            continue;
        };
        let source = widget.settings.source;
        asked.push(place.key());
        if let Err(error) = store::update_forecast(place, source, &widget.settings.open_meteo_server, STALE) {
            failures.push((place.key(), source, error));
        }
    }
    store::write(FAILURES_FILE, &failures);
}

/// The place a widget should be about. Nothing before the first questions have been answered.
fn wanted<'a>(settings: &'a Settings, spot: &'a Spot) -> Option<&'a Place> {
    spot.find(settings).filter(|_| settings.onboarded)
}

/// What to show: the forecast for the place that is wanted, or what was shown before until there is
/// one. `find` looks for a saved forecast.
fn pick(
    settings: &Settings,
    spot: &Spot,
    before: Option<&(Place, Source)>,
    find: impl Fn(&Place, Source) -> Option<Forecast>,
) -> (Option<Place>, Option<Forecast>) {
    let Some(wanted) = wanted(settings, spot) else { return (None, None) };
    let found = |place: &Place, source| Some((Some(place.clone()), Some(find(place, source)?)));
    found(wanted, settings.source)
        .or_else(|| before.and_then(|(place, source)| found(place, *source)))
        .unwrap_or_else(|| (Some(wanted.clone()), None))
}

/// The parts that can be tapped, by the links that `face::on_tap` gave them.
fn zones(runtime: &Runtime<Rc<Widget>>, [width, height]: [u32; 2], scale: f32) -> Vec<Zone> {
    let widget = &runtime.state;
    let place = widget.place.as_ref().filter(|_| widget.choice.spot != Spot::App);
    let at = place.map_or(String::new(), |place| format!("{AT}{}", place.key()));
    let zone = |e: rune::ElementInfo| {
        let tap = Tap::read(e.key.as_deref()?)?;
        let [left, top, w, h] = e.rect.map(|v| (v * scale).round() as i32);
        let inset = [left, top, width as i32 - left - w, height as i32 - top - h].map(|v| v.max(0));
        Some(Zone { inset, label: e.label.unwrap_or_default(), link: tap.link() + &at })
    };
    runtime.elements().into_iter().filter_map(zone).collect()
}

/// Made-up weather for looking at a widget without a phone. Debug builds only.
#[cfg(debug_assertions)]
pub fn sample(scene: &str, choice: Choice) -> Option<Widget> {
    let mut state = super::app::State::new(None, Settings::default());
    let (_, set) = super::demo::SCENES.iter().find(|(name, _)| *name == scene)?;
    set(&mut state);
    let hand = state.desk.hand;
    if let Some(level) = choice.level {
        state.desk.write(level, None);
        // The hand the scene is made for.
        state.desk.hand = hand;
    }
    let settings = Settings { onboarded: true, ..state.settings.clone() };
    let (place, forecast) = (state.place().cloned(), state.forecast().map(|f| (**f).clone()));
    Some(Widget { now: state.now, choice, place, forecast, desk: state.desk, settings, on_light: false })
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::ui::design::{DESIGNS, Design};
    use crate::ui::face::ROUND;

    /// From the smallest there is.
    const SIZES: [[u32; 2]; 6] = [[110, 110], [170, 110], [250, 110], [110, 220], [170, 180], [360, 215]];

    fn of(kind: Kind) -> Choice {
        Choice { kind: Some(kind), ..Choice::default() }
    }

    /// Everything that can be tapped, at a scale of one.
    fn tapped(design: &Design, scene: &str, choice: Choice, size: [u32; 2]) -> Vec<Zone> {
        zones(&Rc::new(in_design(design, scene, choice)).lay_out(size, 1.0, |_| ()), size, 1.0)
    }

    fn in_design(design: &Design, scene: &str, choice: Choice) -> Widget {
        let mut widget = sample(scene, choice).unwrap();
        widget.settings.design = design.id.into();
        widget
    }

    #[test]
    fn links_say_what_they_do() {
        for tap in [Tap::Open, Tap::Hour(1_790_000_000), Tap::Day(1_790_000_000), Tap::Alerts, Tap::Setup(12)] {
            assert_eq!(read_link(&tap.link()), Some((tap, None)));
            assert_eq!(read_link(&format!("{}?at=48.85_2.35", tap.link())), Some((tap, Some("48.85_2.35"))));
        }
        for link in ["", "weathernot://", "weathernot://hour/", "weathernot://hour/soon", "https://hour/1"] {
            assert_eq!(read_link(link), None, "{link}");
        }
    }

    #[test]
    fn every_size_has_its_zones_side_by_side() {
        let sizes = [([250, 110], 4), ([360, 180], 7), ([411, 300], 8), ([800, 150], 8)];
        for (design, (size, count)) in DESIGNS.iter().flat_map(|design| sizes.map(|size| (design, size))) {
            let zones = tapped(design, "rain", of(Kind::Forecast), size);
            assert_eq!(zones[0].inset, [0; 4], "the app opens from anywhere else");
            assert_eq!(zones[0].link, Tap::Open.link());
            assert_eq!(zones[1].link, Tap::Open.link(), "his line opens it too");
            let hours = &zones[2..];
            assert_eq!(hours.len(), count, "{size:?}");
            assert!(hours[0].label.starts_with("Now, 10°"), "{}", hours[0].label);
            for pair in hours.windows(2) {
                let end = size[0] as i32 - pair[0].inset[2];
                assert!((end - pair[1].inset[0]).abs() <= 1, "a gap or an overlap: {pair:?}");
                assert_eq!(pair[0].inset[3], 0, "reaches the bottom");
            }
            assert!(size[1] as i32 - zones[1].inset[3] <= hours[0].inset[1], "his line covers the hours");
        }
    }

    #[test]
    fn every_kind_opens_what_it_shows() {
        for design in DESIGNS {
            let count = |kind, size, link: &str| {
                let zones = tapped(design, "rain", of(kind), size);
                assert_eq!(zones[0].inset, [0; 4], "{kind:?}");
                zones.iter().filter(|zone| zone.link.starts_with(link)).count()
            };
            assert_eq!(count(Kind::Week, [360, 180], "weathernot://day/"), 7);
            assert!(count(Kind::Week, [170, 180], "weathernot://day/") >= 3);
            assert!(count(Kind::Hours, [360, 180], "weathernot://hour/") >= 7);
            assert_eq!(count(Kind::Graph, [360, 180], "weathernot://hour/"), 8);
            for kind in [Kind::Barry, Kind::Small] {
                assert_eq!(count(kind, [360, 180], "weathernot://open"), 2);
            }
        }
    }

    #[test]
    fn a_warning_opens_the_warnings() {
        for (design, kind) in DESIGNS.iter().flat_map(|design| Kind::ALL.map(|kind| (design, kind))) {
            for size in SIZES {
                let zones = tapped(design, "warning", of(kind), size);
                let warning = zones.iter().find(|zone| zone.link == Tap::Alerts.link()).expect("no warning");
                assert!(warning.label.starts_with("Winter Storm Warning"), "{kind:?} {size:?}: {}", warning.label);
            }
            assert_eq!(tapped(design, "loading", of(kind), [360, 180]).len(), 1);
        }
    }

    #[test]
    fn a_widget_of_another_city_opens_that_one() {
        let widget = sample("rain", Choice::default()).unwrap();
        let place = widget.place.unwrap();
        let choice = Choice { spot: Spot::of(&place), ..of(Kind::Week) };
        for zone in tapped(&DESIGNS[0], "rain", choice, [360, 180]) {
            assert_eq!(read_link(&zone.link).unwrap().1, Some(&*place.key()));
        }
    }

    #[test]
    fn a_widget_finds_its_city() {
        let mut settings = sample("rain", Choice::default()).unwrap().settings;
        let town = settings.places[0].clone();
        let here = Place { name: "Here".into(), lat: 1.0, here: true, ..town.clone() };
        settings.places.push(here.clone());
        let name = |spot: Spot, settings: &Settings| spot.find(settings).unwrap().name.clone();
        assert_eq!(name(Spot::App, &settings), town.name);
        assert_eq!(name(Spot::of(&here), &settings), "Here");
        settings.current = 1;
        assert_eq!(name(Spot::App, &settings), "Here");
        assert_eq!(name(Spot::of(&town), &settings), town.name);
        // The phone moves, and the widget goes with it.
        settings.places[1].lat = 2.0;
        assert_eq!(name(Spot::of(&here), &settings), "Here");
        settings.places.remove(0);
        settings.current = 0;
        assert_eq!(name(Spot::of(&town), &settings), town.name, "it stays when the app forgets the city");
        settings.places = vec![town.clone()];
        assert_eq!(name(Spot::Here, &settings), town.name, "the phone is not followed any more");
    }

    #[test]
    fn widgets_from_before_get_a_city_of_their_own() {
        let mut settings = sample("rain", Choice::default()).unwrap().settings;
        let town = settings.places[0].clone();
        let old = format!(r#"{{"1": {{"spot": {{"At": "{}"}}}}, "2": {{"spot": {{"At": "1.00_2.00"}}}}}}"#, town.key());
        settings.widgets = serde_json::from_str(&old).unwrap();
        settings.pin_widgets();
        assert_eq!(settings.chosen(1).spot, Spot::City(town));
        assert_eq!(settings.chosen(2).spot, Spot::App, "a city that was removed");
    }

    #[test]
    fn a_widget_names_the_place_that_was_chosen_for_it() {
        let scenes = ["rain", "warning", "loading"];
        for (design, scene) in DESIGNS.iter().flat_map(|design| scenes.map(|scene| (design, scene))) {
            for (kind, size) in Kind::ALL.into_iter().flat_map(|kind| SIZES.map(|size| (kind, size))) {
                let city = sample("rain", Choice::default()).unwrap().place.unwrap();
                for spot in [Spot::App, Spot::Here, Spot::City(city)] {
                    let (is_chosen, is_here) = (spot != Spot::App, spot == Spot::Here);
                    let mut widget = in_design(design, scene, Choice { spot, ..of(kind) });
                    let place = widget.place.as_mut().unwrap();
                    (place.name, place.here) = ("San Pedro de Atacama".into(), is_here);
                    let runtime = Rc::new(widget).lay_out(size, 1.0, |_| ());
                    let name = runtime.elements().into_iter().find(|e| e.key.as_deref() == Some("place"));
                    assert_eq!(name.is_some(), is_chosen, "{scene} {kind:?} {size:?}");
                    let Some([left, top, wide, tall]) = name.map(|e| e.rect) else { continue };
                    let [right, bottom] = [size[0] as f32 - left - wide, size[1] as f32 - top - tall];
                    let what = format!("{} {scene} {kind:?} {size:?}", design.name);
                    assert!(wide >= 70.0, "{what}: cut to {wide}");
                    // Letters have some space around them.
                    let depth = |x: f32, y: f32| (ROUND - x).max(0.0).hypot((ROUND - y).max(0.0));
                    let is_in = depth(left.min(right), top.min(bottom)) <= ROUND + 3.0;
                    assert!([left, top, right, bottom].into_iter().all(|v| v >= 0.0) && is_in, "{what}: in a corner");
                }
            }
        }
    }

    #[test]
    fn android_lists_every_kind_by_the_same_name() {
        let strings = include_str!("../../android/res/values/strings.xml");
        for kind in Kind::ALL {
            let id = format!("{kind:?}").to_lowercase();
            for (name, words) in [(format!("widget_{id}"), kind.name()), (format!("widget_{id}_about"), kind.about())] {
                assert!(strings.contains(&format!("<string name=\"{name}\">{words}</string>")), "{name}");
            }
        }
        let provider = include_str!("../../android/src/ForecastWidget.kt");
        let places = Kind::ALL.map(|kind| provider.find(&format!("{kind:?}Widget::class.java")).expect("a provider"));
        assert!(places.is_sorted(), "Kotlin sends the place in this order");
    }

    #[test]
    fn choices_are_kept() {
        let mut settings = Settings { widget_level: Some(Level::OnAir), ..Settings::default() };
        let placed = Placed { kind: Kind::Graph, ..Placed::unknown(4) };
        assert_eq!(settings.widget(&placed).level, Some(Level::OnAir), "from before each had its own");
        assert_eq!(settings.widget(&placed).kind(), Kind::Graph, "as in Android's list");
        let spot = Spot::of(&sample("rain", Choice::default()).unwrap().place.unwrap());
        let choice = Choice { kind: Some(Kind::Week), spot, level: None, see_through: true };
        settings.widgets.insert(4, choice.clone());
        let read: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(read.widget(&placed), choice);
    }

    #[test]
    fn the_old_forecast_stays_until_the_new_one_is_there() {
        let widget = sample("rain", Choice::default()).unwrap();
        let (mut settings, now, desk) = (widget.settings, widget.now, widget.desk);
        let (old, mut forecast) = (widget.place.unwrap(), widget.forecast.unwrap());
        (forecast.fetched, forecast.expires) = (now, None);
        let source = forecast.source;
        let new = Place { name: "Elsewhere".into(), lat: old.lat + 1.0, ..old.clone() };
        (settings.places, settings.current) = (vec![new.clone()], 0);
        let before = Some((old.clone(), source));
        let show = |settings: &Settings, before: Option<&(Place, Source)>, saved: &[&Place]| {
            let find = |place: &Place, from| (from == source && saved.contains(&place)).then(|| forecast.clone());
            let (settings, choice) = (settings.clone(), Choice::default());
            let (place, forecast) = pick(&settings, &choice.spot, before, find);
            let widget = Widget { settings, choice, now, place, forecast, desk: desk.clone(), on_light: false };
            (widget.place.as_ref().map(|p| p.name.clone()), widget.forecast.is_some(), widget.due_in())
        };

        let (old_name, new_name) = (Some(old.name.clone()), Some(new.name.clone()));
        assert_eq!(show(&settings, before.as_ref(), &[&old]), (old_name.clone(), true, Some(0)));
        assert_eq!(show(&settings, before.as_ref(), &[&old, &new]), (new_name.clone(), true, Some(STALE)));
        assert_eq!(show(&settings, before.as_ref(), &[]), (new_name.clone(), false, Some(0)));
        assert_eq!(show(&settings, None, &[&old]), (new_name, false, Some(0)));

        settings.places = vec![old.clone()];
        settings.source = Source::ALL.into_iter().find(|&other| other != source).unwrap();
        assert_eq!(show(&settings, before.as_ref(), &[&old]), (old_name, true, Some(0)), "another source");
        settings.onboarded = false;
        assert_eq!(show(&settings, before.as_ref(), &[&old]), (None, false, None));
    }

    #[test]
    fn a_failure_counts_only_for_what_is_wanted_now() {
        let widget = sample("rain", Choice::default()).unwrap();
        let (key, source) = (widget.place.as_ref().unwrap().key(), widget.settings.source);
        let other = Source::ALL.into_iter().find(|&other| other != source).unwrap();
        assert!(widget.is_about(&(key.clone(), source, Error::NotCovered)));
        assert!(!widget.is_about(&(key, other, Error::NotCovered)));
        assert!(!widget.is_about(&("0.00_0.00".into(), source, Error::NotCovered)));
        let failures: Vec<Failure> = vec![("1.00_2.00".into(), source, Error::Offline("no route".into()))];
        let read: Vec<Failure> = serde_json::from_str(&serde_json::to_string(&failures).unwrap()).unwrap();
        assert_eq!(read, failures, "lost in the file");
    }

    #[test]
    fn barry_only_writes_again_when_there_is_news() {
        let mut widget = sample("rain", Choice::default()).unwrap();
        assert!(!widget.brief(), "nothing has changed");
        widget.now += 6 * crate::weather::HOUR;
        assert!(widget.brief());
        assert!(!widget.brief());
        let desk: Desk = serde_json::from_str(&serde_json::to_string(&widget.desk).unwrap()).unwrap();
        assert_eq!((desk.briefing, desk.script), (widget.desk.briefing, widget.desk.script), "lost in the file");
    }
}
