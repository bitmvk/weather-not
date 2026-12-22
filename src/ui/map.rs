//! The weather map: a layer to choose at the top, the time down the right side, and the world to
//! move with a finger or two.

use super::app::{Page, State};
use super::camera::Camera;
use super::marks::GLIDE;
use super::palette::{Rgb, WHITE, YELLOW, rgb};
use super::parts::{Icon, Press, print};
use crate::barry::lines;
use crate::map::paint::{self, Canvas, Ground, SEA, View, world};
use crate::map::{Field, Layer, Town, towns};
use crate::net::Error;
use crate::units::Units;
use crate::weather::HOUR;
use rune::{
    AppHandle, Cx, Drag, El, GesturePhase, Haptic, LineCap, Live, MagnifyEvent, Phase, Pixels, RetainedRegion, Shape,
    Tx, WheelEvent, canvas, col, el, row,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Panels over the map.
const PANEL: Rgb = rgb(0x2B3C55);
/// How much larger than the screen the picture is, so there is something to move into view.
const ROOM: [f32; 2] = [1.5, 1.3];
/// Pixels to a point. The sharpest phones have three, but nothing on the map is that fine.
const SCALE: f32 = 2.0;
/// Times kept in memory, at about a megabyte each.
const KEPT: usize = 24;
/// How long a forecast is kept. A new one comes every six hours.
const STALE: i64 = 3 * HOUR;
/// Above the first time and below the last on the time scale.
const PAD: f32 = 20.0;

/// How far across and down Barry's words may reach.
const REMARK: [f32; 2] = [240.0, 182.0];

/// One picture of the weather: a layer at a time.
type Key = (Layer, i64);

struct Painted {
    ground: Arc<Ground>,
    weather: Option<Key>,
}

pub struct Map {
    pub camera: Camera,
    pub layer: Layer,
    /// None for now, which goes on as time passes.
    pub time: Option<i64>,
    /// The weather over the land, and what is on it.
    picture: Pixels,
    painted: Option<Painted>,
    painting: bool,
    /// The towns with a name on the picture.
    towns: Vec<&'static Town>,
    fields: HashMap<Key, Arc<Field>>,
    /// When the oldest of them came.
    since: i64,
    fetching: HashSet<Key>,
    failed: Option<Key>,
    /// Barry has said his piece, and the map is being used.
    pub quiet: bool,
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
    pub fn new() -> Map {
        Map {
            camera: Camera::new(world(0.0, 30.0)),
            layer: Layer::default(),
            time: None,
            picture: Pixels::new(),
            painted: None,
            painting: false,
            towns: Vec::new(),
            fields: HashMap::new(),
            since: 0,
            fetching: HashSet::new(),
            failed: None,
            quiet: false,
            pinching: false,
            travel: [0.0; 2],
            region: RetainedRegion::new(),
            thumb: Live::new([0.0; 2]),
            sliding: false,
        }
    }

    /// What should be on screen.
    fn key(&self, now: i64) -> Key {
        let times = self.layer.times(now);
        let picked = self.time.filter(|time| times.contains(time));
        (self.layer, picked.unwrap_or_else(|| self.layer.latest(now)))
    }

    /// Whether the picture on screen is of what it should be.
    fn is_current(&self, now: i64) -> bool {
        self.painted.as_ref().is_some_and(|painted| painted.weather == Some(self.key(now)))
    }

    /// What can be: that, or another time of the same layer until it is here.
    fn at_hand(&self, now: i64) -> Option<Key> {
        let key = self.key(now);
        let last = self.painted.as_ref().and_then(|painted| painted.weather);
        [Some(key), last.filter(|last| last.0 == key.0)].into_iter().flatten().find(|key| self.fields.contains_key(key))
    }

    /// The picture to paint next, if the one on screen will not do any longer.
    fn next_canvas(&self, now: i64) -> Option<Canvas> {
        let camera = &self.camera;
        if self.painting || camera.size[0] < 1.0 {
            return None;
        }
        let size = [camera.size[0] * ROOM[0], camera.size[1] * ROOM[1]].map(|v| (v / 2.0).round() * 2.0);
        let wanted = Canvas { view: camera.view, size, scale: SCALE };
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
            moved < f64::from((size[i] - camera.size[i]) / 2.0) * 0.5
        });
        if canvas.size != size || !is_sharp || !is_near {
            Some(wanted)
        } else {
            // The same land with other weather.
            (painted.weather != self.at_hand(now)).then_some(canvas)
        }
    }

    /// Paints in the background, or right here without a handle. True if that changed the page.
    fn paint(&mut self, now: i64, handle: Option<&AppHandle<State>>) -> bool {
        let Some(canvas) = self.next_canvas(now) else { return false };
        let ground = self.painted.as_ref().map(|painted| painted.ground.clone()).filter(|g| g.canvas == canvas);
        let weather = self.at_hand(now);
        let field = weather.and_then(|key| Some((key.0, self.fields.get(&key)?.clone())));
        let work = move || {
            let ground = ground.unwrap_or_else(|| Arc::new(Ground::new(canvas)));
            let picture = ground.paint(field.as_ref().map(|(layer, field)| (*layer, field.as_ref())));
            (Painted { ground, weather }, picture)
        };
        self.painting = true;
        if let Some(handle) = handle.cloned() {
            let _ = rune::task::spawn("map", move || {
                let (painted, picture) = work();
                handle.update(move |s: &mut State, tx| {
                    s.map.hang(painted, picture);
                    s.tend_map();
                    tx.instant();
                    tx.retained_only(s.map.region.token());
                });
            });
        } else {
            let (painted, picture) = work();
            self.hang(painted, picture);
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
        self.painted = Some(painted);
        self.camera.rebase(canvas.view);
        self.towns = named(&self.camera, canvas);
    }

    fn keep(&mut self, key: Key, field: Field, now: i64) {
        self.fields.insert(key, Arc::new(field));
        let wanted = self.key(now);
        // Another layer goes first, then the time furthest away.
        let far = |key: &&Key| (key.0 != wanted.0, (key.1 - wanted.1).abs());
        if self.fields.len() > KEPT
            && let Some(far) = self.fields.keys().max_by_key(far).copied()
        {
            self.fields.remove(&far);
        }
    }

    /// What to download next: what should be on screen, then the times that follow.
    fn missing(&self, now: i64) -> Option<Key> {
        let (layer, time) = self.key(now);
        let here = |time: &i64| self.fields.contains_key(&(layer, *time));
        let mut next = layer.times(now).into_iter().filter(|&t| t >= time).take(3);
        let missing = next.find(|time| !here(time)).map(|time| (layer, time))?;
        let is_busy = self.fetching.contains(&missing) || self.failed == Some(missing);
        // One at a time for later, and two when someone waits.
        let most = if missing.1 == time { 2 } else { 1 };
        (!is_busy && self.fetching.len() < most).then_some(missing)
    }
}

