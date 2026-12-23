//! The weather map: what it shows, what it downloads and paints for that, and how fingers move it.
//! `map_page` lays it out.

use super::app::{Page, State};
use super::breeze::{Breeze, Flow};
use super::camera::Camera;
use super::night::Night;
use super::tape::Tape;
use crate::map::paint::{self, Canvas, Ground, View, world};
use crate::map::storms::Fix;
use crate::map::sun;
use crate::map::{
    Fields, Index, Kind, Layer, Layers, Lines, Moment, Part, PieceId, Pieces, Storm, Style, Tile, TileId, Tiles, Town,
    fetch_pieces,
};
use crate::net::Error;
use crate::weather::HOUR;
use rune::{AppHandle, Drag, GesturePhase, Haptic, Live, MagnifyEvent, Phase, Pixels, RetainedRegion, Tx, WheelEvent};
use std::cell::Cell;
use std::collections::HashSet;
use std::sync::Arc;

/// How much larger than the screen the picture is, so there is something to move into view.
const ROOM: [f32; 2] = [1.5, 1.3];
/// Pixels to a point. The sharpest phones have three, but nothing on the map is that fine.
const SCALE: f32 = 2.0;
/// How long the list of times is good for. A new one comes about three times an hour.
const STALE: i64 = 10 * 60;
/// Degrees of longitude on screen from which there is room for a temperature at every town.
const CLOSE: f64 = 20.0;
/// How far from a storm a finger may land, in points.
const REACH: f32 = 26.0;
/// How far a finger may move and still tap, in points.
const TAP: f32 = 8.0;
/// How much closer a double tap goes.
const CLOSER: f32 = 3.0;
/// How far a finger that stays down after a double tap moves to double the zoom, in points.
const DOUBLE: f32 = 90.0;

/// A kind of weather at a time.
type Key = (Kind, i64);

/// What goes into a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Hand {
    key: Key,
    /// What the layers need besides, as far as it is here.
    extras: Vec<Key>,
    /// How many pieces there are of all that.
    pieces: usize,
}

/// What is open over the map, one at a time.
#[derive(Clone, Debug, PartialEq)]
pub enum Panel {
    /// The maps with their types and layers, and the ground.
    Sheet,
    /// What the marks mean, and all sources.
    Key,
    /// The tropical storms, or only those under a finger.
    Storms(Option<Vec<Arc<str>>>),
    /// One of them, by its id. Its card goes to the top if it would cover the storm.
    Storm { id: Arc<str>, on_top: bool },
}

/// The map while it plays.
pub struct Playing {
    /// Where it starts over.
    from: i64,
    /// When it last moved.
    clock: f64,
    /// How long it has been at the end.
    rested: f64,
}

pub struct Painted {
    pub ground: Arc<Ground>,
    hand: Option<Hand>,
    moments: Vec<(Kind, Moment)>,
    /// As soon as the wind is here, whether it is drawn or not.
    pub flow: Option<Flow>,
}

impl Painted {
    /// The map that is on it.
    pub fn kind(&self) -> Option<Kind> {
        self.hand.as_ref().map(|hand| hand.key.0)
    }

    pub fn moment(&self, kind: Kind) -> Option<&Moment> {
        self.moments.iter().find(|(known, _)| *known == kind).map(|(_, moment)| moment)
    }

    /// The number of a kind of weather at a place, if all that it takes is here.
    pub fn number(&self, kind: Kind, at: [f64; 2]) -> Option<f32> {
        let parts: Option<Vec<_>> = kind.made_of().iter().map(|&part| self.moment(part)).collect();
        paint::number(kind, &parts?, at)
    }
}

/// The whole world, painted coarsely. It lies under the picture, which covers little of the screen
/// when someone zooms out fast.
pub struct Atlas {
    pub picture: Pixels,
    /// Its style, how many tiles it has, and the weather on it.
    pub painted: Option<(Style, usize, Option<Hand>)>,
    painting: bool,
    /// It only shows where the picture ends.
    pub opacity: Live<f32>,
}

impl Atlas {
    /// In points. The middle of the world is in the middle.
    const SIDE: f32 = 640.0;
    const CANVAS: Canvas =
        Canvas { view: View { center: [0.5; 2], zoom: Atlas::SIDE as f64 }, size: [Atlas::SIDE; 2], scale: 1.5 };
}

/// The names on the picture come in three groups. When the map is zoomed out, all but the first
/// have to go before they run into each other: this is how small the picture can get until then.
const NAMES: [f32; 3] = [0.25, 0.5, 0.85];

/// What is on its way.
#[derive(Default)]
struct Asked {
    index: bool,
    pieces: Vec<Vec<PieceId>>,
    tiles: HashSet<TileId>,
}

