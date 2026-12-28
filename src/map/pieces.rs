use super::field::{Field, Moment};
use super::weather::{Frame, Index, SERVER};
use super::webp;
use super::world::{Canvas, DegreesAround};
use crate::net::{self, Error};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

const SIDE: usize = 450;
const DEGREES_BETWEEN_VALUES_AT_LEVEL_0: f64 = 0.4;
const POINTS_BETWEEN_VALUES: f64 = 1.5;
const MOST_BYTES_KEPT: usize = 48 << 20;
const DOWNLOADS_AT_ONCE: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Window {
    level: u8,
    left: i32,
    top: i32,
    across: i32,
    down: i32,
}

const WHOLE_WORLD: Window = Window { level: 0, left: 0, top: 0, across: 2, down: 1 };

impl Window {
    fn of_frame(frame: &Frame, canvas: &Canvas) -> Window {
        let detail = POINTS_BETWEEN_VALUES * 360.0 / canvas.view.zoom;
        Window::covering(canvas.degrees_around(), detail, frame.finest_level)
    }

    fn covering(around: DegreesAround, degrees_between_values: f64, finest_level: u8) -> Window {
        let halvings = (DEGREES_BETWEEN_VALUES_AT_LEVEL_0 / degrees_between_values).log2().ceil();
        let level = halvings.clamp(0.0, f64::from(finest_level)) as u8;
        let step = DEGREES_BETWEEN_VALUES_AT_LEVEL_0 / f64::from(1 << level);
        let room_to_blend = 2.0 * step;
        let piece = |degrees: f64| (degrees / (step * SIDE as f64)).floor() as i32;
        let rows = 1 << level;
        let top = piece(90.0 - around.north - room_to_blend).clamp(0, rows - 1);
        let down = piece(90.0 - around.south + room_to_blend).clamp(0, rows - 1) - top + 1;
        let left = piece(around.west + 180.0 - room_to_blend);
        let across = piece(around.east + 180.0 + room_to_blend) - left + 1;
        let once_around = 2 * rows;
        if across >= once_around {
            Window { level, left: 0, top, across: once_around, down }
        } else {
            Window { level, left, top, across, down }
        }
    }

    fn step(self) -> f64 {
        DEGREES_BETWEEN_VALUES_AT_LEVEL_0 / f64::from(1 << self.level)
    }

