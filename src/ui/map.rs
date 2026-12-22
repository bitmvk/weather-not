//! The weather map: a layer to choose at the top, the time down the right side, and the world to
//! move with a finger or two.

use super::app::{Page, State};
use super::camera::Camera;
use super::marks::GLIDE;
use super::palette::{Rgb, WHITE, rgb};
use super::parts::{Icon, Press, print};
use crate::map::paint::{self, Canvas, Ground, View, world};
use crate::map::{Fields, Index, Layer, Moment, PieceId, Pieces, Style, Tile, TileId, Tiles, Town, fetch_pieces};
use crate::net::Error;
use crate::units::Units;
use crate::weather::HOUR;
use rune::{
    AppHandle, Cx, Drag, El, GesturePhase, Haptic, LineCap, Live, MagnifyEvent, Phase, Pixels, RetainedRegion, Shape,
    Tx, WheelEvent, canvas, col, el, row,
};
use std::collections::HashSet;
use std::sync::Arc;

/// Panels over the map.
const PANEL: Rgb = rgb(0x2B3C55);
/// Their edge, which sets them apart from dark land.
const EDGE: f32 = 0.14;
/// How much larger than the screen the picture is, so there is something to move into view.
const ROOM: [f32; 2] = [1.5, 1.3];
/// Pixels to a point. The sharpest phones have three, but nothing on the map is that fine.
const SCALE: f32 = 2.0;
/// How long the list of times is good for. A new one comes about three times an hour.
const STALE: i64 = 10 * 60;
/// The size of round buttons, and of the time scale across.
const BUTTON: f32 = 38.0;
const WIDE: f32 = 44.0;
/// Above the first time and below the last on the time scale.
const PAD: f32 = 18.0;

/// The weather at a time.
type Key = (Layer, i64);

struct Painted {
    ground: Arc<Ground>,
    weather: Option<Key>,
    /// How many pieces of weather went into it.
    pieces: usize,
    moment: Option<Moment>,
}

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
    /// None for the latest, which goes on as time passes.
    pub time: Option<i64>,
    /// While the map plays: how many times of the scale have gone by, and when it last moved.
    playing: Option<(f32, f64)>,
    style: Style,
    /// The list of styles is open.
    choosing: bool,
    /// The weather over the land, and what is on it.
    picture: Pixels,
    painted: Option<Painted>,
    painting: bool,
    /// The towns with a name on the picture.
    towns: Vec<Town>,
    index: Index,
    /// When that came.
    listed: i64,
    pieces: Pieces,
    fields: Fields,
    tiles: Tiles,
    asked: Asked,
    /// Why the last download did not come. Nothing is asked for again before someone says so.
    failed: Option<Error>,
    /// Two fingers are on the map.
    pinching: bool,
    /// How far the finger on the map has come so far.
    travel: [f32; 2],
    /// The page, which can be built again without the forecast under it.
    pub region: RetainedRegion,
    /// The handle of the time scale, and whether a finger has it.
    thumb: Live<[f32; 2]>,
    sliding: bool,
}

impl Map {
    pub fn new(style: Style) -> Map {
        Map {
            camera: Camera::new(world(0.0, 30.0), style.deepest()),
            layer: Layer::default(),
            time: None,
            playing: None,
            style,
            choosing: false,
            picture: Pixels::new(),
            painted: None,
            painting: false,
            towns: Vec::new(),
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
            thumb: Live::new([0.0; 2]),
            sliding: false,
        }
    }

    /// What should be on screen.
    fn key(&self, now: i64) -> Key {
        let times = self.index.times(self.layer, now);
        let is_there = |time: &i64| times.first() <= Some(time) && Some(time) <= times.last();
        (self.layer, self.time.filter(is_there).unwrap_or_else(|| self.index.latest(self.layer, now)))
    }

    /// Whether the picture on screen is of what it should be.
    fn is_current(&self, now: i64) -> bool {
        self.painted.as_ref().is_some_and(|painted| painted.weather == Some(self.key(now)))
    }