pub struct Map {
    pub camera: Camera,
    pub kind: Kind,
    pub layers: Layers,
    pub open: Option<Panel>,
    /// The time under the head of the tape. None for the latest, which goes on as time passes.
    pub time: Option<i64>,
    pub tape: Tape,
    pub playing: Option<Playing>,
    pub style: Style,
    /// The weather over the land, and what is on it.
    pub picture: Pixels,
    pub painted: Option<Painted>,
    painting: bool,
    pub atlas: Atlas,
    /// The towns with a name on the picture, in the groups of `NAMES`.
    pub towns: [Vec<Town>; 3],
    pub names: [Live<f32>; 3],
    /// What is laid out for the screen and not for the ground, and the view that was for.
    pub fixed: Live<f32>,
    pub laid_out: Cell<Option<View>>,
    pub index: Index,
    /// When that came.
    listed: i64,
    pieces: Pieces,
    fields: Fields,
    tiles: Tiles,
    asked: Asked,
    /// Why the last download did not come. Nothing is asked for again before someone says so.
    pub failed: Option<Error>,
    /// Fingers are changing the zoom.
    zooming: bool,
    /// The zoom that the last double tap left, for the next one to go back to.
    left: Option<f64>,
    /// How far the finger on the map has come so far.
    travel: [f32; 2],
    /// The page, which can be built again without the forecast under it.
    pub region: RetainedRegion,
    pub breeze: Breeze,
    pub night: Night,
    /// When the wind last moved.
    blown: f64,
    /// Someone asked their phone for less motion.
    pub is_still: Cell<bool>,
}

impl Map {
    pub fn new(style: Style, layers: Layers) -> Map {
        Map {
            camera: Camera::new(world(0.0, 30.0), style.deepest()),
            kind: Kind::default(),
            layers,
            open: None,
            time: None,
            tape: Tape::default(),
            playing: None,
            style,
            picture: Pixels::new(),
            painted: None,
            painting: false,
            atlas: Atlas { picture: Pixels::new(), painted: None, painting: false, opacity: Live::new(0.0) },
            towns: Default::default(),
            names: std::array::from_fn(|_| Live::new(1.0)),
            fixed: Live::new(1.0),
            laid_out: Cell::new(None),
            index: Index::default(),
            listed: 0,
            pieces: Pieces::default(),
            fields: Fields::default(),
            tiles: Tiles::default(),
            asked: Asked::default(),
            failed: None,
            zooming: false,
            left: None,
            travel: [0.0; 2],
            region: RetainedRegion::new(),
            breeze: Breeze::default(),
            night: Night::default(),
            blown: 0.0,
            is_still: Cell::new(false),
        }
    }

    /// What should be on screen. The tape can lie between two stops, but only while the map plays
    /// is there a picture for that.
    pub fn key(&self, now: i64) -> Key {
        let head = self.head(now);
        let is_between = self.playing.is_some() || self.time.is_none();
        (self.kind, if is_between { head } else { self.index.stop(self.kind, head) })
    }

    /// Whether towns have room for a temperature.
    pub fn is_close(&self) -> bool {
        f64::from(self.camera.size[0]) / self.camera.view.zoom * 360.0 < CLOSE
    }

    /// Whether words at a place have to be light, as the ground is dark or it lies in the night.
    pub fn is_dark(&self, now: i64, at: [f64; 2]) -> bool {
        !self.style.is_light() || self.layers.night && sun::is_night(self.head(now), at)
    }

    /// What the layers need to go with a map, as far as the server has it.
    pub fn extras(&self, (kind, time): Key) -> Vec<Key> {
        let layers = self.layers;
        let wanted = [
            (Kind::Clouds, layers.has(Layer::Clouds, kind)),
            (Kind::Wind, layers.has(Layer::Wind, kind)),
            // A map in degrees has its own.
            (Kind::Temperature, layers.temps && self.is_close() && !kind.is_degrees()),
        ];
        let wanted = wanted.into_iter().filter(|&(extra, is_on)| is_on && extra != kind).map(|(extra, _)| extra);
        // Two pictures of the clouds at once would show them twice.
        let time_of = |extra: Kind| {
            if extra == Kind::Clouds && self.playing.is_none() { self.index.stop(extra, time) } else { time }
        };
        let keys = wanted.map(|extra| (extra, time_of(extra)));
        keys.filter(|key| !self.index.around(key.0, key.1).is_empty()).collect()
    }

    /// The storms there are at the time on the tape, with where they are.
    pub fn storms(&self, now: i64) -> Vec<(&Storm, Fix)> {
        let time = self.key(now).1;
        self.index.storms.iter().filter_map(|storm| Some((storm, storm.at(time)?))).collect()
    }

    pub fn storm(&self, id: &str) -> Option<&Storm> {
        self.index.storms.iter().find(|storm| &*storm.id == id)
    }

    /// The storm whose card is open.
    pub fn picked(&self) -> Option<&Storm> {
        match &self.open {
            Some(Panel::Storm { id, .. }) => self.storm(id),
            _ => None,
        }
    }