    fn pieces(self, path: &Arc<str>) -> impl Iterator<Item = PieceId> {
        let once_around = 2 << self.level;
        (0..self.down).flat_map(move |y| (0..self.across).map(move |x| (x, y))).map(move |(x, y)| PieceId {
            path: path.clone(),
            level: self.level,
            x: (self.left + x).rem_euclid(once_around) as u16,
            y: (self.top + y) as u16,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PieceId {
    path: Arc<str>,
    level: u8,
    x: u16,
    y: u16,
}

#[derive(Default)]
pub struct Pieces {
    here: HashMap<PieceId, Arc<[u8]>>,
    bytes: usize,
    changes: usize,
}

impl Pieces {
    pub fn changes(&self) -> usize {
        self.changes
    }

    pub fn insert(&mut self, id: PieceId, piece: Arc<[u8]>) {
        if self.bytes > MOST_BYTES_KEPT {
            *self = Pieces { changes: self.changes, ..Pieces::default() };
        }
        self.bytes += piece.len();
        self.changes += 1;
        if let Some(replaced) = self.here.insert(id, piece) {
            self.bytes -= replaced.len();
        }
    }

    pub fn keep_listed(&mut self, index: &Index) {
        let listed: HashSet<&Arc<str>> = index.all_frames().map(|frame| &frame.path).collect();
        self.keep(|path| listed.contains(path));
    }

    pub fn forget(&mut self, unreadable: &Arc<str>) {
        self.keep(|path| path != unreadable);
    }

    fn keep(&mut self, is_kept: impl Fn(&Arc<str>) -> bool) {
        self.here.retain(|id, _| is_kept(&id.path));
        self.changes += 1;
        self.bytes = self.here.values().map(|piece| piece.len()).sum();
    }

    pub fn missing_on_screen(&self, frame: &Frame, canvas: &Canvas) -> Vec<PieceId> {
        let wanted = Window::of_frame(frame, canvas).pieces(&frame.path);
        wanted.filter(|id| !self.here.contains_key(id)).collect()
    }

    pub fn missing_with_the_world_around(&self, frame: &Frame, canvas: &Canvas) -> Vec<PieceId> {
        let mut missing = self.missing_on_screen(frame, canvas);
        missing.extend(WHOLE_WORLD.pieces(&frame.path).filter(|id| !self.here.contains_key(id)));
        missing.sort_by_key(|id| (Reverse(id.level), id.x, id.y));
        missing.dedup();
        missing
    }

    fn find(&self, window: Window, path: &Arc<str>) -> impl Iterator<Item = Option<&Arc<[u8]>>> {
        window.pieces(path).map(|id| self.here.get(&id))
    }

    fn count_if_covered(&self, frame: &Frame, canvas: &Canvas) -> Option<usize> {
        let window = Window::of_frame(frame, canvas);
        let count = self.find(window, &frame.path).flatten().count();
        let is_whole = count == (window.across * window.down) as usize;
        (is_whole || self.find(WHOLE_WORLD, &frame.path).all(|piece| piece.is_some())).then_some(count)
    }

    pub fn count_if_all_covered(&self, frames: &[(&Frame, f32)], canvas: &Canvas) -> Option<usize> {
        let counts = frames.iter().map(|(frame, _)| self.count_if_covered(frame, canvas));
        counts.sum::<Option<usize>>().filter(|_| !frames.is_empty())
    }

    pub fn gather(&self, frames: &[(&Frame, f32)], canvas: &Canvas) -> Option<PackedMoment> {
        self.count_if_all_covered(frames, canvas)?;
        let part = |&(frame, weight): &(&Frame, f32)| {
            let window = Window::of_frame(frame, canvas);
            let find = |window| self.find(window, &frame.path).map(|piece| piece.cloned()).collect();
            (Part { path: frame.path.clone(), window, pieces: find(window), world: find(WHOLE_WORLD) }, weight)
        };
        Some(PackedMoment(frames.iter().map(part).collect()))
    }

    pub fn sample(index: &Index) -> Pieces {
        let wave = |column: usize, y: usize, phase: f32| {
            let (x, y) = (column as f32 * 2.4, y as f32 * 2.8);
            0.5 + 0.25 * ((x + y).to_radians() + phase).sin() + 0.25 * ((2.0 * x - y).to_radians()).cos()
        };
        Pieces::filled(index, |column, y, phase| (wave(column, y, phase) * 255.0) as u8)
    }

    pub fn sample_without_any_weather(index: &Index) -> Pieces {
        Pieces::filled(index, |_, _, _| 0)
    }

    fn filled(index: &Index, value: impl Fn(usize, usize, f32) -> u8) -> Pieces {
        use super::Element;
        let mut pieces = Pieces::default();
        for element in Element::ALL {
            let phases = &[0.0, 1.5][..element.planes()];
            for x in 0..WHOLE_WORLD.across as usize {
                let columns_from_greenwich = (1 - x) * SIDE..(2 - x) * SIDE;
                let rows = phases.iter().flat_map(|&phase| (0..SIDE).map(move |y| (y, phase)));
                let pixels: Vec<u8> = rows
                    .flat_map(|(y, phase)| {
                        let value = &value;
                        columns_from_greenwich.clone().map(move |column| value(column, y, phase))
                    })
                    .collect();
                let shared_by_all_frames = webp::pack_gray(SIDE, SIDE * phases.len(), &pixels);
                for path in index.paths(element) {
                    let id = PieceId { path, level: 0, x: x as u16, y: 0 };
                    pieces.here.insert(id, shared_by_all_frames.clone());
                }
            }
        }
        pieces
    }
}

#[derive(Default)]
pub struct Fetched {
    pub pieces: Vec<(PieceId, Arc<[u8]>)>,
    pub failed: Option<Error>,
}

pub fn fetch_pieces(ids: &[PieceId]) -> Fetched {
    let fetch = |id: &PieceId| {
        let PieceId { path, level, x, y } = id;
        (id.clone(), net::file(&format!("{SERVER}/{path}/{level}-{x}-{y}.webp")))
    };
    let answers: Vec<_> = std::thread::scope(|scope| {
        let lanes: Vec<_> = (0..DOWNLOADS_AT_ONCE.min(ids.len()))
            .map(|lane| {
                let ids = ids.iter().skip(lane).step_by(DOWNLOADS_AT_ONCE);
                scope.spawn(move || ids.map(fetch).collect::<Vec<_>>())
            })
            .collect();
        lanes.into_iter().flat_map(|lane| lane.join().expect("a download does not panic")).collect()
    });
    let mut fetched = Fetched::default();
    for (id, answer) in answers {
        match answer {
            Ok(piece) => fetched.pieces.push((id, piece.into())),
            Err(error) => fetched.failed = Some(error),
        }
    }
    fetched
}

pub struct PackedMoment(Vec<(Part, f32)>);

struct Part {
    path: Arc<str>,
    window: Window,
    pieces: Vec<Option<Arc<[u8]>>>,
    world: Vec<Option<Arc<[u8]>>>,
}

impl Part {
    fn unpack(&self) -> Result<Field, Error> {
        let has_gaps = self.pieces.iter().any(Option::is_none);
        let world = has_gaps.then(|| lay_out(WHOLE_WORLD, &self.world, None)).transpose()?;
        lay_out(self.window, &self.pieces, world.as_ref())
    }
}

fn lay_out(window: Window, pieces: &[Option<Arc<[u8]>>], behind_gaps: Option<&Field>) -> Result<Field, Error> {
    let across = window.across as usize;
    let (width, height) = (across * SIDE, window.down as usize * SIDE);
    let step = window.step();
    let west = -180.0 + f64::from(window.left) * step * SIDE as f64;
    let north = 90.0 - f64::from(window.top) * step * SIDE as f64;
    let mut planes: Vec<Vec<u8>> = Vec::new();
    for (i, piece) in pieces.iter().enumerate() {
        let (left, top) = (i % across * SIDE, i / across * SIDE);
        let values = match (piece, behind_gaps) {
            (Some(piece), _) => unpack(piece)?,
            (None, Some(world)) => {
                stretch(world, |x| west + (left + x) as f64 * step, |y| north - (top + y) as f64 * step)
            }
            (None, None) => return Err(Error::Bad("A piece of the weather is missing".into())),
        };
        planes.resize_with(values.len() / (SIDE * SIDE), || vec![0; width * height]);
        for (plane, values) in planes.iter_mut().zip(values.as_chunks::<{ SIDE * SIDE }>().0) {
            for (y, row) in values.as_chunks::<SIDE>().0.iter().enumerate() {
                plane[(top + y) * width + left..][..SIDE].copy_from_slice(row);
            }
        }
    }
    Ok(Field { width, height, west: west as f32, north: north as f32, step: step as f32, planes })
}

fn stretch(world: &Field, lon: impl Fn(usize) -> f64, lat: impl Fn(usize) -> f64) -> Vec<u8> {
    let columns: Vec<_> = (0..SIDE).map(|x| world.column(lon(x) as f32)).collect();
    let mut values = Vec::with_capacity(world.planes.len() * SIDE * SIDE);
    for plane in 0..world.planes.len() {
        let mut sampler = world.sampler(plane, &columns);
        (0..SIDE).for_each(|y| sampler.row(&world.row(lat(y) as f32), |_, value| values.push((value * 255.0) as u8)));
    }
    values
}

fn unpack(piece: &[u8]) -> Result<Vec<u8>, Error> {
    let webp::Picture { width, height, channels, bytes } = webp::unpack(piece)?;
    if width != SIDE || ![SIDE, 2 * SIDE].contains(&height) {
        return Err(Error::Bad(format!("The weather has a new shape: {width} by {height}")));
    }
    Ok(bytes.into_iter().step_by(channels).collect())
}

struct Unpacked {
    path: Arc<str>,
    window: Window,
    gaps: Vec<bool>,
    field: Arc<Field>,
}

pub struct Unreadable {
    pub path: Arc<str>,
    pub why: Error,
}

#[derive(Clone, Default)]
pub struct Fields(Arc<Mutex<Vec<Unpacked>>>);

impl Fields {
    const MOST_KEPT: usize = 12;

    pub fn unpack(&self, PackedMoment(parts): &PackedMoment) -> Result<Moment, Unreadable> {
        let fields = parts.iter().map(|(part, weight)| Ok((self.unpack_part(part)?, *weight)));
        fields.collect::<Result<_, _>>().map(Moment)
    }

    fn unpack_part(&self, part: &Part) -> Result<Arc<Field>, Unreadable> {
        let known = || self.0.lock().expect("nothing panics while it holds the fields");
        let gaps: Vec<bool> = part.pieces.iter().map(Option::is_none).collect();
        let is_same = |it: &&Unpacked| it.path == part.path && it.window == part.window && it.gaps == gaps;
        if let Some(it) = known().iter().find(is_same) {
            return Ok(it.field.clone());
        }
        let field = part.unpack().map_err(|why| Unreadable { path: part.path.clone(), why })?;
        let field = Arc::new(field);
        let mut known = known();
        known.insert(0, Unpacked { path: part.path.clone(), window: part.window, gaps, field: field.clone() });
        known.truncate(Fields::MOST_KEPT);
        Ok(field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRITAIN: DegreesAround = DegreesAround { west: -12.0, north: 60.0, east: 4.0, south: 48.0 };

    #[test]
    fn windows_cover_what_is_on_screen() {
        let two_pieces_that_meet_at_greenwich = Window { level: 2, left: 3, top: 0, across: 2, down: 1 };
        assert_eq!(Window::covering(BRITAIN, 0.1, 4), two_pieces_that_meet_at_greenwich);
        let over_the_date_line = DegreesAround { west: 170.0, north: 10.0, east: 190.0, south: -10.0 };
        let window = Window::covering(over_the_date_line, 0.1, 2);
        let columns: Vec<u16> = window.pieces(&"x".into()).map(|id| id.x).collect();
        assert_eq!(columns, [7, 0, 7, 0]);
        assert_eq!(Window::covering(BRITAIN, 0.001, 1).level, 1, "no level is finer than there is");
        let more_than_the_world = DegreesAround { west: -400.0, north: 90.0, east: 400.0, south: -90.0 };
        assert_eq!(Window::covering(more_than_the_world, 1.0, 4), WHOLE_WORLD);
    }

    fn piece(value: u8) -> Arc<[u8]> {
        webp::pack_gray(SIDE, SIDE, &vec![value; SIDE * SIDE])
    }

    fn part(pieces: Vec<Option<Arc<[u8]>>>) -> Part {
        let window = Window { level: 1, left: 1, top: 0, across: 2, down: 1 };
        Part { path: "x".into(), window, pieces, world: vec![Some(piece(90)); 2] }
    }

    #[test]
    fn gaps_show_the_coarse_world() {
        let field = part(vec![Some(piece(200)), None]).unpack().ok().unwrap();
        assert_eq!((field.width, field.west, field.step), (900, -90.0, 0.2));
        let moment = Moment(vec![(Arc::new(field), 1.0)]);
        let [west, east] = [-45.0, 45.0].map(|lon| moment.at::<1>(lon, 40.0)[0] * 255.0);
        assert!((west - 200.0).abs() < 0.5 && (east - 90.0).abs() < 1.5, "{west} {east}");
    }

    #[test]
    fn a_field_is_unpacked_again_when_other_pieces_came() {
        let fields = Fields::default();
        let west = |pieces| {
            let moment = fields.unpack(&PackedMoment(vec![(part(pieces), 1.0)])).ok().unwrap();
            moment.at::<1>(-45.0, 40.0)[0] * 255.0
        };
        assert!((west(vec![Some(piece(200)), None]) - 200.0).abs() < 0.5);
        assert!((west(vec![None, Some(piece(200))]) - 90.0).abs() < 1.5);
    }

    #[test]
    fn unreadable_pieces_are_named_and_can_be_forgotten() {
        let torn: Arc<[u8]> = [1, 2, 3].as_slice().into();
        let unreadable = Fields::default().unpack(&PackedMoment(vec![(part(vec![Some(torn.clone()), None]), 1.0)]));
        let path = unreadable.err().unwrap().path;
        let mut pieces = Pieces::default();
        pieces.insert(PieceId { path: path.clone(), level: 0, x: 0, y: 0 }, torn);
        pieces.forget(&path);
        assert!(pieces.here.is_empty() && pieces.bytes == 0);
    }
}
