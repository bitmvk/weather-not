//! The weather map: a layer to choose at the top, the time down the right side, and the world to
//! move with a finger or two.

use super::app::{Page, State};
use super::breeze::{Breeze, Flow};
use super::camera::Camera;
use super::palette::{Rgb, WHITE, rgb};
use super::parts::{Icon, Press, print};
use super::tape::{self, Tape};
use crate::map::paint::{self, Canvas, Ground, View, world};
use crate::map::{Fields, Index, Layer, Moment, PieceId, Pieces, Style, Tile, TileId, Tiles, Town, fetch_pieces};
use crate::net::Error;
use crate::units::Units;
use crate::weather::HOUR;
use rune::{
    AppHandle, Cx, Drag, El, GesturePhase, LineCap, Live, MagnifyEvent, Phase, Pixels, RetainedRegion, Shape, Tx,
    WheelEvent, canvas, canvas_live, col, el, row,
};
use std::cell::Cell;
use std::collections::HashSet;
use std::sync::Arc;

/// Panels over the map.
pub const PANEL: Rgb = rgb(0x2B3C55);
/// Their edge, which sets them apart from dark land.
pub const EDGE: f32 = 0.14;
/// How much larger than the screen the picture is, so there is something to move into view.
const ROOM: [f32; 2] = [1.5, 1.3];
/// Pixels to a point. The sharpest phones have three, but nothing on the map is that fine.
const SCALE: f32 = 2.0;
/// How long the list of times is good for. A new one comes about three times an hour.
const STALE: i64 = 10 * 60;
/// The size of round buttons.
const BUTTON: f32 = 38.0;

/// The weather at a time.
type Key = (Layer, i64);

/// The map while it plays.
pub struct Playing {
    /// Where it starts over.
    from: i64,
    /// When it last moved.
    clock: f64,
    /// How long it has been at the end.
    rested: f64,
}

struct Painted {
    ground: Arc<Ground>,
    weather: Option<Key>,
    /// How many pieces of weather went into it.
    pieces: usize,
    moment: Option<Moment>,
    /// On a map of the wind.
    flow: Option<Flow>,
}

/// The whole world, painted coarsely. It lies under the picture, which covers little of the screen
/// when someone zooms out fast.
struct Atlas {
    picture: Pixels,
    /// Its style, how many tiles it has, and the weather on it.
    painted: Option<(Style, usize, Option<Key>)>,
    painting: bool,
    /// It only shows where the picture ends.
    opacity: Live<f32>,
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
    pub layer: Layer,
    /// The time under the head of the tape. None for the latest, which goes on as time passes.
    pub time: Option<i64>,
    pub tape: Tape,
    pub playing: Option<Playing>,
    style: Style,
    /// The list of styles is open.
    choosing: bool,
    /// The weather over the land, and what is on it.
    picture: Pixels,
    painted: Option<Painted>,
    painting: bool,
    atlas: Atlas,
    /// The towns with a name on the picture, in the groups of `NAMES`.
    towns: [Vec<Town>; 3],
    names: [Live<f32>; 3],
    pub index: Index,
    /// When that came.
    listed: i64,
    pieces: Pieces,
    fields: Fields,
    tiles: Tiles,
    asked: Asked,
    /// Why the last download did not come. Nothing is asked for again before someone says so.
    pub failed: Option<Error>,
    /// Two fingers are on the map.
    pinching: bool,
    /// How far the finger on the map has come so far.
    travel: [f32; 2],
    /// The page, which can be built again without the forecast under it.
    pub region: RetainedRegion,
    breeze: Breeze,
    /// When the wind last moved.
    blown: f64,
    /// Someone asked their phone for less motion.
    is_still: Cell<bool>,
}

impl Map {
    pub fn new(style: Style) -> Map {
        Map {
            camera: Camera::new(world(0.0, 30.0), style.deepest()),
            layer: Layer::default(),
            time: None,
            tape: Tape::default(),
            playing: None,
            style,
            choosing: false,
            picture: Pixels::new(),
            painted: None,
            painting: false,
            atlas: Atlas { picture: Pixels::new(), painted: None, painting: false, opacity: Live::new(0.0) },
            towns: Default::default(),
            names: std::array::from_fn(|_| Live::new(1.0)),
            index: Index::default(),
            listed: 0,
            pieces: Pieces::default(),
            fields: Fields::default(),
            tiles: Tiles::default(),
            asked: Asked::default(),
            failed: None,
            pinching: false,
            travel: [0.0; 2],
            region: RetainedRegion::new(),
            breeze: Breeze::default(),
            blown: 0.0,
            is_still: Cell::new(false),
        }
    }

