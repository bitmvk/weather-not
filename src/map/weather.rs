//! The weather on the map, as `tools/weather.py` publishes it: a list of times for every kind, and
//! for each time a pyramid of small pictures. Only the pieces under the screen are downloaded, at
//! the level of detail that the zoom asks for.

use super::paint::Canvas;
#[cfg(debug_assertions)]
use super::storms;
use super::{Field, Kind, Storm};
use crate::net::{self, Error};
use crate::weather::HOUR;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::sync::{Arc, Mutex};

const SERVER: &str = "https://bitmvk.github.io/weather-not/v1";
/// Values along each side of a piece.
const SIDE: usize = 450;
/// Degrees between two values of level 0. Every level after it halves them.
const COARSEST: f64 = 0.4;
/// Pieces kept in memory, in bytes. They stay packed, so this is a few hundred of them.
const KEPT: usize = 48 << 20;

/// Whose weather it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    Noaa,
    #[default]
    Ecmwf,
    /// The German weather service.
    Dwd,
    /// A mix of the last two, where one takes over from the other.
    Both,
}

/// One time of a kind of weather.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Frame {
    pub time: i64,
    path: Arc<str>,
    /// Its finest level.
    level: u8,
    /// Satellites saw it. Otherwise it is a forecast.
    pub seen: bool,
    #[serde(default)]
    pub by: By,
}

/// The list as it comes. Newer kinds of weather are under `more`, for the sake of older apps.
#[derive(Deserialize)]
struct Listed {
    layers: HashMap<String, Vec<Frame>>,
    #[serde(default)]
    more: HashMap<String, Vec<Frame>>,
    #[serde(default)]
    storms: Vec<Storm>,
}

/// Everything there is, each kind in order of time.
#[derive(Default, Deserialize)]
#[serde(from = "Listed")]
pub struct Index {
    frames: HashMap<Kind, Vec<Frame>>,
    pub storms: Vec<Storm>,
}

impl From<Listed> for Index {
    fn from(mut listed: Listed) -> Index {
        // What this app does not know yet is left out.
        let mut take = |kind: Kind| {
            let name = kind.listed_as();
            Some((kind, listed.layers.remove(name).or_else(|| listed.more.remove(name))?))
        };
        Index { frames: Kind::SENT.into_iter().filter_map(&mut take).collect(), storms: listed.storms }
    }
}

impl Index {
    /// Downloads the newest list. Blocks, so call it from a background task.
    pub fn fetch() -> Result<Index, Error> {
        Ok(net::get::<Index>(&format!("{SERVER}/index.json"))?.body)
    }

    fn frames(&self, kind: Kind) -> &[Frame] {
        self.frames.get(&kind.made_of()[0]).map_or(&[], Vec::as_slice)
    }

    /// The last time that satellites saw.
    pub fn last_seen(&self, kind: Kind) -> Option<i64> {
        self.frames(kind).iter().rev().find(|frame| frame.seen).map(|frame| frame.time)
    }

    /// The frames to show: all that was seen, and the forecast from there on.
    fn usable(&self, kind: Kind) -> impl DoubleEndedIterator<Item = &Frame> {
        let last_seen = self.last_seen(kind).unwrap_or(i64::MIN);
        self.frames(kind).iter().filter(move |frame| frame.seen || frame.time > last_seen)
    }

    /// The first and the last time there is.
    pub fn reach(&self, kind: Kind, now: i64) -> [i64; 2] {
        let hour = now.div_euclid(HOUR) * HOUR;
        [self.usable(kind).next(), self.usable(kind).next_back()].map(|end| end.map_or(hour, |frame| frame.time))
    }

    /// The time to stop at, near another. Rain and clouds move on between two frames, so a mix of
    /// both would show them twice. The others are good for every hour.
    pub fn stop(&self, kind: Kind, time: i64) -> i64 {
        let time = match kind {
            Kind::Rain | Kind::Clouds => {
                let near = self.usable(kind).min_by_key(|frame| (frame.time - time).abs());
                near.map_or(time, |frame| frame.time)
            }
            _ => (time + HOUR / 2).div_euclid(HOUR) * HOUR,
        };
        let [first, last] = self.reach(kind, time);
        time.clamp(first, last)
    }

