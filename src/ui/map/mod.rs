mod board;
mod breeze;
mod camera;
mod downloads;
mod foot;
mod gestures;
mod grid;
mod ground;
mod key;
mod lens;
mod marks;
mod motion;
mod names;
mod night;
mod page;
mod painter;
pub mod small;
mod storms;
mod tape;
pub mod theme;
mod tracks;

pub use page::view;

use super::app::{Page, State};
use crate::map::world::{Point, View, world};
use crate::map::{Element, Kind, Layer, Layers, Lines, Style, Times, Topic};
use crate::net::Error;
use crate::place::Zone;
use crate::units::UnixSeconds;
use breeze::{Breeze, Winds};
use camera::Camera;
use downloads::Stock;
use gestures::Fingers;
use grid::Grid;
use lens::Eyepiece;
use motion::Stopwatch;
use names::NameGroup;
use night::Night;
use painter::{Print, Shown};
use rune::{Live, RetainedRegion, Tx};
use std::cell::Cell;
use std::sync::Arc;
use tape::Tape;

const DEGREES_ON_SCREEN_WITH_ROOM_FOR_CITY_TEMPS: f64 = 20.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Panel {
    Sheet,
    Key,
    AllStorms,
    StormsUnderAFinger(Vec<Arc<str>>),
    Storm { id: Arc<str>, is_card_on_top: bool },
}

#[derive(Clone, Copy)]
struct Choice {
    now: UnixSeconds,
    style: Style,
    layers: Layers,
}

pub struct Map {
    camera: Camera,
    kind: Kind,
    pub open: Option<Panel>,
    time_unless_latest: Option<UnixSeconds>,
    tape: Tape,
    picture: Print,
    atlas: Print,
    names: [NameGroup; names::GROUPS],
    page_laid_out_for: Cell<Option<View>>,
    opacity_of_what_is_laid_out_for_a_view: Live<f32>,
    stock: Stock,
    failed: Option<Error>,
    fingers: Fingers,
    region: RetainedRegion,
    breeze: Breeze,
    breeze_stopwatch: Stopwatch,
    stopwatch_of_new_squares: Stopwatch,
    night: Night,
    grid: Grid,
    eyepiece: Eyepiece,
    has_reduced_motion: Cell<bool>,
}

fn day_in_short(zone: &Zone, time: UnixSeconds) -> &'static str {
    &zone.weekday(time)[..3]
}

impl Map {
    pub fn new() -> Map {
        let greenwich = world(0.0, 30.0);
        Map {
            camera: Camera::new(greenwich, Style::Night.deepest_zoom()),
            kind: Kind::default(),
            open: None,
            time_unless_latest: None,
            tape: Tape::default(),
            picture: Print::default(),
            atlas: Print::default(),
            names: Default::default(),
            page_laid_out_for: Cell::new(None),
            opacity_of_what_is_laid_out_for_a_view: Live::new(1.0),
            stock: Stock::default(),
            failed: None,
            fingers: Fingers::default(),
            region: RetainedRegion::new(),
            breeze: Breeze::default(),
            breeze_stopwatch: Stopwatch::default(),
            stopwatch_of_new_squares: Stopwatch::default(),
            night: Night::default(),
            grid: Grid::default(),
            eyepiece: Eyepiece::default(),
            has_reduced_motion: Cell::new(false),
        }
    }