    /// Closes what is open over the map. False if nothing is.
    pub fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    /// Whether the picture on screen is of what it should be.
    pub fn is_current(&self, now: i64) -> bool {
        let key = self.key(now);
        let hand = self.painted.as_ref().and_then(|painted| painted.hand.as_ref());
        hand.is_some_and(|hand| hand.key == key && hand.extras == self.extras(key))
    }

    /// The canvas for what is looked at right now.
    fn canvas(&self) -> Canvas {
        let size = std::array::from_fn(|i| (self.camera.size[i] * ROOM[i] / 2.0).round() * 2.0);
        Canvas { view: self.camera.view, size, scale: SCALE }
    }

    /// The tiles under what is looked at, and then those under the whole world.
    fn wanted_tiles(&self) -> Vec<TileId> {
        let mut wanted = TileId::covering(self.style, &self.canvas());
        wanted.extend(TileId::covering(self.style, &Atlas::CANVAS));
        wanted
    }

    /// The weather that can be painted: what should be there, or another time of the same map until
    /// that is here. The same goes for what the layers need.
    fn at_hand(&self, canvas: &Canvas, now: i64) -> Option<Hand> {
        let key = self.key(now);
        let last = self.painted.as_ref().and_then(|painted| painted.hand.as_ref());
        let mut pieces = 0;
        let mut find = |key: Key, last: Option<Key>| {
            let last = last.filter(|last| last.0 == key.0);
            [Some(key), last].into_iter().flatten().find(|key| {
                let count = self.pieces.count(&self.index.sources(key.0, key.1), canvas);
                pieces += count.unwrap_or(0);
                count.is_some()
            })
        };
        let found = find(key, last.map(|last| last.key))?;
        let before = |kind: Kind| last?.extras.iter().find(|extra| extra.0 == kind).copied();
        let extras = self.extras(key).into_iter().filter_map(|extra| find(extra, before(extra.0))).collect();
        Some(Hand { key: found, extras, pieces })
    }

    /// The canvas to paint next, if the picture on screen will not do any longer.
    fn next_canvas(&self, now: i64) -> Option<Canvas> {
        let camera = &self.camera;
        if self.painting || camera.size[0] < 1.0 {
            return None;
        }
        let wanted = self.canvas();
        let Some(painted) = &self.painted else { return Some(wanted) };
        let canvas = painted.ground.canvas;
        let ratio = camera.view.zoom / canvas.view.zoom;
        let is_sharp =
            if self.zooming || camera.is_moving() { (0.75..1.4).contains(&ratio) } else { (ratio - 1.0).abs() < 0.001 };
        let is_near = (0..2).all(|i| {
            let moved = (camera.view.center[i] - canvas.view.center[i]).abs() * camera.view.zoom;
            moved < f64::from((wanted.size[i] - camera.size[i]) / 2.0) * 0.5
        });
        if canvas.size != wanted.size || !is_sharp || !is_near || painted.ground.style != self.style {
            return Some(wanted);
        }
        // The same view with more or other weather, or more under it.
        let tiles = self.tiles.best(&TileId::covering(self.style, &canvas)).len();
        (painted.hand != self.at_hand(&canvas, now) || painted.ground.tiles != tiles).then_some(canvas)
    }

    /// Paints in the background, or right here without a handle. True if that changed the page.
    fn paint(&mut self, now: i64, handle: Option<&AppHandle<State>>) -> bool {
        let Some(canvas) = self.next_canvas(now) else { return false };
        let (style, tiles) = (self.style, self.tiles.best(&TileId::covering(self.style, &canvas)));
        let is_same =
            |ground: &Arc<Ground>| ground.canvas == canvas && ground.style == style && ground.tiles == tiles.len();
        let ground = self.painted.as_ref().map(|painted| painted.ground.clone()).filter(is_same);
        let hand = self.at_hand(&canvas, now);
        let parts = self.parts(hand.as_ref(), &canvas);
        let fields = self.fields.clone();
        let work = move || {
            let ground = ground.unwrap_or_else(|| Arc::new(Ground::new(canvas, style, &tiles)));
            let (mut moments, mut failed) = (Vec::new(), None);
            for (kind, parts) in parts {
                match fields.unpack(&parts) {
                    Ok(moment) => moments.push((kind, moment)),
                    Err(error) => failed = Some(error),
                }
            }
            let mut painted = Painted { ground, hand, moments, flow: None };
            painted.flow = painted.moment(Kind::Wind).map(|wind| Flow::new(&canvas, wind));
            let picture = compose(&painted.ground, painted.hand.as_ref(), |kind| painted.moment(kind));
            (painted, picture, failed)
        };
        self.painting = true;
        if let Some(handle) = handle.cloned() {
            let _ = rune::task::spawn("map", move || {
                let (painted, picture, failed) = work();
                handle.update(move |s: &mut State, tx| {
                    s.map.hang(painted, picture);
                    s.map.failed = failed.or(s.map.failed.take());
                    s.tend_map();
                    tx.instant();
                    tx.retained_only(s.map.region.token());
                });
            });
        } else {
            let (painted, picture, failed) = work();
            self.hang(painted, picture);
            self.failed = failed;
            return true;
        }
        false
    }