    /// The frames that follow a time.
    pub fn after(&self, kind: Kind, time: i64) -> impl Iterator<Item = &Frame> {
        self.usable(kind).filter(move |frame| frame.time > time)
    }

    /// The time to start with, which is as close to now as it gets.
    pub fn latest(&self, kind: Kind, now: i64) -> i64 {
        self.last_seen(kind).unwrap_or(now.div_euclid(HOUR) * HOUR)
    }

    /// The same for all that it is made of.
    pub fn sources(&self, kind: Kind, time: i64) -> Vec<(&Frame, f32)> {
        kind.made_of().iter().flat_map(|&part| self.around(part, time)).collect()
    }

    /// Whose weather is shown at a time.
    pub fn source(&self, kind: Kind, time: i64) -> Option<By> {
        let around = self.around(kind, time);
        let mut by = around.iter().map(|(frame, _)| frame.by);
        let first = by.next()?;
        Some(match by.next() {
            Some(next) if next != first && first != By::Noaa => By::Both,
            _ => first,
        })
    }

    /// The frames a time lies between, and how much each counts. One, if it is right on it.
    pub fn around(&self, kind: Kind, time: i64) -> Vec<(&Frame, f32)> {
        let before = self.usable(kind).rfind(|frame| frame.time <= time);
        let after = self.usable(kind).find(|frame| frame.time > time);
        match (before, after) {
            (Some(a), Some(b)) if a.time < time => {
                let part = (time - a.time) as f32 / (b.time - a.time) as f32;
                vec![(a, 1.0 - part), (b, part)]
            }
            (Some(only), _) | (None, Some(only)) => vec![(only, 1.0)],
            (None, None) => Vec::new(),
        }
    }

    #[cfg(debug_assertions)]
    pub fn sample(now: i64) -> Index {
        let hour = now.div_euclid(HOUR) * HOUR;
        let frame = |name: &str, time: i64, seen: bool| Frame {
            time,
            path: format!("{name}/{seen}-{time}").into(),
            level: 0,
            seen,
            by: if seen { By::Noaa } else { By::Ecmwf },
        };
        let frames = |kind: Kind| {
            let is_seen = matches!(kind, Kind::Rain | Kind::Clouds);
            let past = (-168..-3).map(|k| frame(kind.listed_as(), hour + k * HOUR, is_seen));
            let recent = (0..18).map(|k| frame(kind.listed_as(), hour - (17 - k) * 600, true));
            let seen = past.chain(recent.filter(|_| kind == Kind::Rain));
            let first = now.div_euclid(3 * HOUR) * 3 * HOUR;
            let ahead = (0..41).map(|k| frame(kind.listed_as(), first + k * 3 * HOUR, false));
            (kind, seen.chain(ahead).collect())
        };
        Index { frames: Kind::SENT.map(frames).into(), storms: storms::sample(hour) }
    }
}

/// The pieces that cover a part of the world, all of one level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Window {
    level: u8,
    /// Its first piece. The column may lie past the edge of the world, which starts again there.
    left: i32,
    top: i32,
    across: i32,
    down: i32,
}

impl Window {
    /// Covers the edges given (west, north, east and south) with one value for about every
    /// `detail` degrees, as far as there are such levels.
    fn covering([west, north, east, south]: [f64; 4], detail: f64, deepest: u8) -> Window {
        let level = (COARSEST / detail).log2().ceil().clamp(0.0, f64::from(deepest)) as u8;
        let cell = COARSEST / f64::from(1 << level);
        let (span, rows) = (cell * SIDE as f64, 1 << level);
        // Values blend with their neighbours.
        let room = 2.0 * cell;
        let piece = |degrees: f64| (degrees / span).floor() as i32;
        let (mut left, mut across) = (piece(west + 180.0 - room), 0);
        across += piece(east + 180.0 + room) - left + 1;
        if across >= 2 * rows {
            (left, across) = (0, 2 * rows);
        }
        let top = piece(90.0 - north - room).clamp(0, rows - 1);
        let down = piece(90.0 - south + room).clamp(0, rows - 1) - top + 1;
        Window { level, left, top, across, down }
    }

    fn cell(&self) -> f64 {
        COARSEST / f64::from(1 << self.level)
    }