    /// What should be on screen. The tape can lie between two stops, but only while the map plays
    /// is there a picture for that.
    pub fn key(&self, now: i64) -> Key {
        let head = self.head(now);
        let is_between = self.playing.is_some() || self.time.is_none();
        (self.layer, if is_between { head } else { self.index.stop(self.layer, head) })
    }

    /// Whether the picture on screen is of what it should be.
    pub fn is_current(&self, now: i64) -> bool {
        self.painted.as_ref().is_some_and(|painted| painted.weather == Some(self.key(now)))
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

    /// The weather that can be painted: what should be there, or another time of the same layer
    /// until that is here.
    fn at_hand(&self, canvas: &Canvas, now: i64) -> Option<(Key, usize)> {
        let key = self.key(now);
        let last = self.painted.as_ref().and_then(|painted| painted.weather);
        let count = |key: Key| Some((key, self.pieces.count(&self.index.around(key.0, key.1), canvas)?));
        count(key).or_else(|| count(last.filter(|last| last.0 == key.0)?))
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
        let is_sharp = if self.pinching || camera.is_moving() {
            (0.75..1.4).contains(&ratio)
        } else {
            (ratio - 1.0).abs() < 0.001
        };
        let is_near = (0..2).all(|i| {
            let moved = (camera.view.center[i] - canvas.view.center[i]).abs() * camera.view.zoom;
            moved < f64::from((wanted.size[i] - camera.size[i]) / 2.0) * 0.5
        });
        if canvas.size != wanted.size || !is_sharp || !is_near || painted.ground.style != self.style {
            return Some(wanted);
        }
        // The same view with more or other weather, or more under it.
        let tiles = self.tiles.best(&TileId::covering(self.style, &canvas)).len();
        let is_fresh = match self.at_hand(&canvas, now) {
            Some((key, pieces)) => painted.weather == Some(key) && painted.pieces == pieces,
            None => painted.weather.is_none(),
        };
        (!is_fresh || painted.ground.tiles != tiles).then_some(canvas)
    }

    /// Paints in the background, or right here without a handle. True if that changed the page.
    fn paint(&mut self, now: i64, handle: Option<&AppHandle<State>>) -> bool {
        let Some(canvas) = self.next_canvas(now) else { return false };
        let (style, tiles) = (self.style, self.tiles.best(&TileId::covering(self.style, &canvas)));
        let is_same =
            |ground: &Arc<Ground>| ground.canvas == canvas && ground.style == style && ground.tiles == tiles.len();
        let ground = self.painted.as_ref().map(|painted| painted.ground.clone()).filter(is_same);
        let weather = self.at_hand(&canvas, now);
        let parts = weather.and_then(|(key, _)| self.pieces.gather(&self.index.around(key.0, key.1), &canvas));
        let fields = self.fields.clone();
        let work = move || {
            let ground = ground.unwrap_or_else(|| Arc::new(Ground::new(canvas, style, &tiles)));
            let moment = parts.map(|parts| fields.unpack(&parts)).transpose();
            let (moment, failed) = match moment {
                Ok(moment) => (moment, None),
                Err(error) => (None, Some(error)),
            };
            let picture = ground.paint(weather.map(|((layer, _), _)| layer).zip(moment.as_ref()));
            let is_wind = weather.is_some_and(|((layer, _), _)| layer == Layer::Wind);
            let flow = moment.as_ref().filter(|_| is_wind).map(|wind| Flow::new(&canvas, wind));
            let (key, pieces) = weather.map_or((None, 0), |(key, pieces)| (Some(key), pieces));
            (Painted { ground, weather: key, pieces, moment, flow }, picture, failed)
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

    /// Paints the whole world to go under the picture, once there is nothing better to do.
    fn paint_atlas(&mut self, now: i64, handle: Option<&AppHandle<State>>) {
        let is_busy = self.painting || self.atlas.painting || self.playing.is_some() || self.tape.is_moving();
        if is_busy || self.pinching || self.camera.is_moving() || !self.is_current(now) {
            return;
        }
        let canvas = Atlas::CANVAS;
        let (style, tiles) = (self.style, self.tiles.best(&TileId::covering(self.style, &canvas)));
        let key = self.key(now);
        let parts = self.pieces.gather(&self.index.around(key.0, key.1), &canvas);
        let painted = Some((style, tiles.len(), parts.as_ref().map(|_| key)));
        if self.atlas.painted == painted {
            return;
        }
        let fields = self.fields.clone();
        let work = move || {
            let moment = parts.and_then(|parts| fields.unpack(&parts).ok());
            Ground::new(canvas, style, &tiles).without_lines().paint(moment.as_ref().map(|moment| (key.0, moment)))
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
        if self.is_still.get() {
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
        let (layer, time) = self.key(now);
        // Not for what a flick only passes by.
        let time = self.tape.goal().unwrap_or(time);
        let next = self.index.after(layer, time).take(if is_playing { 5 } else { 2 }).map(|frame| frame.time);
        // It goes round.
        let first = self.playing.as_ref().map(|playing| playing.from);
        let canvas = self.canvas();
        if self.asked.pieces.len() >= if is_playing { 4 } else { 2 } {
            return None;
        }
        [time].into_iter().chain(next).chain(first).find_map(|t| {
            self.index.around(layer, t).into_iter().find_map(|(frame, _)| {
                let mut missing = self.pieces.missing(frame, &canvas, t == time && !is_playing);
                missing.retain(|id| !self.asked.pieces.iter().flatten().any(|asked| asked == id));
                (!missing.is_empty()).then_some(missing)
            })
        })
    }

    /// Moves time on while the map plays. It waits where the weather is not here yet.
    fn play(&mut self, now: i64, clock: f64) {
        let head = self.head(now);
        let Some(playing) = &mut self.playing else { return };
        let passed = (clock - playing.clock).clamp(0.0, 0.1);
        playing.clock = clock;
        let Some(next) = self.index.after(self.layer, head).next().map(|frame| frame.time) else {
            // The end stays for a moment.
            playing.rested += passed;
            if playing.rested > 1.0 {
                (playing.rested, self.time) = (0.0, Some(playing.from));
            }
            return;
        };
        if self.pieces.count(&self.index.around(self.layer, next), &self.canvas()).is_none() {
            return;
        }
        // Hours a second. Pictures that lie close together pass slower.
        let before = self.index.around(self.layer, head).first().map_or(head, |(frame, _)| frame.time);
        let speed = match next - before {
            ..=900 => 1.5,
            901..=HOUR => 5.0,
            _ => 7.0,
        };
        self.time = Some((head + (passed * speed * HOUR as f64) as i64).min(next));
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
        let (ink, is_still) = (paint::streak(self.style), self.is_still.get());
        match flow.filter(|_| self.layer == Layer::Wind) {
            Some(flow) if !is_still => self.breeze.advance(passed, &self.camera, flow, ink),
            // A picture of it, with the same tails.
            Some(flow) if self.breeze.is_empty() => {
                (0..40).for_each(|_| self.breeze.advance(0.05, &self.camera, flow, ink));
            }
            Some(_) => {}
            None => self.breeze.clear(),
        }
        !is_still && !self.breeze.is_empty()
    }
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
        (self.map.failed, self.map.time, self.map.playing, self.map.choosing) = (None, None, None, false);
        self.map.tape.stop();
        self.center_map();
        self.tend_map();
    }

    /// Where the current city is in the world.
    fn city(&self) -> Option<[f64; 2]> {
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
        let is_settled = !self.map.pinching && !self.map.camera.is_moving() && self.map.camera.size[0] > 1.0;
        if let Some(handle) = handle.as_ref().filter(|_| is_settled && self.map.failed.is_none()) {
            self.ask(handle);
        }
        let changed = self.map.paint(self.now, handle.as_ref());
        self.map.paint_atlas(self.now, handle.as_ref());
        self.map.reveal();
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
    pub fn show_map(&mut self, layer: Layer) {
        self.map.layer = layer;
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

    fn pick_layer(&mut self, layer: Layer, tx: &mut Tx) {
        if self.map.layer != layer {
            self.map.layer = layer;
            self.map.failed = None;
            self.stop_playing(tx);
            self.tend_map();
        }
    }

    /// Has the tape come to rest on a time that the layer has a picture for.
    fn stop_playing(&mut self, tx: &mut Tx) {
        self.map.playing = None;
        if let Some(time) = self.map.time {
            let time = self.map.tape.goal().unwrap_or(time);
            self.glide_to(time, tx);
        }
    }

    fn glide_to(&mut self, time: i64, tx: &mut Tx) {
        self.map.glide(time, 10.0, self.now, tx.clock());
        self.tend_map();
        tx.wake_at(tx.clock());
    }

    pub fn pick_style(&mut self, style: Style) {
        (self.map.style, self.map.choosing, self.map.failed) = (style, false, None);
        self.map.camera.deepest = style.deepest();
        self.map.camera.jump(self.map.camera.view);
        self.settings.map_style = style;
        self.settings.save();
        self.tend_map();
    }

    fn toggle_play(&mut self, tx: &mut Tx) {
        let (map, now) = (&mut self.map, self.now);
        if map.playing.is_some() {
            return self.stop_playing(tx);
        }
        let head = map.key(now).1;
        // From the last time it can only start over, and what comes next is of most use.
        let is_last = map.index.after(map.layer, head).next().is_none();
        let from = if is_last { map.index.latest(map.layer, now) } else { head };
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
        let is_moving = map.camera.is_moving() || map.tape.is_moving() || map.playing.is_some();
        map.camera.advance(clock);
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
        self.tend_map() | is_new
    }

    /// Something moved the map, and nothing but that has changed.
    fn moved_map(&mut self, tx: &mut Tx) {
        let changed = self.tend_map() | std::mem::take(&mut self.map.choosing);
        if changed {
            tx.retained_only(self.map.region.token());
        } else {
            tx.live_only();
        }
    }

    fn drag_map(&mut self, drag: &mut Drag, tx: &mut Tx) {
        let map = &mut self.map;
        match drag.phase {
            Phase::Down => {
                map.camera.stop();
                map.travel = [0.0; 2];
                tx.live_only();
            }
            Phase::Move => {
                let step = [drag.dx - map.travel[0], drag.dy - map.travel[1]];
                map.travel = [drag.dx, drag.dy];
                map.camera.pan(step);
                self.moved_map(tx);
            }
            Phase::Up => {
                let is_tap = drag.dx.hypot(drag.dy) < 8.0;
                if is_tap && drag.clicks == 2 && !drag.cancelled() {
                    let closer = map.camera.zoomed(2.0, [drag.x, drag.y]);
                    map.camera.approach(closer, tx.clock());
                } else if !is_tap && !drag.cancelled() {
                    map.camera.coast(drag.velocity(), tx.clock());
                }
                tx.wake_at(tx.clock());
                self.moved_map(tx);
            }
        }
    }

    fn pinch_map(&mut self, pinch: MagnifyEvent, tx: &mut Tx) {
        self.map.camera.stop();
        self.map.pinching = pinch.phase != GesturePhase::Ended && !pinch.wheel;
        self.map.camera.zoom(1.0 + pinch.delta, [pinch.x, pinch.y]);
        self.moved_map(tx);
    }

    /// Two fingers that move together, or a mouse wheel.
    fn wheel_map(&mut self, wheel: WheelEvent, tx: &mut Tx) {
        self.map.camera.stop();
        if wheel.touch {
            self.map.camera.pan([wheel.dx, wheel.dy]);
        } else {
            self.map.camera.zoom((wheel.dy / 300.0).exp(), [wheel.x, wheel.y]);
        }
        self.moved_map(tx);
    }
}

pub fn view(s: &State) -> El {
    let all = Some(0.0);
    s.map.region.view("map", |s: &State, cx: &mut Cx<State>| page(s, cx)).pin(all, all, all, all)
}

fn page(s: &State, cx: &Cx<State>) -> El {
    let (width, height) = cx.window_size();
    s.map.is_still.set(cx.is_reduced_motion());
    let safe = cx.safe_area();
    let (top, bottom) = (safe[0] + 8.0, safe[2].max(4.0) + 8.0);
    let surface = el()
        .key("world")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .label("Map")
        .on_layout(|s: &mut State, [_, _, width, height]| {
            if s.map.camera.size != [width, height] {
                s.map.camera.size = [width, height];
                s.center_map();
                s.tend_map();
            }
        })
        .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| s.drag_map(drag, tx))
        .on_wheel(|s: &mut State, wheel: WheelEvent, tx: &mut Tx| {
            s.wheel_map(wheel, tx);
            true
        })
        .on_magnify(|s: &mut State, pinch: MagnifyEvent, tx: &mut Tx| {
            s.pinch_map(pinch, tx);
            true
        })
        .child(ground(s, [width, height]));
    let bar = row()
        .absolute(10.0, top)
        .gap(6.0)
        .child(round(Icon::Back, "Back", |s, _| {
            s.back();
        }))
        .child(layers(s));
    let tall = (height * 0.52).min(height - top - bottom - 250.0);
    let now = s.map.index.latest(s.map.layer, s.now);
    let is_away = s.map.playing.is_none() && s.map.tape.goal().unwrap_or(s.map.key(s.now).1) != now;
    let back = is_away.then(|| {
        el().key("Now")
            .size(BUTTON + 12.0, BUTTON - 8.0)
            .radius(BUTTON / 2.0)
            .center()
            .fill(PANEL.into())
            .border(1.0, WHITE.alpha(EDGE))
            .role("button")
            .label("Back to now")
            .press_scale(0.9)
            .tap(move |s, tx| s.glide_to(now, tx))
            .child(print("Now", 13.0, 700.0, WHITE))
    });
    let times = col()
        .pin(None, Some(top + BUTTON + 14.0), Some(8.0), None)
        .items_center()
        .gap(8.0)
        .child(tape::view(s, tall))
        .child(play_button(s))
        .children(back);
    el().key("map")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(paint::space(s.map.style).into())
        .child(surface)
        .child(bar)
        .child(times)
        .child(notes(s).pin(Some(10.0), None, None, Some(bottom)))
        .child(corner(s).pin(None, None, Some(11.0), Some(bottom)))
}

/// A small round button on the map.
fn round(icon: Icon, label: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    el().key(label.to_owned())
        .size(BUTTON, BUTTON)
        .radius(BUTTON / 2.0)
        .center()
        .fill(PANEL.into())
        .border(1.0, WHITE.alpha(EDGE))
        .role("button")
        .label(label)
        .press_scale(0.9)
        .tap(press)
        .child(icon.draw(20.0, WHITE))
}

/// Everything that moves with the map.
fn ground(s: &State, [width, height]: [f32; 2]) -> El {
    let map = &s.map;
    let world = el()
        .absolute(0.0, 0.0)
        .size(width, height)
        .origin(0.0, 0.0)
        .live_scale(&map.camera.scale)
        .live_offset(&map.camera.offset);
    let Some(painted) = &map.painted else { return world };
    let [w, h] = painted.ground.canvas.size;
    let picture = el().absolute((width - w) / 2.0, (height - h) / 2.0).size(w, h).pixels(&map.picture);
    // Names keep their size.
    let pin = |at: [f64; 2]| {
        let [x, y] = map.camera.place(at);
        el().absolute(x, y).size(1.0, 1.0).origin(0.0, 0.0).screen_box(true)
    };
    let dot = |size: f32, color: rune::Color| {
        el().absolute(-size / 2.0, -size / 2.0).size(size, size).radius(size / 2.0).fill(color)
    };
    let city = s.city();
    let is_clear = |town: &&Town| {
        let [x, y] = map.camera.place(town.at);
        !city.is_some_and(|city| {
            let [a, b] = map.camera.place(city);
            (x - a).abs() < 70.0 && (y - b).abs() < 20.0
        })
    };
    let weather = painted.weather.map(|key| key.0).zip(painted.moment.as_ref());
    let number = |at: [f64; 2]| {
        let (layer, moment) = weather?;
        let number = paint::number(layer, moment, at)?;
        Some(if layer == Layer::Wind { s.units().wind(number) } else { s.units().temp(number) })
    };
    let (dark, light) = (rgb(0x17263A), WHITE);
    let (ink, around) = if painted.ground.style.is_light() { (dark, light) } else { (light, dark) };
    // An edge of the opposite colour, which reads on every weather.
    let shaded = |words: &str, size: f32, weight: f32| {
        let words = |color: rune::Color| print(words, size, weight, color);
        el().child(words(around.alpha(0.85)).absolute(0.6, 0.9)).child(words(ink.into()))
    };
    let name = |town: &Town| {
        let name = row()
            .absolute(7.0, -9.0)
            .gap(4.0)
            .child(shaded(&town.name, 12.5, 600.0))
            .children(number(town.at).map(|number| shaded(&number, 12.5, 850.0)));
        pin(town.at)
            .key(format!("town {} {:.4}", town.name, town.at[0]))
            .child(dot(6.0, around.alpha(0.5)))
            .child(dot(4.0, ink.into()))
            .child(name)
    };
    let names = map.towns.iter().zip(&map.names).map(|(towns, opacity)| {
        let all = el().absolute(0.0, 0.0).size(width, height).live_opacity(opacity);
        all.children(towns.iter().filter(is_clear).map(name))
    });
    let city = city.map(|at| {
        pin(at)
            .key("city")
            .child(dot(24.0, ink.alpha(0.28)))
            .child(dot(13.0, ink.into()))
            .child(dot(7.0, around.into()))
            .children(number(at).map(|number| shaded(&number, 19.0, 850.0).absolute(16.0, -12.0)))
    });
    let wind = canvas_live(&map.breeze.shape).absolute(0.0, 0.0).size(width, height);
    // The world, and the same again on both sides of it.
    let side = map.camera.base.zoom as f32;
    let [left, top] = [0, 1].map(|i| (-map.camera.base.center[i] * map.camera.base.zoom) as f32);
    let atlas = map.atlas.painted.iter().flat_map(|_| [-1.0, 0.0, 1.0]).map(|turn| {
        el().absolute(left + width / 2.0 + turn * side, top + height / 2.0).size(side, side).pixels(&map.atlas.picture)
    });
    let atlas = el().absolute(0.0, 0.0).size(width, height).live_opacity(&map.atlas.opacity).children(atlas);
    world.child(atlas).child(picture).child(wind).children(names).children(city)
}

/// Chooses the layer.
fn layers(s: &State) -> El {
    let chips = Layer::ALL.map(|layer| {
        let picked = layer == s.map.layer;
        let (fill, ink) = if picked { (WHITE.alpha(1.0), PANEL) } else { (WHITE.alpha(0.0), WHITE) };
        el().h(BUTTON - 6.0)
            .px(11.0)
            .center()
            .radius(BUTTON / 2.0 - 3.0)
            .fill(fill)
            .role("radio")
            .label(layer.name())
            .checked(picked)
            .press_scale(0.95)
            .pick(move |s, tx| s.pick_layer(layer, tx))
            .child(print(layer.name(), 13.5, 650.0, ink))
    });
    row()
        .key("layers")
        .px(3.0)
        .py(3.0)
        .radius(BUTTON / 2.0)
        .fill(PANEL.into())
        .border(1.0, WHITE.alpha(EDGE))
        .children(chips)
}

/// Plays the layer through all of its times.
fn play_button(s: &State) -> El {
    let (icon, label) = if s.map.playing.is_some() { (Icon::Pause, "Pause") } else { (Icon::Play, "Play") };
    round(icon, label, |s, tx| s.toggle_play(tx))
}

/// The way back to the city, and what the weather is painted on.
fn corner(s: &State) -> El {
    let map = &s.map;
    let is_away = s.city().filter(|_| map.painted.is_some()).is_some_and(|city| {
        let ([x, y], [width, height]) = (map.camera.place(city), map.camera.size);
        (x - width / 2.0).abs() > width / 4.0 || (y - height / 2.0).abs() > height / 4.0
    });
    let back = is_away.then(|| {
        round(Icon::Pin, "Back to your city", |s, tx| {
            if let Some(center) = s.city() {
                s.map.camera.approach(View { center, ..s.map.camera.view }, tx.clock());
                tx.wake_at(tx.clock());
            }
        })
    });
    let styles = map.choosing.then(|| {
        let rows = Style::ALL.map(|style| {
            let picked = style == map.style;
            let (fill, ink) = if picked { (WHITE.alpha(1.0), PANEL) } else { (WHITE.alpha(0.0), WHITE) };
            el().h(36.0)
                .px(14.0)
                .center()
                .radius(18.0)
                .fill(fill)
                .role("radio")
                .label(style.name())
                .checked(picked)
                .press_scale(0.95)
                .pick(move |s, _| s.pick_style(style))
                .child(print(style.name(), 13.5, 650.0, ink))
        });
        col()
            .key("styles")
            .px(4.0)
            .py(4.0)
            .radius(22.0)
            .fill(PANEL.into())
            .border(1.0, WHITE.alpha(EDGE))
            .children(rows)
    });
    col()
        .items_end()
        .gap(8.0)
        .children(back)
        .children(styles)
        .child(round(Icon::Sheets, "Map style", |s, _| s.map.choosing = !s.map.choosing))
}

/// What the colours mean and where everything comes from.
fn notes(s: &State) -> El {
    let map = &s.map;
    let (layer, time) = map.key(s.now);
    let source = match map.index.last_seen(layer) {
        Some(last) if time <= last && layer == Layer::Clouds => "Seen by satellite, NOAA. Poles: ECMWF",
        Some(last) if time <= last => "Seen by satellite, NOAA",
        None if time < s.now - HOUR => "Estimate, ECMWF",
        _ => "Forecast, ECMWF",
    };
    let ready = map.playing.is_some() || map.is_current(s.now);
    let note = print(if ready { source } else { "Loading" }, 11.0, 500.0, WHITE.alpha(0.85));
    let panel = col().gap(4.0).px(11.0).py(8.0).radius(14.0).fill(PANEL.into()).border(1.0, WHITE.alpha(EDGE));
    let failed = map.failed.as_ref().map(|error| {
        let why = match error {
            Error::NotCovered => "It is not on the server.",
            Error::Offline(why) | Error::Bad(why) => why,
        };
        col()
            .key("failed")
            .max_w(230.0)
            .px(13.0)
            .py(10.0)
            .gap(2.0)
            .radius(14.0)
            .fill(PANEL.into())
            .role("button")
            .press_scale(0.96)
            .tap(|s, _| s.retry_map())
            .child(print("No answer. Try again", 13.5, 700.0, WHITE))
            .child(print(why, 11.0, 400.0, WHITE.alpha(0.8)).wrap().w_full())
    });
    let (ink, around) = if map.style.is_light() { (rgb(0x17263A), WHITE) } else { (WHITE, rgb(0x0B1420)) };
    let credit = map.style.credit().map(|words| {
        let words = print(words, 9.5, 500.0, ink.alpha(0.9));
        el().px(5.0).py(1.0).radius(5.0).fill(around.alpha(0.55)).child(words)
    });
    col()
        .key("notes")
        .items_start()
        .gap(6.0)
        .children(failed)
        .child(panel.child(legend(layer, map.style, s.units())).child(note))
        .children(credit)
}

fn legend(layer: Layer, style: Style, units: Units) -> El {
    const WIDE: f32 = 112.0;
    const PARTS: usize = 40;
    let (range, names) = match layer {
        Layer::Rain => ([0.15, 1.0], ["Light".into(), "Heavy".into()]),
        Layer::Clouds => ([0.1, 1.0], ["Thin".into(), "Thick".into()]),
        Layer::Temperature => ([-20.0, 45.0].map(paint::heat_part), [units.temp(-20.0), units.temp(45.0)]),
        Layer::Wind => {
            ([0.0, 120.0].map(paint::wind_part), ["0".into(), format!("{} {}", units.wind(120.0), units.wind_unit())])
        }
    };
    let colors = paint::legend(layer, style);
    let bar = (0..PARTS).fold(Shape::new(), |shape, i| {
        let part = |i: usize| i as f32 / PARTS as f32;
        let color = colors(range[0] + (range[1] - range[0]) * part(i));
        // A little overlap leaves no gaps.
        shape.line([part(i) * WIDE, 2.5], [(part(i + 1) * WIDE + 0.5).min(WIDE), 2.5], 5.0, LineCap::Butt, color.into())
    });
    let [least, most] = names.map(|name: String| print(name, 11.0, 600.0, WHITE));
    col()
        .w(WIDE)
        .gap(2.0)
        .child(el().size(WIDE, 5.0).clip_rounded(2.5).child(canvas(bar).size(WIDE, 5.0)))
        .child(row().w_full().justify_between().child(least).child(most))
}