    /// The pieces of all that goes into a picture.
    fn parts(&self, hand: Option<&Hand>, canvas: &Canvas) -> Vec<(Kind, Parts)> {
        let keys = hand.into_iter().flat_map(|hand| [&hand.key].into_iter().chain(&hand.extras));
        let mut wanted: Vec<Key> = Vec::new();
        for (part, time) in keys.flat_map(|&(kind, time)| kind.made_of().iter().map(move |&part| (part, time))) {
            // The map and its layers can take the same.
            if wanted.iter().all(|known| known.0 != part) {
                wanted.push((part, time));
            }
        }
        let gather = |key: &Key| Some((key.0, self.pieces.gather(&self.index.around(key.0, key.1), canvas)?));
        wanted.iter().filter_map(gather).collect()
    }

    /// Paints the whole world to go under the picture, once there is nothing better to do.
    fn paint_atlas(&mut self, now: i64, handle: Option<&AppHandle<State>>) {
        let is_busy = self.painting || self.atlas.painting || self.playing.is_some() || self.tape.is_moving();
        if is_busy || self.zooming || self.camera.is_moving() || !self.is_current(now) {
            return;
        }
        let canvas = Atlas::CANVAS;
        let (style, tiles) = (self.style, self.tiles.best(&TileId::covering(self.style, &canvas)));
        let mut hand = self.at_hand(&canvas, now);
        // Only what shows from that far.
        hand.iter_mut().for_each(|hand| hand.extras.retain(|extra| extra.0 == Kind::Clouds));
        let parts = self.parts(hand.as_ref(), &canvas);
        let painted = Some((style, tiles.len(), hand.clone()));
        if self.atlas.painted == painted {
            return;
        }
        let fields = self.fields.clone();
        let work = move || {
            let moments: Vec<_> =
                parts.into_iter().filter_map(|(kind, parts)| Some((kind, fields.unpack(&parts).ok()?))).collect();
            let find = |kind: Kind| moments.iter().find(|(known, _)| *known == kind).map(|(_, moment)| moment);
            compose(&Ground::new(canvas, style, &tiles).without_lines(), hand.as_ref(), find)
        };
        let [width, height] = canvas.pixels();
        self.atlas.painted = painted;
        if let Some(handle) = handle.cloned() {
            self.atlas.painting = true;
            let _ = rune::task::spawn("map atlas", move || {
                let picture = work();
                handle.update(move |s: &mut State, tx| {
                    s.map.atlas.painting = false;
                    s.map.atlas.picture.set(width, height, picture);
                    s.tend_map();
                    tx.instant();
                    tx.retained_only(s.map.region.token());
                });
            });
        } else {
            self.atlas.picture.set(width, height, work());
        }
    }

    /// Shows the world under the picture, and fewer names, when the picture gets small.
    fn reveal(&self) {
        let Some(painted) = &self.painted else { return };
        let (scale, offset) = (self.camera.scale.get(), self.camera.offset.get());
        let is_covered = (0..2).all(|i| {
            let (screen, size) = (self.camera.size[i], painted.ground.canvas.size[i]);
            let start = (screen - size) / 2.0 * scale + offset[i];
            start <= 0.0 && start + size * scale >= screen
        });
        self.atlas.opacity.snap(if is_covered { 0.0 } else { 1.0 });
        self.fixed.snap(if self.laid_out.get() == Some(self.camera.view) { 1.0 } else { 0.0 });
        for (names, least) in self.names.iter().zip(NAMES) {
            names.snap(((scale - least) / (0.15 * least) + 1.0).clamp(0.0, 1.0));
        }
    }

    /// Puts a finished picture on screen.
    fn hang(&mut self, painted: Painted, picture: Vec<u8>) {
        self.painting = false;
        let canvas = painted.ground.canvas;
        let [width, height] = canvas.pixels();
        self.picture.set(width, height, picture);
        // While only the weather changes, the names stay as they are.
        let is_moved = self.painted.as_ref().is_none_or(|last| !Arc::ptr_eq(&last.ground, &painted.ground));
        let was = self.camera.base;
        self.camera.rebase(canvas.view);
        self.breeze.follow(was, self.camera.base, self.camera.size);
        if self.is_standing() {
            self.breeze.clear();
        }
        if is_moved {
            self.towns = named(&self.camera, &painted.ground);
        }
        self.painted = Some(painted);
    }