    /// The canvas for what is looked at right now.
    fn canvas(&self) -> Canvas {
        let size = std::array::from_fn(|i| (self.camera.size[i] * ROOM[i] / 2.0).round() * 2.0);
        Canvas { view: self.camera.view, size, scale: SCALE }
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
            let (key, pieces) = weather.map_or((None, 0), |(key, pieces)| (Some(key), pieces));
            (Painted { ground, weather: key, pieces, moment }, picture, failed)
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

    /// Puts a finished picture on screen.
    fn hang(&mut self, painted: Painted, picture: Vec<u8>) {
        self.painting = false;
        let canvas = painted.ground.canvas;
        let [width, height] = canvas.pixels();
        self.picture.set(width, height, picture);
        // While only the weather changes, the names stay as they are.
        let is_moved = self.painted.as_ref().is_none_or(|last| !Arc::ptr_eq(&last.ground, &painted.ground));
        self.camera.rebase(canvas.view);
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
        let times = self.index.times(layer, now);
        let next = times.iter().copied().filter(|&t| t > time).take(if is_playing { 5 } else { 2 });
        // It goes round.
        let first = times.first().copied().filter(|_| is_playing);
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
        let Some((at, last)) = self.playing else { return };
        let times = self.index.times(self.layer, now);
        let passed = (clock - last).clamp(0.0, 0.1) as f32;
        let i = (at as usize).min(times.len() - 1);
        let mut next = at;
        if i + 1 >= times.len() {
            // The end stays for a moment.
            next = if at.fract() > 0.9 { 0.0 } else { at + passed };
        } else if self.pieces.count(&self.index.around(self.layer, times[i + 1]), &self.canvas()).is_some() {
            // Times that lie close together pass faster.
            let speed = match times[i + 1] - times[i] {
                ..=900 => 6.0,
                901..=HOUR => 3.5,
                _ => 2.2,
            };
            next = (at + passed * speed).min((i + 1) as f32);
        }
        self.playing = Some((next, clock));
        let i = (next as usize).min(times.len() - 1);
        let step = times.get(i + 1).map_or(0, |after| after - times[i]);
        self.time = Some(times[i] + (step as f32 * next.fract()) as i64);
    }

    /// The step of the scale that is nearest to a time, with what lies between counted in parts.
    fn step(times: &[i64], time: i64) -> f32 {
        let next = times.partition_point(|&t| t <= time);
        match (next.checked_sub(1).map(|i| times[i]), times.get(next)) {
            (Some(a), Some(&b)) => (next - 1) as f32 + (time - a) as f32 / (b - a) as f32,
            _ => next.saturating_sub(1) as f32,
        }
    }

    fn stop(&mut self, now: i64) {
        if self.playing.take().is_some() {
            let times = self.index.times(self.layer, now);
            let near = times.iter().min_by_key(|&&t| (t - self.time.unwrap_or(now)).abs()).copied();
            self.time = near.filter(|&time| time != self.index.latest(self.layer, now));
        }
    }
}

/// The towns that get a name: the largest first, and none where there is one already.
fn named(camera: &Camera, ground: &Ground) -> Vec<Town> {
    let canvas = ground.canvas;
    let mut taken: Vec<[f32; 2]> = Vec::new();
    let edge = std::array::from_fn::<f32, 2, _>(|i| (canvas.size[i] - camera.size[i]) / 2.0);
    // Street tiles hold only the towns that belong on them.
    let most = ground.towns.as_ref().map_or((canvas.view.zoom / 256.0).log2() as u8 + 2, |_| u8::MAX);
    let mut free = |town: &&Town| {
        let [x, y] = camera.place(town.at);
        let is_near =
            (-edge[0]..camera.size[0] + edge[0]).contains(&x) && (-edge[1]..camera.size[1] + edge[1]).contains(&y);
        let is_free = is_near && taken.iter().all(|[a, b]| (x - a).abs() > 96.0 || (y - b).abs() > 44.0);
        if is_free {
            taken.push([x, y]);
        }
        is_free
    };
    let towns = ground.towns.as_deref().unwrap_or(crate::map::towns());
    towns.iter().filter(|town| town.rank <= most).filter(|town| free(town)).cloned().collect()
}

impl State {
    pub fn open_map(&mut self) {
        self.open(Page::Map);
        (self.map.failed, self.map.time, self.map.playing, self.map.choosing) = (None, None, None, false);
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
        self.map.paint(self.now, handle.as_ref())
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
        let wanted = TileId::covering(map.style, &map.canvas());
        for &id in &wanted {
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
                let wanted = TileId::covering(self.map.style, &self.map.canvas());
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

    fn pick_layer(&mut self, layer: Layer) {
        if self.map.layer != layer {
            self.map.stop(self.now);
            self.map.layer = layer;
            self.map.failed = None;
            self.tend_map();
        }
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
        let now = self.now;
        if self.map.playing.is_some() {
            self.map.stop(now);
        } else {
            let times = self.map.index.times(self.map.layer, now);
            let at = Map::step(&times, self.map.key(now).1);
            // From the last time it can only start over.
            let at = if at as usize + 1 >= times.len() { 0.0 } else { at };
            (self.map.playing, self.map.failed) = (Some((at, tx.clock())), None);
            tx.wake_at(tx.clock());
        }
        self.tend_map();
    }

    /// Moves the map and its time on by themselves. Runs at the start of every frame.
    /// True if the page has to be built again.
    pub fn move_map(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let is_playing = self.map.playing.is_some() && self.pages.last() == Some(&Page::Map);
        if !self.map.camera.is_moving() && !is_playing {
            return false;
        }
        self.map.camera.advance(clock);
        if is_playing {
            self.map.play(self.now, clock);
        }
        tx.wake_at(clock);
        self.tend_map()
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

    /// A finger on the time scale.
    fn slide_time(&mut self, drag: &Drag, tx: &mut Tx) {
        self.map.stop(self.now);
        let times = self.map.index.times(self.map.layer, self.now);
        let last = (times.len() - 1) as f32;
        let y = drag.y.clamp(PAD, drag.h - PAD);
        let time = times[((y - PAD) / (drag.h - 2.0 * PAD) * last).round() as usize];
        let is_new = self.map.key(self.now).1 != time;
        self.map.sliding = drag.phase != Phase::Up;
        if self.map.sliding {
            self.map.thumb.snap([0.0, y]);
        }
        if is_new {
            tx.haptic(Haptic::Selection);
            self.map.time = Some(time).filter(|&time| time != self.map.index.latest(self.map.layer, self.now));
            self.map.failed = None;
            self.tend_map();
            tx.retained_only(self.map.region.token());
        } else if self.map.sliding {
            tx.live_only();
        }
    }
}

pub fn view(s: &State) -> El {
    let all = Some(0.0);
    s.map.region.view("map", |s: &State, cx: &mut Cx<State>| page(s, cx)).pin(all, all, all, all)
}

fn page(s: &State, cx: &Cx<State>) -> El {
    let (width, height) = cx.window_size();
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
    // Half the screen is enough for a finger to find every time.
    let tall = (height * 0.5).min(height - top - bottom - 250.0);
    let times = col()
        .pin(None, Some(top + BUTTON + 14.0), Some(8.0), None)
        .items_center()
        .gap(8.0)
        .child(scale(s, tall))
        .child(play_button(s));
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
    let names = map.towns.iter().filter(is_clear).map(|town| {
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
    });
    let city = city.map(|at| {
        pin(at)
            .key("city")
            .child(dot(24.0, ink.alpha(0.28)))
            .child(dot(13.0, ink.into()))
            .child(dot(7.0, around.into()))
            .children(number(at).map(|number| shaded(&number, 19.0, 850.0).absolute(16.0, -12.0)))
    });
    world.child(picture).children(names).children(city)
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
            .pick(move |s, _| s.pick_layer(layer))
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

/// The time, running down as it does in the forecast.
fn scale(s: &State, height: f32) -> El {
    let map = &s.map;
    let times = map.index.times(map.layer, s.now);
    let (_, picked) = map.key(s.now);
    let zone = s.place().map(|place| place.zone());
    let y = |step: f32| PAD + step / (times.len() - 1).max(1) as f32 * (height - 2.0 * PAD);
    // What was seen ends here, and the forecast begins.
    let latest = map.index.latest(map.layer, s.now);

    let mut marks = Shape::new();
    let mut names: Vec<(&str, f32)> = Vec::new();
    let mut day = zone.as_ref().map_or(0, |zone| zone.midnight(s.now));
    for (i, &time) in times.iter().enumerate() {
        let midnight = zone.as_ref().map_or(0, |zone| zone.midnight(time));
        let name = if time == latest {
            Some("Now")
        } else if midnight > day {
            zone.as_ref().map(|zone| &zone.weekday(time)[..3])
        } else {
            None
        };
        day = day.max(midnight);
        let (long, strength) = if name.is_some() { (10.0, 0.75) } else { (5.0, 0.4) };
        let at = y(i as f32);
        marks = marks.line([WIDE - 8.0 - long, at], [WIDE - 8.0, at], 1.5, LineCap::Round, WHITE.alpha(strength));
        // Late in the evening tomorrow is too close to now.
        if let Some(name) = name.filter(|_| names.last().is_none_or(|&(_, last)| at - last > 13.0)) {
            names.push((name, at));
        }
    }
    let at = y(Map::step(&times, picked));
    if map.playing.is_some() {
        map.thumb.snap([0.0, at]);
    } else if !map.sliding {
        map.thumb.set([0.0, at]);
    }
    let says = zone.as_ref().map_or(String::new(), |zone| {
        // Between two times it goes in whole steps, as a clock does.
        let round = if picked > latest { HOUR / 2 } else { 600 };
        let time = picked.div_euclid(round) * round;
        let clock = s.units().clock(zone.hour(time));
        match time {
            _ if picked == latest && map.index.last_seen(map.layer).is_none() => "Now".into(),
            _ if zone.midnight(time) == zone.midnight(s.now) => clock,
            _ => format!("{} {clock}", &zone.weekday(time)[..3]),
        }
    });
    // Not white yet while the picture is still of another time.
    let paper = if map.playing.is_some() || map.is_current(s.now) { WHITE } else { PANEL.mix(WHITE, 0.55) };
    let label = row()
        .pin(None, Some(-12.0), Some(26.0), None)
        .h(24.0)
        .px(9.0)
        .items_center()
        .radius(12.0)
        .fill(paper.into())
        .shadow(2.0, 8.0, rgb(0).alpha(0.3))
        .child(print(&says, 13.0, 750.0, PANEL));
    let knob = el().absolute(WIDE - 22.0, -9.0).size(18.0, 18.0).radius(9.0).fill(WHITE.into());
    let thumb = el()
        .key("time")
        .absolute(0.0, 0.0)
        .size(WIDE, 0.0)
        .live_offset(map.thumb.smooth(GLIDE))
        .child(knob.shadow(2.0, 8.0, rgb(0).alpha(0.3)))
        .child(label);
    // The label of the picked time would cover part of a name.
    let names = names
        .into_iter()
        .filter(|&(_, name)| (name - at).abs() > 16.0)
        .map(|(name, y)| print(name, 11.0, 600.0, WHITE.alpha(0.85)).absolute(5.0, y - 7.0));
    el().key("times")
        .size(WIDE, height)
        .role("slider")
        .label(format!("Time: {says}"))
        .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| s.slide_time(drag, tx))
        .child(
            el().absolute(0.0, 0.0).size(WIDE, height).radius(18.0).fill(PANEL.into()).border(1.0, WHITE.alpha(EDGE)),
        )
        .child(canvas(marks).absolute(0.0, 0.0).size(WIDE, height))
        .children(names)
        .child(thumb)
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
        Some(last) if time <= last => "Seen by satellite, NOAA",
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