    fn pieces(self, path: &Arc<str>) -> impl Iterator<Item = PieceId> {
        let across = 2 << self.level;
        (0..self.down).flat_map(move |y| (0..self.across).map(move |x| (x, y))).map(move |(x, y)| PieceId {
            path: path.clone(),
            level: self.level,
            x: (self.left + x).rem_euclid(across) as u16,
            y: (self.top + y) as u16,
        })
    }
}

/// The whole world at the coarsest level, which stands in while finer pieces are on their way.
const WORLD: Window = Window { level: 0, left: 0, top: 0, across: 2, down: 1 };

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PieceId {
    path: Arc<str>,
    level: u8,
    x: u16,
    y: u16,
}

/// The pieces that are here, still packed.
#[derive(Default)]
pub struct Pieces {
    here: HashMap<PieceId, Arc<[u8]>>,
    size: usize,
}

impl Pieces {
    pub fn insert(&mut self, id: PieceId, piece: Arc<[u8]>) {
        if self.size > KEPT {
            self.clear();
        }
        self.size += piece.len();
        self.here.insert(id, piece);
    }

    pub fn clear(&mut self) {
        *self = Pieces::default();
    }

    /// Lets go of what is not on the list any more.
    pub fn keep_listed(&mut self, index: &Index) {
        let listed: HashSet<&Arc<str>> = index.frames.values().flatten().map(|frame| &frame.path).collect();
        self.here.retain(|id, _| listed.contains(&id.path));
        self.size = self.here.values().map(|piece| piece.len()).sum();
    }

    /// What a frame still lacks for a canvas. With `spare` also the world around it, to have
    /// something to show when the map moves.
    pub fn missing(&self, frame: &Frame, canvas: &Canvas, spare: bool) -> Vec<PieceId> {
        let mut wanted: Vec<PieceId> = frame.window(canvas).pieces(&frame.path).collect();
        if spare {
            wanted.extend(WORLD.pieces(&frame.path));
            wanted.sort_by_key(|id| (std::cmp::Reverse(id.level), id.x, id.y));
            wanted.dedup();
        }
        wanted.retain(|id| !self.here.contains_key(id));
        wanted
    }

    /// What there is of a frame, if that covers the canvas at all.
    fn part(&self, frame: &Frame, canvas: &Canvas) -> Option<Part> {
        let find =
            |window: Window| window.pieces(&frame.path).map(|id| self.here.get(&id).cloned()).collect::<Vec<_>>();
        let window = frame.window(canvas);
        let (pieces, world) = (find(window), find(WORLD));
        let is_whole = pieces.iter().all(Option::is_some);
        (is_whole || world.iter().all(Option::is_some)).then(|| Part {
            path: frame.path.clone(),
            window,
            pieces,
            world,
        })
    }

    /// How many pieces of a moment are here, or none if that does not cover the canvas.
    pub fn count(&self, frames: &[(&Frame, f32)], canvas: &Canvas) -> Option<usize> {
        let parts = self.gather(frames, canvas)?;
        Some(parts.iter().flat_map(|(part, _)| part.pieces.iter().flatten()).count())
    }

    /// Made-up weather for every time of a list: waves of it around the world.
    #[cfg(debug_assertions)]
    pub fn sample(index: &Index) -> Pieces {
        let wave = |column: usize, y: usize, phase: f32| {
            let (x, y) = (column as f32 * 2.4, y as f32 * 2.8);
            0.5 + 0.25 * ((x + y).to_radians() + phase).sin() + 0.25 * ((2.0 * x - y).to_radians()).cos()
        };
        let mut pieces = Pieces::default();
        for (kind, frames) in &index.frames {
            let phases: &[f32] = if *kind == Kind::Wind { &[0.0, 1.5] } else { &[0.0] };
            for x in 0..2 {
                let rows = phases.iter().flat_map(|&phase| (0..SIDE).map(move |y| (y, phase)));
                let pixels: Vec<u8> = rows
                    .flat_map(|(y, phase)| {
                        // The sample's waves start at Greenwich.
                        (0..SIDE).map(move |i| (wave(i + (1 - x) * SIDE, y, phase) * 255.0) as u8)
                    })
                    .collect();
                let mut file = Vec::new();
                let (width, height) = (SIDE as u32, (SIDE * phases.len()) as u32);
                let packed =
                    image_webp::WebPEncoder::new(&mut file).encode(&pixels, width, height, image_webp::ColorType::L8);
                packed.expect("a small picture");
                let file: Arc<[u8]> = file.into();
                for frame in frames {
                    // They share one file, so they take no more room than that.
                    pieces.here.insert(PieceId { path: frame.path.clone(), level: 0, x: x as u16, y: 0 }, file.clone());
                }
            }
        }
        pieces
    }