/// The towns that get a name: the largest first, and none where there is one already.
fn named(camera: &Camera, canvas: Canvas) -> Vec<&'static Town> {
    let mut taken: Vec<[f32; 2]> = Vec::new();
    let edge = std::array::from_fn::<f32, 2, _>(|i| (canvas.size[i] - camera.size[i]) / 2.0);
    let most = (canvas.view.zoom / 256.0).log2() as u8 + 2;
    let free = |town: &&&Town| {
        let [x, y] = camera.place(town.at);
        let is_near =
            (-edge[0]..camera.size[0] + edge[0]).contains(&x) && (-edge[1]..camera.size[1] + edge[1]).contains(&y);
        let is_free = is_near && taken.iter().all(|[a, b]| (x - a).abs() > 96.0 || (y - b).abs() > 44.0);
        if is_free {
            taken.push([x, y]);
        }
        is_free
    };
    towns()
        .iter()
        .filter(|town| town.rank <= most)
        .filter({
            let mut free = free;
            move |town| free(&town)
        })
        .collect()
}

impl State {
    pub fn toggle_map(&mut self) {
        if self.pages.last() == Some(&Page::Map) {
            self.pages.pop();
            return;
        }
        self.open(Page::Map);
        if self.now - self.map.since > STALE {
            self.map.fields.clear();
            self.map.since = self.now;
        }
        (self.map.quiet, self.map.failed, self.map.time) = (self.is_serious(), None, None);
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
            let zoom = Camera::new(center).view.zoom;
            self.map.camera.jump(View { center, zoom });
        }
    }

    /// Starts whatever the map needs: a download, another picture, or both. Call it after any
    /// change to the map. True if the page has changed already.
    pub fn tend_map(&mut self) -> bool {
        if !self.pages.contains(&Page::Map) {
            return false;
        }
        let now = self.now;
        while let (Some(handle), Some(key)) = (self.handle(), self.map.missing(now)) {
            self.map.fetching.insert(key);
            let _ = rune::task::spawn("map layer", move || {
                let field = key.0.fetch(key.1, now);
                handle.update(move |s: &mut State, tx| {
                    s.map_fetched(key, field);
                    tx.retained_only(s.map.region.token());
                });
            });
        }
        let handle = self.handle();
        self.map.paint(now, handle.as_ref())
    }

    /// Opens the map with this weather on it for every time. Used for screenshots.
    #[cfg(debug_assertions)]
    pub fn show_map(&mut self, layer: Layer, field: Field) {
        self.map.layer = layer;
        let field = Arc::new(field);
        self.map.since = self.now;
        self.map.fields = layer.times(self.now).into_iter().map(|time| ((layer, time), field.clone())).collect();
        self.toggle_map();
    }

    fn map_fetched(&mut self, key: Key, field: Result<Field, Error>) {
        self.map.fetching.remove(&key);
        match field {
            Ok(field) => self.map.keep(key, field, self.now),
            Err(_) => self.map.failed = Some(key),
        }
        self.tend_map();
    }

    /// Asks again for what did not come.
    pub fn retry_map(&mut self) {
        self.map.failed = None;
        self.tend_map();
    }

    fn pick_layer(&mut self, layer: Layer) {
        if self.map.layer != layer {
            self.map.layer = layer;
            (self.map.failed, self.map.quiet) = (None, self.is_serious());
            self.rewrite_hand();
            self.tend_map();
        }
    }

    /// Moves the map on by itself. Runs at the start of every frame.
    /// True if the page has to be built again.
    pub fn move_map(&mut self, clock: f64, tx: &mut Tx) -> bool {
        if !self.map.camera.is_moving() {
            return false;
        }
        self.map.camera.advance(clock);
        tx.wake_at(clock);
        self.tend_map()
    }

    /// Something moved the map, and nothing but that has changed.
    fn moved_map(&mut self, tx: &mut Tx) {
        let changed = self.tend_map();
        // Barry gets out of the way, which does change the page.
        if self.map.quiet && !changed {
            tx.live_only();
        } else {
            tx.retained_only(self.map.region.token());
        }
        self.map.quiet = true;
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
        let times = self.map.layer.times(self.now);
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
            self.map.time = Some(time).filter(|&time| time != self.map.layer.latest(self.now));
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
    let top = safe[0] + 10.0;
    let bottom = super::bar::reach(safe[2]) + 14.0;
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
    let mut page = el().key("map").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(SEA.into()).child(surface);
    if !s.map.quiet {
        let words = lines::MAP[s.map.layer as usize][s.level() as usize];
        // The same words until he writes again.
        let words = words[s.writing as usize % words.len()];
        // Darker behind the words, so they read on every weather.
        let shade =
            el().absolute(0.0, 0.0).size(width, top + REMARK[1] + 60.0).gradient(SEA.alpha(0.9), SEA.alpha(0.0));
        let remark = s.hand().remark(words, [width - 140.0, REMARK[1] - 62.0], 1.2, YELLOW.into());
        page = page
            .child(el().key("shade").inert().child(shade))
            .child(el().key("remark").inert().absolute(20.0, top + 62.0).child(remark));
    }
    page.child(layers(s).absolute(14.0, top))
        .child(scale(s, height - top - 64.0 - bottom).pin(None, Some(top + 64.0), Some(10.0), None))
        .child(notes(s).pin(Some(16.0), None, None, Some(bottom)))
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
    let is_clear = |town: &&&Town| {
        let [x, y] = map.camera.place(town.at);
        let beside_city = city.is_some_and(|city| {
            let [a, b] = map.camera.place(city);
            (x - a).abs() < 70.0 && (y - b).abs() < 20.0
        });
        let under_words = !map.quiet && x < REMARK[0] && y < REMARK[1] + 20.0;
        !beside_city && !under_words
    };
    let weather = painted.weather.and_then(|key| Some((key.0, map.fields.get(&key)?)));
    let number = |at: [f64; 2]| {
        let (layer, field) = weather?;
        let number = paint::number(layer, field, at)?;
        Some(if layer == Layer::Wind { s.units().wind(number) } else { s.units().temp(number) })
    };
    // A shadow the colour of the sea, which reads on every weather.
    let shaded = |words: &str, size: f32, weight: f32| {
        let words = |color: rune::Color| print(words, size, weight, color);
        el().child(words(SEA.alpha(0.85)).absolute(0.6, 0.9)).child(words(WHITE.into()))
    };
    let names = map.towns.iter().filter(is_clear).map(|town| {
        let name = row()
            .absolute(7.0, -9.0)
            .gap(4.0)
            .child(shaded(town.name, 13.0, 600.0))
            .children(number(town.at).map(|number| shaded(&number, 13.0, 850.0)));
        pin(town.at)
            .key(format!("town {}", town.name))
            .child(dot(6.0, SEA.alpha(0.5)))
            .child(dot(4.0, WHITE.into()))
            .child(name)
    });
    let city = city.map(|at| {
        pin(at)
            .key("city")
            .child(dot(26.0, WHITE.alpha(0.28)))
            .child(dot(14.0, WHITE.into()))
            .child(dot(8.0, SEA.into()))
            .children(number(at).map(|number| shaded(&number, 20.0, 850.0).absolute(17.0, -13.0)))
    });
    world.child(picture).children(names).children(city)
}