    pub fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    fn times(&self) -> Times<'_> {
        self.stock.index.times(self.kind.timed_by())
    }

    fn has_room_for_city_temps(&self) -> bool {
        let degrees_on_screen = f64::from(self.camera.size[0]) / self.camera.view.zoom * 360.0;
        degrees_on_screen < DEGREES_ON_SCREEN_WITH_ROOM_FOR_CITY_TEMPS
    }

    fn extras(&self, layers: Layers, time: UnixSeconds) -> Vec<(Element, UnixSeconds)> {
        let topic = self.kind.topic();
        let has_own_temps = self.kind.is_degrees();
        let wanted = [
            (Element::Clouds, layers.has(Layer::Clouds, topic)),
            (Element::Wind, layers.has(Layer::Wind, topic) && self.kind != Kind::Wind),
            (Element::Temperature, layers.temps && self.has_room_for_city_temps() && !has_own_temps),
        ];
        let time_of = |element: Element| {
            let would_show_twice_between_frames = element == Element::Clouds && !self.tape.is_playing();
            if would_show_twice_between_frames { self.stock.index.times(element).stop_near(time) } else { time }
        };
        wanted
            .into_iter()
            .filter(|&(element, is_wanted)| is_wanted && !self.stock.index.times(element).is_empty())
            .map(|(element, _)| (element, time_of(element)))
            .collect()
    }

    fn reveal_what_fits_the_view(&self) {
        let is_laid_out = self.page_laid_out_for.get() == Some(self.camera.view);
        self.opacity_of_what_is_laid_out_for_a_view.snap(if is_laid_out { 1.0 } else { 0.0 });
        self.grid.follow(&self.camera);
        names::fade(&self.names, self.camera.scale.get());
        self.eyepiece.follow(&self.camera, self.picture.shown.as_ref().map(|shown| &shown.scene.canvas));
    }

    fn has_new_squares(&self) -> bool {
        self.picture.board.is_appearing() || self.atlas.board.is_appearing()
    }

    fn let_new_squares_appear(&mut self, clock: f64) {
        const LONGEST_STEP: f64 = 0.05;
        let passed = self.stopwatch_of_new_squares.lap(clock, LONGEST_STEP) as f32;
        self.picture.board.appear(passed);
        self.atlas.board.appear(passed);
    }

    fn blow(&mut self, choice: Choice, clock: f64) {
        const LONGEST_STEP: f64 = 0.05;
        let passed = self.breeze_stopwatch.lap(clock, LONGEST_STEP) as f32;
        let ink = choice.style.wind_streaks();
        let has_lines = choice.layers.has(Layer::Wind, self.kind.topic());
        let shown = self.picture.shown.as_ref().filter(|_| has_lines);
        let around_the_screen = shown.and_then(Shown::flow);
        let winds = Winds { around_the_screen, of_the_world: self.atlas.shown.as_ref().and_then(Shown::flow) };
        match shown.filter(|_| !winds.are_unknown()) {
            None => self.breeze.clear(),
            Some(_) if !self.is_wind_standing(choice.layers) => {
                self.breeze.advance(passed, &self.camera, &winds, ink);
            }
            Some(shown) if self.breeze.is_empty() => {
                self.breeze.stand(&self.camera, shown.scene.canvas.size, &winds, ink);
            }
            Some(_) => {}
        }
    }

    fn is_wind_standing(&self, layers: Layers) -> bool {
        self.has_reduced_motion.get() || layers.over(self.kind.topic()).lines == Lines::Still
    }
}

impl State {
    fn map_choice(&self) -> Choice {
        Choice { now: self.now, style: self.map_style(), layers: self.settings.map_layers }
    }

    pub fn open_map(&mut self) {
        self.open(Page::Map);
        self.map.close();
        self.map.failed = None;
        self.map.time_unless_latest = None;
        self.map.tape.stop();
        self.map.fingers = Fingers::default();
        self.center_map();
        self.tend_map();
    }

    fn city_on_map(&self) -> Option<Point> {
        self.place().map(|place| world(place.lon, place.lat))
    }

    pub fn center_map(&mut self) {
        if let Some(center) = self.city_on_map() {
            self.map.camera.jump(View { center, zoom: Camera::HOME_ZOOM });
        }
    }

    pub fn look_at_the_map_from(&mut self, zoom: f64) {
        self.map.camera.jump(View { zoom, ..self.map.camera.view });
        self.tend_map();
    }