    /// The pieces of weather to ask for next: for what should be on screen, and then for the times
    /// that follow. All of one frame go together.
    fn missing(&self, now: i64) -> Option<Vec<PieceId>> {
        let is_playing = self.playing.is_some();
        let (kind, time) = self.key(now);
        // Not for what a flick only passes by.
        let time = self.tape.goal().unwrap_or(time);
        let next = self.index.after(kind, time).take(if is_playing { 5 } else { 2 }).map(|frame| frame.time);
        // It goes round.
        let first = self.playing.as_ref().map(|playing| playing.from);
        let canvas = self.canvas();
        if self.asked.pieces.len() >= if is_playing { 6 } else { 4 } {
            return None;
        }
        [time].into_iter().chain(next).chain(first).find_map(|t| {
            let keys = [(kind, t)].into_iter().chain(self.extras((kind, t)));
            keys.flat_map(|(kind, t)| self.index.sources(kind, t)).find_map(|(frame, _)| {
                let mut missing = self.pieces.missing(frame, &canvas, t == time && !is_playing);
                missing.retain(|id| !self.asked.pieces.iter().flatten().any(|asked| asked == id));
                (!missing.is_empty()).then_some(missing)
            })
        })
    }

    /// Goes closer to a place on the screen, or back out after having done so. Fingers that zoom
    /// themselves in between make it start over.
    fn step_zoom(&mut self, at: [f32; 2], clock: f64) {
        let zoom = self.camera.view.zoom;
        let factor = match self.left.take().filter(|left| *left < zoom) {
            Some(left) => (left / zoom) as f32,
            // There is no closer.
            None if zoom > self.camera.deepest * 0.95 => 1.0 / CLOSER,
            None => {
                self.left = Some(zoom);
                CLOSER
            }
        };
        self.camera.approach(self.camera.zoomed(factor, at), clock);
    }

    /// Has the night lie where it is at the time under the head.
    fn darken(&mut self, now: i64) {
        if self.layers.night {
            self.night.draw(self.head(now), &self.camera, self.style);
        } else {
            self.night.clear();
        }
    }

    /// Moves time on while the map plays. It waits where the weather is not here yet.
    fn play(&mut self, now: i64, clock: f64) {
        let mut head = self.head(now);
        let Some(playing) = &mut self.playing else { return };
        let mut left = (clock - playing.clock).clamp(0.0, 0.1);
        playing.clock = clock;
        if self.index.after(self.kind, head).next().is_none() {
            // The end stays for a moment.
            playing.rested += left;
            if playing.rested > 1.0 {
                (playing.rested, self.time) = (0.0, Some(playing.from));
            }
            return;
        }
        let canvas = self.canvas();
        let is_here = |key: Key| self.pieces.count(&self.index.sources(key.0, key.1), &canvas).is_some();
        // What is left of a frame goes on after the next picture, or time would hold there for a bit.
        while let Some(next) = self.index.after(self.kind, head).next().map(|frame| frame.time) {
            if ![(self.kind, next)].into_iter().chain(self.extras((self.kind, next))).all(is_here) {
                break;
            }
            // Seconds a second. Pictures that lie close together pass slower.
            let before = self.index.around(self.kind, head).first().map_or(head, |(frame, _)| frame.time);
            let hours = match next - before {
                ..=900 => 1.5,
                901..=HOUR => 5.0,
                _ => 7.0,
            };
            let speed = hours * HOUR as f64;
            let needed = (next - head) as f64 / speed;
            if needed > left {
                head += (left * speed) as i64;
                break;
            }
            (head, left) = (next, left - needed);
        }
        self.time = Some(head);
    }

    #[cfg(test)]
    pub fn drops(&self) -> Vec<[f32; 2]> {
        self.breeze.places()
    }

    /// Moves the drops in the wind on, if the map shows any. True if they go on moving.
    fn blow(&mut self, clock: f64) -> bool {
        let passed = (clock - self.blown).clamp(0.0, 0.05) as f32;
        self.blown = clock;
        let flow = self.painted.as_ref().and_then(|painted| painted.flow.as_ref());
        let ink = paint::streak(self.style);
        match flow.filter(|_| self.layers.has(Layer::Wind, self.kind)) {
            Some(flow) if !self.is_standing() => self.breeze.advance(passed, &self.camera, flow, ink),
            Some(flow) if self.breeze.is_empty() => self.breeze.stand(&self.camera, flow, ink),
            Some(_) => {}
            None => self.breeze.clear(),
        }
        !self.is_standing() && !self.breeze.is_empty()
    }

    /// Whether the wind is drawn without moving.
    fn is_standing(&self) -> bool {
        self.is_still.get() || self.layers.over(self.kind).lines == Lines::Still
    }
}

/// All pieces of a kind of weather at a time, with how much each frame counts.
type Parts = Vec<(Part, f32)>;

/// Paints what is at hand over the ground.
fn compose<'a>(ground: &Ground, hand: Option<&Hand>, find: impl Fn(Kind) -> Option<&'a Moment>) -> Vec<u8> {
    let Some(Hand { key: (kind, _), extras, .. }) = hand else { return ground.paint(None, None) };
    let has_clouds = extras.iter().any(|extra| extra.0 == Kind::Clouds);
    let parts: Option<Vec<_>> = kind.made_of().iter().map(|&part| find(part)).collect();
    ground.paint(parts.as_deref().map(|parts| (*kind, parts)), find(Kind::Clouds).filter(|_| has_clouds))
}