/// Chooses the layer.
fn layers(s: &State) -> El {
    let chips = Layer::ALL.map(|layer| {
        let picked = layer == s.map.layer;
        let (fill, ink) = if picked { (WHITE.alpha(1.0), PANEL) } else { (WHITE.alpha(0.0), WHITE) };
        el().h(40.0)
            .px(14.0)
            .center()
            .radius(20.0)
            .fill(fill)
            .role("radio")
            .label(layer.name())
            .checked(picked)
            .press_scale(0.95)
            .pick(move |s, _| s.pick_layer(layer))
            .child(print(layer.name(), 15.0, 650.0, ink))
    });
    row().key("layers").px(4.0).py(4.0).gap(2.0).radius(24.0).fill(PANEL.into()).children(chips)
}

/// The time, running down as it does in the forecast.
fn scale(s: &State, height: f32) -> El {
    let map = &s.map;
    let times = map.layer.times(s.now);
    let (_, picked) = map.key(s.now);
    let hour = s.now.div_euclid(HOUR) * HOUR;
    let zone = s.place().map(|place| place.zone());
    let y = |i: usize| PAD + i as f32 / (times.len() - 1) as f32 * (height - 2.0 * PAD);

    let mut marks = Shape::new();
    let mut names = Vec::new();
    let mut day = zone.as_ref().map_or(0, |zone| zone.midnight(s.now));
    for (i, &time) in times.iter().enumerate() {
        let midnight = zone.as_ref().map_or(0, |zone| zone.midnight(time));
        let name = if time == hour {
            Some("Now")
        } else if midnight > day {
            zone.as_ref().map(|zone| &zone.weekday(time)[..3])
        } else {
            None
        };
        day = day.max(midnight);
        let (long, strength) = if name.is_some() { (12.0, 0.75) } else { (6.0, 0.4) };
        marks = marks.line([46.0 - long, y(i)], [46.0, y(i)], 1.5, LineCap::Round, WHITE.alpha(strength));
        // Late in the evening tomorrow is too close to now.
        if let Some(name) = name.filter(|_| names.last().is_none_or(|&(_, last)| y(i) - last > 15.0)) {
            names.push((name, y(i)));
        }
    }
    let i = times.iter().position(|&time| time == picked).unwrap_or(0);
    if !map.sliding {
        map.thumb.set([0.0, y(i)]);
    }
    let says = zone.as_ref().map_or(String::new(), |zone| {
        let clock = s.units().clock(zone.hour(picked));
        match picked {
            _ if picked == hour => "Now".into(),
            _ if zone.midnight(picked) == zone.midnight(s.now) => clock,
            _ => format!("{} {clock}", &zone.weekday(picked)[..3]),
        }
    });
    // Not white yet while the picture is still of another time.
    let paper = if map.is_current(s.now) { WHITE } else { PANEL.mix(WHITE, 0.55) };
    let label = row()
        .pin(None, Some(-14.0), Some(32.0), None)
        .h(28.0)
        .px(11.0)
        .items_center()
        .radius(14.0)
        .fill(paper.into())
        .shadow(2.0, 8.0, rgb(0).alpha(0.3))
        .child(print(&says, 15.0, 750.0, PANEL));
    let thumb = el()
        .key("time")
        .absolute(0.0, 0.0)
        .size(52.0, 0.0)
        .live_offset(map.thumb.smooth(GLIDE))
        .child(el().absolute(28.0, -12.0).size(24.0, 24.0).radius(12.0).fill(WHITE.into()).shadow(
            2.0,
            8.0,
            rgb(0).alpha(0.3),
        ))
        .child(label);
    // The label of the picked time would cover part of a name.
    let names = names
        .into_iter()
        .filter(|&(_, at)| (at - y(i)).abs() > 18.0)
        .map(|(name, y)| print(name, 12.0, 600.0, WHITE.alpha(0.85)).absolute(8.0, y - 8.0));
    el().key("times")
        .size(56.0, height)
        .role("slider")
        .label(format!("Time: {says}"))
        .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| s.slide_time(drag, tx))
        .child(el().absolute(0.0, 0.0).size(56.0, height).radius(22.0).fill(PANEL.into()))
        .child(canvas(marks).absolute(0.0, 0.0).size(56.0, height))
        .children(names)
        .child(thumb)
}