    pub fn tend_map(&mut self) -> bool {
        if !self.pages.contains(&Page::Map) {
            return false;
        }
        let choice = self.map_choice();
        self.map.camera.set_deepest_zoom(choice.style.deepest_zoom());
        let map = &self.map;
        let can_ask = map.camera.size[0] > 1.0 && map.failed.is_none();
        if can_ask {
            self.ask_for_tiles(choice.style);
            self.ask_for_list();
            self.ask_for_pieces(choice);
        }
        let is_page_new = self.paint_map(choice);
        let map = &mut self.map;
        map.reveal_what_fits_the_view();
        if choice.layers.night {
            map.night.draw(map.head(choice.now), &map.camera, choice.style);
        } else {
            map.night.clear();
        }
        is_page_new
    }

    pub fn is_map_incomplete(&self) -> bool {
        let map = &self.map;
        let is_shown = self.pages.last() == Some(&Page::Map);
        let awaits_the_network = map.failed.is_none() && (map.atlas.is_awaited() || map.stock.awaits_a_download());
        is_shown && (map.picture.is_awaited() || map.has_new_squares() || awaits_the_network)
    }

    pub fn show_map(&mut self, kind: Kind) {
        self.map.kind = kind;
        self.map.stock = Stock::sample(self.now);
        self.open_map();
    }

    pub fn show_the_map_of_a_small_picture(&mut self) {
        self.map.kind = Kind::Rain;
        self.map.stock = Stock::sample_without_any_weather(self.now);
        self.open_map();
        self.map.camera.jump(small::canvas().view);
        self.tend_map();
    }

    pub fn retry_map(&mut self) {
        self.map.failed = None;
        self.tend_map();
    }

    fn pick_topic(&mut self, topic: Topic, tx: &mut Tx) {
        self.pick_kind(self.settings.map_layers.last_type_of(topic), tx);
    }

    fn pick_kind(&mut self, kind: Kind, tx: &mut Tx) {
        if self.map.kind != kind {
            self.map.kind = kind;
            self.map.breeze.clear();
            self.settle_the_tape(tx);
            self.change_layers(|layers| layers.keep_type(kind));
        }
    }

    fn switch_layer(&mut self, layer: Layer) {
        if layer == Layer::Wind {
            self.map.breeze.clear();
        }
        let topic = self.map.kind.topic();
        self.change_layers(|layers| layers.switch(layer, topic));
    }

    fn change_layers(&mut self, change: impl FnOnce(&mut Layers)) {
        change(&mut self.settings.map_layers);
        self.settings.save();
        self.retry_map();
    }

    fn toggle_panel(&mut self, panel: Panel) {
        let was_open = self.map.open.take();
        self.map.open = Some(panel).filter(|panel| was_open.as_ref() != Some(panel));
    }

    pub fn move_map(&mut self, clock: f64, tx: &mut Tx) -> bool {
        if self.pages.last() != Some(&Page::Map) {
            return false;
        }
        let choice = self.map_choice();
        let map = &mut self.map;
        let was_panning = map.camera.is_moving();
        let is_moving = was_panning || map.tape.is_moving_by_itself();
        map.camera.advance(clock);
        map.blow(choice, clock);
        map.let_new_squares_appear(clock);
        let is_blowing = !map.is_wind_standing(choice.layers) && !map.breeze.is_empty();
        if is_blowing || is_moving || map.has_new_squares() {
            tx.wake_at(clock);
        }
        if !is_moving {
            return false;
        }
        let was = map.time_shown(self.now);
        map.run_tape(choice, clock);
        let map = &self.map;
        let has_arrived = was_panning && !map.camera.is_moving();
        let pictures_build_the_page = map.tape.is_playing();
        let has_new_time = !pictures_build_the_page && map.time_shown(self.now) != was;
        if !pictures_build_the_page {
            self.tick_as_hours_pass(was, tx);
        }
        self.tend_map() | has_new_time | has_arrived
    }
}

#[cfg(test)]
mod tests;