/// The towns that get a name: the largest first, and none where there is one already. They come in
/// the groups of `NAMES`, by how small the picture can get before they run into a larger one.
fn named(camera: &Camera, ground: &Ground) -> [Vec<Town>; 3] {
    let canvas = ground.canvas;
    let mut taken: Vec<[f32; 2]> = Vec::new();
    let mut groups: [Vec<Town>; 3] = Default::default();
    let edge = std::array::from_fn::<f32, 2, _>(|i| (canvas.size[i] - camera.size[i]) / 2.0);
    // Street tiles hold only the towns that belong on them.
    let most = ground.towns.as_ref().map_or((canvas.view.zoom / 256.0).log2() as u8 + 2, |_| u8::MAX);
    let towns = ground.towns.as_deref().unwrap_or(crate::map::towns());
    for town in towns.iter().filter(|town| town.rank <= most) {
        let at = camera.place(town.at);
        if (0..2).any(|i| !(-edge[i]..camera.size[i] + edge[i]).contains(&at[i])) {
            continue;
        }
        let least = |other: &[f32; 2]| (96.0 / (at[0] - other[0]).abs()).min(44.0 / (at[1] - other[1]).abs());
        let least = taken.iter().map(least).fold(0.0, f32::max);
        if least < 1.0 {
            taken.push(at);
            groups[NAMES.iter().position(|&group| least <= group).unwrap_or(2)].push(town.clone());
        }
    }
    groups
}

impl State {
    pub fn open_map(&mut self) {
        self.open(Page::Map);
        (self.map.failed, self.map.time, self.map.playing) = (None, None, None);
        self.map.close();
        self.map.tape.stop();
        self.center_map();
        self.tend_map();
    }

    /// Where the current city is in the world.
    pub fn city(&self) -> Option<[f64; 2]> {
        self.place().map(|place| world(place.lon, place.lat))
    }

    /// Shows the current city at once.
    pub fn center_map(&mut self) {
        if let Some(center) = self.city() {
            let zoom = Camera::new(center, f64::MAX).view.zoom;
            self.map.camera.jump(View { center, zoom });
        }
    }

    /// Starts whatever the map needs: downloads, another picture, or both. Call it after any
    /// change to the map. True if the page has changed already.
    pub fn tend_map(&mut self) -> bool {
        if !self.pages.contains(&Page::Map) {
            return false;
        }
        let handle = self.handle();
        // Not for every view on the way to one.
        let is_settled = !self.map.zooming && !self.map.camera.is_moving() && self.map.camera.size[0] > 1.0;
        if let Some(handle) = handle.as_ref().filter(|_| is_settled && self.map.failed.is_none()) {
            self.ask(handle);
        }
        let changed = self.map.paint(self.now, handle.as_ref());
        self.map.paint_atlas(self.now, handle.as_ref());
        self.map.reveal();
        self.map.darken(self.now);
        changed
    }

    /// Asks for all that is missing.
    fn ask(&mut self, handle: &AppHandle<State>) {
        let (map, now) = (&mut self.map, self.now);
        if now - map.listed >= STALE && !map.asked.index {
            map.asked.index = true;
            let handle = handle.clone();
            let _ = rune::task::spawn("map times", move || {
                let index = Index::fetch();
                handle.update(move |s: &mut State, tx| {
                    s.map.asked.index = false;
                    match index {
                        Ok(index) => {
                            s.map.pieces.keep_listed(&index);
                            (s.map.index, s.map.listed) = (index, s.now);
                        }
                        // Old times will do if there are any.
                        Err(_) if s.map.listed > 0 => s.map.listed = s.now,
                        Err(error) => s.map.failed = Some(error),
                    }
                    s.tend_map();
                    tx.retained_only(s.map.region.token());
                });
            });
        }
        while let Some(ids) = map.missing(now) {
            map.asked.pieces.push(ids.clone());
            let handle = handle.clone();
            let _ = rune::task::spawn("map weather", move || {
                let (pieces, failed) = fetch_pieces(ids.clone());
                handle.update(move |s: &mut State, tx| {
                    s.map.asked.pieces.retain(|asked| *asked != ids);
                    for (id, piece) in pieces {
                        s.map.pieces.insert(id, piece);
                    }
                    match failed {
                        // There is a newer list, and what the old one names is gone.
                        Some(Error::NotCovered) if s.now - s.map.listed > 60 => s.map.listed = 0,
                        Some(error) => s.map.failed = Some(error),
                        None => {}
                    }
                    s.tend_map();
                    tx.retained_only(s.map.region.token());
                });
            });
        }
        for id in map.wanted_tiles() {
            if map.asked.tiles.len() >= 6 {
                break;
            }
            if map.tiles.contains(id) || !map.asked.tiles.insert(id) {
                continue;
            }
            let handle = handle.clone();
            let _ = rune::task::spawn("map tile", move || {
                let tile = id.fetch();
                handle.update(move |s: &mut State, tx| s.tile_fetched(id, tile, tx));
            });
        }
    }