/// What the colours mean, where the weather comes from, and the way back to the city.
fn notes(s: &State) -> El {
    let map = &s.map;
    let key = map.key(s.now);
    let note = if map.is_current(s.now) {
        let is_seen = key.0.is_seen(key.1, s.now);
        print(if is_seen { "Seen from space, NOAA" } else { "Forecast, NOAA" }, 12.5, 500.0, WHITE.alpha(0.85))
    } else if map.failed == Some(key) {
        el().w_full()
            .h(44.0)
            .center()
            .radius(22.0)
            .fill(WHITE.alpha(0.14))
            .role("button")
            .press_scale(0.96)
            .tap(|s, _| s.retry_map())
            .child(print("No answer. Try again", 14.0, 650.0, WHITE))
    } else {
        print("Loading", 12.5, 500.0, WHITE.alpha(0.85))
    };
    let is_away = s.city().filter(|_| map.painted.is_some()).is_some_and(|city| {
        let ([x, y], [width, height]) = (map.camera.place(city), map.camera.size);
        (x - width / 2.0).abs() > width / 4.0 || (y - height / 2.0).abs() > height / 4.0
    });
    let back = is_away.then(|| {
        el().key("back to the city")
            .size(48.0, 48.0)
            .radius(24.0)
            .center()
            .fill(PANEL.into())
            .role("button")
            .label("Back to your city")
            .press_scale(0.9)
            .tap(|s, tx| {
                if let Some(center) = s.city() {
                    s.map.camera.approach(View { center, ..s.map.camera.view }, tx.clock());
                    tx.wake_at(tx.clock());
                }
            })
            .child(Icon::Pin.draw(24.0, WHITE))
    });
    let panel = col().gap(6.0).px(13.0).py(11.0).radius(18.0).fill(PANEL.into());
    col().key("notes").gap(8.0).children(back).child(panel.child(legend(map.layer, s.units())).child(note))
}