    /// The parts of a moment, or none if any of its frames is not here.
    pub fn gather(&self, frames: &[(&Frame, f32)], canvas: &Canvas) -> Option<Vec<(Part, f32)>> {
        let parts: Option<Vec<_>> =
            frames.iter().map(|(frame, weight)| Some((self.part(frame, canvas)?, *weight))).collect();
        parts.filter(|parts| !parts.is_empty())
    }
}

impl Frame {
    fn window(&self, canvas: &Canvas) -> Window {
        // A value for every point and a half. Values blend, so more would not show.
        Window::covering(canvas.degrees_around(), 1.5 * 360.0 / canvas.view.zoom, self.level)
    }
}

/// A piece as it came, still packed.
pub type Packed = (PieceId, Arc<[u8]>);

/// Downloads pieces, a few at once. Whatever comes counts, even if others fail.
pub fn fetch_pieces(ids: Vec<PieceId>) -> (Vec<Packed>, Option<Error>) {
    let fetch = |id: &PieceId| net::file(&format!("{SERVER}/{}/{}-{}-{}.webp", id.path, id.level, id.x, id.y));
    let lanes: Vec<Vec<PieceId>> = (0..6)
        .map(|lane| ids.iter().skip(lane).step_by(6).cloned().collect())
        .filter(|l: &Vec<_>| !l.is_empty())
        .collect();
    let answers: Vec<_> = std::thread::scope(|scope| {
        let work = |lane: Vec<PieceId>| lane.into_iter().map(|id| (fetch(&id), id)).collect::<Vec<_>>();
        let lanes: Vec<_> = lanes.into_iter().map(|lane| scope.spawn(move || work(lane))).collect();
        lanes.into_iter().flat_map(|lane| lane.join().unwrap_or_default()).collect()
    });
    let (mut pieces, mut failed) = (Vec::new(), None);
    for (answer, id) in answers {
        match answer {
            Ok(piece) => pieces.push((id, piece.into())),
            Err(error) => failed = Some(error),
        }
    }
    (pieces, failed)
}

/// What is here of a frame, still packed.
pub struct Part {
    path: Arc<str>,
    window: Window,
    pieces: Vec<Option<Arc<[u8]>>>,
    /// The two pieces of the whole world, used where others are missing.
    world: Vec<Option<Arc<[u8]>>>,
}

impl Part {
    fn unpack(&self) -> Result<Field, Error> {
        let whole = self.world.iter().all(Option::is_some) && self.pieces.iter().any(Option::is_none);
        let world = if whole { Some(lay_out(WORLD, &self.world, None)?) } else { None };
        lay_out(self.window, &self.pieces, world.as_ref())
    }
}

/// Puts pieces next to each other, and blends the coarse world into the gaps.
fn lay_out(window: Window, pieces: &[Option<Arc<[u8]>>], world: Option<&Field>) -> Result<Field, Error> {
    let (width, height) = (window.across as usize * SIDE, window.down as usize * SIDE);
    let cell = window.cell();
    let west = -180.0 + f64::from(window.left) * cell * SIDE as f64;
    let north = 90.0 - f64::from(window.top) * cell * SIDE as f64;
    let mut planes: Vec<Vec<u8>> = Vec::new();
    for (i, piece) in pieces.iter().enumerate() {
        let (left, top) = (i % window.across as usize * SIDE, i / window.across as usize * SIDE);
        let values = match (piece, world) {
            (Some(piece), _) => unpack(piece)?,
            (None, Some(world)) => {
                let columns: Vec<_> =
                    (0..SIDE).map(|x| world.column((west + (left + x) as f64 * cell) as f32)).collect();
                let rows: Vec<_> = (0..SIDE).map(|y| world.row((north - (top + y) as f64 * cell) as f32)).collect();
                let cells = |plane: usize| {
                    let (columns, rows) = (&columns, &rows);
                    rows.iter().flat_map(move |row| {
                        columns.iter().map(move |column| (world.at(plane, column, row) * 255.0) as u8)
                    })
                };
                (0..world.planes.len()).flat_map(cells).collect()
            }
            (None, None) => continue,
        };
        planes.resize_with(values.len() / (SIDE * SIDE), || vec![0; width * height]);
        for (plane, values) in planes.iter_mut().zip(values.as_chunks::<{ SIDE * SIDE }>().0) {
            for (y, row) in values.as_chunks::<SIDE>().0.iter().enumerate() {
                plane[(top + y) * width + left..][..SIDE].copy_from_slice(row);
            }
        }
    }
    if planes.is_empty() {
        return Err(Error::Bad("No weather to lay out".into()));
    }
    Ok(Field { width, height, west: west as f32, north: north as f32, step: cell as f32, planes })
}