    fn tile_fetched(&mut self, id: TileId, tile: Result<Tile, Error>, tx: &mut Tx) {
        self.map.asked.tiles.remove(&id);
        match tile {
            Ok(tile) => {
                let wanted = self.map.wanted_tiles();
                self.map.tiles.insert(id, tile, &wanted);
            }
            Err(error) => self.map.failed = Some(error),
        }
        self.tend_map();
        tx.retained_only(self.map.region.token());
    }

    /// Opens the map with made-up weather. Used for screenshots.
    #[cfg(debug_assertions)]
    pub fn show_map(&mut self, kind: Kind) {
        self.map.kind = kind;
        self.map.index = Index::sample(self.now);
        self.map.listed = self.now;
        self.map.pieces = Pieces::sample(&self.map.index);
        self.open_map();
    }

    /// Asks again for what did not come.
    pub fn retry_map(&mut self) {
        self.map.failed = None;
        self.tend_map();
    }

    /// Shows a map, as the type it was last left on.
    pub fn pick_map(&mut self, map: Kind, tx: &mut Tx) {
        self.pick_type(self.map.layers.type_of(map), tx);
    }

    pub fn pick_type(&mut self, kind: Kind, tx: &mut Tx) {
        if self.map.kind != kind {
            self.map.kind = kind;
            self.map.layers.keep_type(kind);
            self.map.breeze.clear();
            self.stop_playing(tx);
            self.keep_layers();
        }
    }

    pub fn switch_layer(&mut self, layer: Layer) {
        self.map.layers.switch(layer, self.map.kind);
        if layer == Layer::Wind {
            self.map.breeze.clear();
        }
        self.keep_layers();
    }

    fn keep_layers(&mut self) {
        self.map.failed = None;
        self.settings.map_layers = self.map.layers;
        self.settings.save();
        self.tend_map();
    }

    /// Opens something over the map, or closes it if it is open.
    pub fn toggle_panel(&mut self, panel: Panel) {
        let is_open = self.map.open.as_ref() == Some(&panel);
        self.map.close();
        self.map.open = (!is_open).then_some(panel);
    }

    /// Shows a storm's card, and goes there if it was found on the list.
    pub fn pick_storm(&mut self, id: Arc<str>, travels: bool, tx: &mut Tx) {
        let (map, now) = (&mut self.map, self.now);
        let time = map.key(now).1;
        let Some(fix) = map.storm(&id).and_then(|storm| storm.at(time)) else { return };
        map.close();
        let at = world(fix.lon, fix.lat);
        let mut on_top = false;
        if travels {
            if !map.layers.tropical {
                map.layers.tropical = true;
                self.settings.map_layers = map.layers;
                self.settings.save();
            }
            let view = map.camera.view;
            // The short way round the world.
            let center = [at[0] + (view.center[0] - at[0]).round(), at[1]];
            map.camera.approach(View { center, zoom: view.zoom.clamp(3000.0, 9000.0) }, tx.clock());
            tx.wake_at(tx.clock());
        } else {
            let ([x, y], [width, height]) = (map.camera.drawn(at), map.camera.size);
            on_top = y > height - 240.0 && x < width * 0.75;
        }
        self.map.open = Some(Panel::Storm { id, on_top });
    }

    /// A tap on the map itself: on a storm, or somewhere else to close what is open. True if that
    /// changed anything.
    fn tap_map(&mut self, at: [f32; 2], tx: &mut Tx) -> bool {
        let map = &self.map;
        let reach = |fix: &Fix| {
            let [x, y] = map.camera.drawn(world(fix.lon, fix.lat));
            (x - at[0]).hypot(y - at[1])
        };
        let near: Vec<Arc<str>> = if map.layers.tropical {
            map.storms(self.now)
                .iter()
                .filter(|(_, fix)| reach(fix) < REACH)
                .map(|(storm, _)| storm.id.clone())
                .collect()
        } else {
            Vec::new()
        };
        let is_changed = match &near[..] {
            [] => self.map.close(),
            [only] => {
                self.pick_storm(only.clone(), false, tx);
                true
            }
            _ => {
                self.map.close();
                self.map.open = Some(Panel::Storms(Some(near.clone())));
                true
            }
        };
        if !near.is_empty() {
            tx.haptic(Haptic::Selection);
        }
        is_changed
    }

    /// Has the tape come to rest on a time that the map has a picture for.
    fn stop_playing(&mut self, tx: &mut Tx) {
        self.map.playing = None;
        if let Some(time) = self.map.time {
            let time = self.map.tape.goal().unwrap_or(time);
            self.glide_to(time, tx);
        }
    }

    pub fn glide_to(&mut self, time: i64, tx: &mut Tx) {
        self.map.glide(time, 10.0, self.now, tx.clock());
        self.tend_map();
        tx.wake_at(tx.clock());
    }