fn legend(layer: Layer, units: Units) -> El {
    const WIDE: f32 = 144.0;
    const PARTS: usize = 44;
    let (range, names) = match layer {
        Layer::Rain => ([0.15, 1.0], ["Light".into(), "Heavy".into()]),
        Layer::Clouds => ([0.1, 1.0], ["Thin".into(), "Thick".into()]),
        Layer::Temperature => ([-20.0, 45.0].map(paint::heat_part), [units.temp(-20.0), units.temp(45.0)]),
        Layer::Wind => {
            ([0.0, 120.0].map(paint::wind_part), ["0".into(), format!("{} {}", units.wind(120.0), units.wind_unit())])
        }
    };
    let colors = paint::legend(layer);
    let bar = (0..PARTS).fold(Shape::new(), |shape, i| {
        let part = |i: usize| i as f32 / PARTS as f32;
        let color = colors(range[0] + (range[1] - range[0]) * part(i));
        // A little overlap leaves no gaps.
        shape.line([part(i) * WIDE, 3.0], [(part(i + 1) * WIDE + 0.5).min(WIDE), 3.0], 6.0, LineCap::Butt, color.into())
    });
    let [least, most] = names.map(|name: String| print(name, 12.5, 600.0, WHITE));
    col()
        .w(WIDE)
        .gap(3.0)
        .child(el().size(WIDE, 6.0).clip_rounded(3.0).child(canvas(bar).size(WIDE, 6.0)))
        .child(row().w_full().justify_between().child(least).child(most))
}