/// The values of a picture, one plane after the other.
fn unpack(piece: &[u8]) -> Result<Vec<u8>, Error> {
    let bad = |error: image_webp::DecodingError| Error::Bad(error.to_string());
    let mut picture = image_webp::WebPDecoder::new(Cursor::new(piece)).map_err(bad)?;
    let (width, height) = picture.dimensions();
    if width as usize != SIDE || !matches!(height as usize / SIDE, 1 | 2) || !(height as usize).is_multiple_of(SIDE) {
        return Err(Error::Bad(format!("The weather has a new shape: {width} by {height}")));
    }
    let mut pixels = vec![0; picture.output_buffer_size().unwrap_or(0)];
    picture.read_image(&mut pixels).map_err(bad)?;
    let channels = pixels.len() / (width * height) as usize;
    Ok(pixels.into_iter().step_by(channels.max(1)).collect())
}

type Unpacked = (Arc<str>, Window, usize, Arc<Field>);

/// The fields unpacked last. While the map plays, each is painted several times.
#[derive(Clone, Default)]
pub struct Fields(Arc<Mutex<Vec<Unpacked>>>);

impl Fields {
    /// Unpacks a moment. This takes a while, so call it from a background task.
    pub fn unpack(&self, parts: &[(Part, f32)]) -> Result<Moment, Error> {
        let fields = parts.iter().map(|(part, weight)| {
            let here = part.pieces.iter().flatten().count();
            let is_same = |known: &Unpacked| known.0 == part.path && known.1 == part.window && known.2 == here;
            let known = self.0.lock().ok().and_then(|known| known.iter().find(|k| is_same(k)).map(|k| k.3.clone()));
            let field = match known {
                Some(field) => field,
                None => {
                    let field = Arc::new(part.unpack()?);
                    if let Ok(mut known) = self.0.lock() {
                        known.insert(0, (part.path.clone(), part.window, here, field.clone()));
                        known.truncate(12);
                    }
                    field
                }
            };
            Ok((field, *weight))
        });
        Ok(Moment(fields.collect::<Result<_, _>>()?))
    }
}

/// The weather at one time: a field, or two that count for a part each.
#[derive(Clone)]
pub struct Moment(pub Vec<(Arc<Field>, f32)>);