    pub fn pick_style(&mut self, style: Style) {
        (self.map.style, self.map.failed) = (style, None);
        self.map.camera.deepest = style.deepest();
        self.map.camera.jump(self.map.camera.view);
        self.settings.map_style = style;
        self.settings.save();
        self.tend_map();
    }

    pub fn toggle_play(&mut self, tx: &mut Tx) {
        let (map, now) = (&mut self.map, self.now);
        if map.playing.is_some() {
            return self.stop_playing(tx);
        }
        let head = map.key(now).1;
        // From the last time it can only start over, and what comes next is of most use.
        let is_last = map.index.after(map.kind, head).next().is_none();
        let from = if is_last { map.index.latest(map.kind, now) } else { head };
        map.tape.stop();
        (map.time, map.failed) = (Some(from), None);
        map.playing = Some(Playing { from, clock: tx.clock(), rested: 0.0 });
        tx.wake_at(tx.clock());
        self.tend_map();
    }

    /// Moves the map, its time and the wind on by themselves. Runs at the start of every frame.
    /// True if the page has to be built again.
    pub fn move_map(&mut self, clock: f64, tx: &mut Tx) -> bool {
        if self.pages.last() != Some(&Page::Map) {
            return false;
        }
        let (map, now) = (&mut self.map, self.now);
        let is_panning = map.camera.is_moving();
        let is_moving = is_panning || map.tape.is_moving() || map.playing.is_some();
        map.camera.advance(clock);
        // What does not move with the map finds its place again.
        let has_arrived = is_panning && !map.camera.is_moving();
        if map.blow(clock) || is_moving {
            tx.wake_at(clock);
        }
        if !is_moving {
            return false;
        }
        let was = map.key(now);
        map.run_tape(now, clock);
        map.play(now, clock);
        let is_playing = map.playing.is_some();
        if !is_playing {
            self.turned(was.1, tx);
        }
        // While it plays, every new picture builds the page.
        let is_new = !is_playing && self.map.key(now) != was;
        self.tend_map() | is_new | has_arrived
    }

    /// Something moved the map, and nothing but that has changed.
    fn moved_map(&mut self, tx: &mut Tx) {
        let changed = self.tend_map();
        if changed {
            tx.retained_only(self.map.region.token());
        } else {
            tx.live_only();
        }
    }

    pub fn drag_map(&mut self, drag: &mut Drag, tx: &mut Tx) {
        let map = &mut self.map;
        match drag.phase {
            Phase::Down => {
                map.camera.stop();
                map.travel = [0.0; 2];
                tx.live_only();
            }
            Phase::Move => {
                let step = [drag.dx - map.travel[0], drag.dy - map.travel[1]];
                // The second tap of two that stays down zooms.
                if drag.clicks.is_multiple_of(2) {
                    if !map.zooming && drag.dx.hypot(drag.dy) < TAP {
                        return tx.live_only();
                    }
                    // It starts from here, or the map would leap by what it takes to tell it from a tap.
                    if map.zooming {
                        map.camera.zoom((step[1] / DOUBLE).exp2(), [drag.start_x, drag.start_y]);
                    }
                    (map.zooming, map.left) = (true, None);
                } else {
                    map.camera.pan(step);
                }
                map.travel = [drag.dx, drag.dy];
                self.moved_map(tx);
            }
            Phase::Up => {
                let has_zoomed = std::mem::take(&mut map.zooming);
                let is_tap = !has_zoomed && drag.dx.hypot(drag.dy) < TAP && !drag.cancelled();
                let is_double = drag.clicks.is_multiple_of(2);
                if is_tap && is_double {
                    map.step_zoom([drag.x, drag.y], tx.clock());
                } else if !is_tap && !has_zoomed && !drag.cancelled() {
                    map.camera.coast(drag.velocity(), tx.clock());
                }
                tx.wake_at(tx.clock());
                if is_tap && !is_double && self.tap_map([drag.x, drag.y], tx) {
                    self.tend_map();
                    tx.retained_only(self.map.region.token());
                    // What a drag changes would come and go at once otherwise.
                    tx.animated();
                } else {
                    self.moved_map(tx);
                }
            }
        }
    }

    pub fn pinch_map(&mut self, pinch: MagnifyEvent, tx: &mut Tx) {
        self.map.camera.stop();
        self.map.left = None;
        self.map.zooming = pinch.phase != GesturePhase::Ended && !pinch.wheel;
        self.map.camera.zoom(1.0 + pinch.delta, [pinch.x, pinch.y]);
        self.moved_map(tx);
    }

    /// Two fingers that move together, or a mouse wheel.
    pub fn wheel_map(&mut self, wheel: WheelEvent, tx: &mut Tx) {
        self.map.camera.stop();
        if wheel.touch {
            self.map.camera.pan([wheel.dx, wheel.dy]);
        } else {
            self.map.left = None;
            self.map.camera.zoom((wheel.dy / 300.0).exp(), [wheel.x, wheel.y]);
        }
        self.moved_map(tx);
    }
}
