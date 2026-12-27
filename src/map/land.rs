use super::outline::{Ends, Outline};
use super::world::{Canvas, EVERY_COPY_IN_REACH, Edges, Point, world};
use crate::packed::Packed;
use std::borrow::Cow;
use std::sync::OnceLock;
use tiny_skia::{FillRule, Mask, Path, Stroke, Transform};

pub const DEEPEST_ZOOM_THAT_COASTS_ARE_FINE_ENOUGH_FOR: f64 = 100_000.0;

const HALF_A_TURN_IN_THE_FILE: f64 = 32767.0;

struct Line {
    points: Vec<[f32; 2]>,
    least: [f32; 2],
    most: [f32; 2],
}

struct Shapes {
    land: Vec<Line>,
    lakes: Vec<Line>,
    borders: Vec<Line>,
    disputed_borders: Vec<Line>,
}

struct Reader {
    file: Packed,
    last: [i32; 2],
}

impl Reader {
    fn line(&mut self) -> Line {
        let points: Vec<_> = (0..self.file.count())
            .map(|_| {
                self.last = self.last.map(|v| v + self.file.step());
                let [lon, lat] = self.last.map(|v| f64::from(v) / HALF_A_TURN_IN_THE_FILE * 180.0);
                world(lon, lat).map(|v| v as f32)
            })
            .collect();
        let edge = |start: f32, further: fn(f32, f32) -> f32| {
            std::array::from_fn(|i| points.iter().map(|at| at[i]).fold(start, further))
        };
        let (least, most) = (edge(f32::MAX, f32::min), edge(f32::MIN, f32::max));
        Line { points, least, most }
    }

    fn lines(&mut self) -> Vec<Line> {
        (0..self.file.count()).map(|_| self.line()).collect()
    }
}

fn shapes() -> &'static Shapes {
    static SHAPES: OnceLock<Shapes> = OnceLock::new();
    SHAPES.get_or_init(|| {
        let mut file = Reader { file: Packed(include_bytes!("../../assets/map/shapes.bin")), last: [0; 2] };
        Shapes { land: file.lines(), lakes: file.lines(), borders: file.lines(), disputed_borders: file.lines() }
    })
}

pub struct Land<'a> {
    canvas: &'a Canvas,
    coasts: Option<Path>,
}

impl Land<'_> {
    pub fn on(canvas: &Canvas) -> Land<'_> {
        let shapes = shapes();
        Land { canvas, coasts: outline(canvas, &[&shapes.land, &shapes.lakes], Ends::Closed) }
    }

    fn mask(&self) -> Mask {
        let [width, height] = self.canvas.pixels();
        Mask::new(width, height).expect("a map has a size")
    }

    pub fn cover(&self) -> Vec<u8> {
        let mut cover = self.mask();
        if let Some(coasts) = &self.coasts {
            let lakes_are_holes = FillRule::EvenOdd;
            cover.fill_path(coasts, lakes_are_holes, true, Transform::identity());
        }
        cover.take()
    }

    pub fn coasts_and_borders(&self) -> Vec<u8> {
        let [borders, disputed] = self.lines_between_countries();
        self.traced(&[(self.coasts.as_ref(), u8::MAX), (borders.as_ref(), 150), (disputed.as_ref(), 70)])
    }

    pub fn borders(&self) -> Vec<u8> {
        let [borders, disputed] = self.lines_between_countries();
        self.traced(&[(borders.as_ref(), 150), (disputed.as_ref(), 70)])
    }

    fn lines_between_countries(&self) -> [Option<Path>; 2] {
        [&shapes().borders, &shapes().disputed_borders].map(|lines| outline(self.canvas, &[lines], Ends::Open))
    }

    fn traced(&self, lines_and_strengths: &[(Option<&Path>, u8)]) -> Vec<u8> {
        let one_point_wide = Stroke { width: self.canvas.scale, ..Stroke::default() };
        let mut strongest = self.mask();
        for (path, strength) in lines_and_strengths {
            let Some(line) = path.and_then(|path| path.stroke(&one_point_wide, 1.0)) else { continue };
            let mut layer = self.mask();
            layer.fill_path(&line, FillRule::Winding, true, Transform::identity());
            for (strongest, &cover) in strongest.data_mut().iter_mut().zip(layer.data()) {
                *strongest = (*strongest).max((u16::from(cover) * u16::from(*strength) / 255) as u8);
            }
        }
        strongest.take()
    }
}

fn outline(canvas: &Canvas, groups: &[&Vec<Line>], ends: Ends) -> Option<Path> {
    let Edges { left, top, right, bottom } = canvas.edges();
    let [left, top, right, bottom] = [left, top, right, bottom].map(|v| v as f32);
    let mut outline = Outline::new(ends);
    for turn in EVERY_COPY_IN_REACH.map(|turn| turn as f32) {
        for line in groups.iter().copied().flatten() {
            let ([x0, y0], [x1, y1]) = (line.least, line.most);
            if x1 + turn >= left && x0 + turn <= right && y1 >= top && y0 <= bottom {
                outline.add(line.points.iter().map(|[x, y]| canvas.pixel([f64::from(x + turn), f64::from(*y)])));
            }
        }
    }
    outline.finish()
}

#[derive(Clone)]
pub struct Town {
    pub name: Cow<'static, str>,
    pub at: Point,
    pub rank_from_largest: u8,
}

pub fn towns_from_the_largest() -> &'static [Town] {
    static TOWNS: OnceLock<Vec<Town>> = OnceLock::new();
    TOWNS.get_or_init(|| {
        let town = |line: &'static str| {
            let mut parts = line.split('\t');
            let name = parts.next()?;
            let mut number = || parts.next()?.parse::<f64>().ok();
            let (lon, lat, rank) = (number()?, number()?, number()?);
            Some(Town { name: name.into(), at: world(lon, lat), rank_from_largest: rank as u8 })
        };
        include_str!("../../assets/map/towns.tsv").lines().filter_map(town).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_town_in_the_file_is_read_from_the_largest() {
        let towns = towns_from_the_largest();
        assert_eq!(towns.len(), include_str!("../../assets/map/towns.tsv").lines().count());
        assert!(towns.is_sorted_by_key(|town| town.rank_from_largest));
    }
}