impl Moment {
    /// Values from 0 to 1 at a longitude and latitude, for as many planes as asked for and there are.
    pub fn at<const N: usize>(&self, lon: f32, lat: f32) -> [f32; N] {
        let mut sum = [0.0; N];
        for (field, weight) in &self.0 {
            let (column, row) = (field.column(lon), field.row(lat));
            for (plane, sum) in sum.iter_mut().enumerate().take(field.planes.len()) {
                *sum += field.at(plane, &column, &row) * weight;
            }
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 11:34 on a Tuesday, UTC.
    const NOW: i64 = 1_797_939_240;

    #[test]
    fn times_go_from_a_week_ago_to_the_forecast() {
        let index = Index::sample(NOW);
        let hour = NOW / HOUR * HOUR;
        for kind in Kind::SENT {
            let [first, last] = index.reach(kind, NOW);
            assert_eq!(first, hour - 168 * HOUR);
            assert!(last > NOW + 117 * HOUR);
        }
        assert_eq!((index.latest(Kind::Rain, NOW), index.latest(Kind::Wind, NOW)), (hour, hour));
        assert_eq!(Index::default().reach(Kind::Rain, NOW), [hour; 2]);
        // Rain stops where there is a picture, and wind on any hour.
        assert_eq!(index.stop(Kind::Rain, hour - 1300), hour - 1200);
        assert_eq!(index.stop(Kind::Rain, hour - 100 * HOUR + 1300), hour - 100 * HOUR);
        assert_eq!(index.stop(Kind::Wind, hour + 7 * HOUR - 1300), hour + 7 * HOUR);
        assert_eq!(index.stop(Kind::Wind, i64::MAX / 2), index.reach(Kind::Wind, NOW)[1]);
    }

    #[test]
    fn reads_what_it_knows() {
        let index: Index = serde_json::from_str(
            r#"{"made": 1, "layers": {"rain": [{"time": 0, "path": "a", "level": 2, "seen": true, "by": "noaa"}],
            "pollen": [{"time": 0, "path": "b", "level": 0, "seen": false}]},
            "more": {"humidity": [{"time": 0, "path": "c", "level": 1, "seen": false, "by": "ecmwf"}]},
            "storms": [{"id": "08P", "name": "Eight", "kind": "cyclone", "ahead": [],
            "seen": [{"time": 0, "lon": -147.0, "lat": -10.3, "wind": 18.0}]}]}"#,
        )
        .unwrap();
        assert_eq!((index.source(Kind::Rain, 0), index.source(Kind::Humidity, 0)), (Some(By::Noaa), Some(By::Ecmwf)));
        assert!(index.source(Kind::Clouds, 0).is_none() && index.storms.len() == 1);
        // Lists from before there were storms.
        assert!(serde_json::from_str::<Index>(r#"{"layers": {}}"#).unwrap().storms.is_empty());
    }

    #[test]
    fn a_time_lies_between_two_frames() {
        let index = Index::sample(NOW);
        let next = index.after(Kind::Wind, NOW).next().unwrap().time;
        let around = index.around(Kind::Wind, next + HOUR);
        assert_eq!((around[0].0.time, around[1].0.time), (next, next + 3 * HOUR));
        assert!((around[1].1 - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(index.around(Kind::Wind, next).len(), 1);
        // The forecast for before the last picture is not used.
        let seen = index.last_seen(Kind::Rain).unwrap();
        assert!(index.around(Kind::Rain, seen - 300).iter().all(|(frame, _)| frame.seen));
        assert!(index.around(Kind::Rain, i64::MAX).len() == 1 && Index::default().around(Kind::Rain, NOW).is_empty());
    }

    #[test]
    fn windows_cover_what_is_on_screen() {
        // Britain, at a level where a piece is 45 degrees wide: the zero meridian is an edge.
        let window = Window::covering([-12.0, 60.0, 4.0, 48.0], 0.1, 4);
        assert_eq!(window, Window { level: 2, left: 3, top: 0, across: 2, down: 1 });
        // Over the date line, where columns start again.
        let window = Window::covering([170.0, 10.0, 190.0, -10.0], 0.1, 2);
        let columns: Vec<u16> = window.pieces(&"x".into()).map(|id| id.x).collect();
        assert_eq!(columns, [7, 0, 7, 0]);
        // No level is finer than there is, and none is wider than the world.
        assert_eq!(Window::covering([-12.0, 60.0, 4.0, 48.0], 0.001, 1).level, 1);
        assert_eq!(Window::covering([-400.0, 90.0, 400.0, -90.0], 1.0, 4), WORLD);
    }

    fn piece(value: u8) -> Arc<[u8]> {
        let mut file = Vec::new();
        let pixels = vec![value; SIDE * SIDE];
        image_webp::WebPEncoder::new(&mut file)
            .encode(&pixels, SIDE as u32, SIDE as u32, image_webp::ColorType::L8)
            .unwrap();
        file.into()
    }

    #[test]
    fn gaps_show_the_coarse_world() {
        let window = Window { level: 1, left: 1, top: 0, across: 2, down: 1 };
        let part =
            Part { path: "x".into(), window, pieces: vec![Some(piece(200)), None], world: vec![Some(piece(90)); 2] };
        let field = part.unpack().unwrap();
        let at = |lon: f32| Moment(vec![(Arc::new(part.unpack().unwrap()), 1.0)]).at::<1>(lon, 40.0)[0] * 255.0;
        assert_eq!((field.width, field.west, field.step), (900, -90.0, 0.2));
        assert!((at(-45.0) - 200.0).abs() < 0.5 && (at(45.0) - 90.0).abs() < 1.5, "{} {}", at(-45.0), at(45.0));
    }
}
