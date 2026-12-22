//! Coasts, lakes, borders and towns, which are built into the app. `tools/map.py` makes them from
//! Natural Earth's data.

use super::paint::{Canvas, world};
use std::borrow::Cow;
use std::sync::OnceLock;
use tiny_skia::{FillRule, Mask, Path, PathBuilder, Stroke, Transform};

/// Lines of one kind, each with the box around it: its least x and y, and its greatest.
type Group = Vec<(Vec<[f32; 2]>, [f32; 4])>;

/// Everything as points in the world, see `paint::View`.
struct Shapes {
    land: Group,
    lakes: Group,
    borders: Group,
    /// Where countries do not agree on the border, or none has been settled.
    disputed: Group,
}

/// Reads the file's numbers one after the other.
struct Reader(std::slice::ChunksExact<'static, u8>);

impl Reader {
    fn pair(&mut self) -> [u8; 2] {
        self.0.next().map_or([0; 2], |pair| [pair[0], pair[1]])
    }

    fn count(&mut self) -> u32 {
        let ([a, b], [c, d]) = (self.pair(), self.pair());
        u32::from_le_bytes([a, b, c, d])
    }

    fn degrees(&mut self) -> f64 {
        f64::from(i16::from_le_bytes(self.pair())) / 32767.0 * 180.0
    }

    fn line(&mut self) -> (Vec<[f32; 2]>, [f32; 4]) {
        let count = self.count();
        let point = |_| {
            let (lon, lat) = (self.degrees(), self.degrees());
            world(lon, lat).map(|v| v as f32)
        };
        let line: Vec<[f32; 2]> = (0..count).map(point).collect();
        let edges = line.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |[x0, y0, x1, y1], [x, y]| {
            [x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y)]
        });
        (line, edges)
    }

    fn group(&mut self) -> Group {
        (0..self.count()).map(|_| self.line()).collect()
    }
}

fn shapes() -> &'static Shapes {
    static SHAPES: OnceLock<Shapes> = OnceLock::new();
    SHAPES.get_or_init(|| {
        let mut file = Reader(include_bytes!("../../assets/map/shapes.bin").chunks_exact(2));
        Shapes { land: file.group(), lakes: file.group(), borders: file.group(), disputed: file.group() }
    })
}

/// How much each pixel is land, and how much of a line there is on it, from 0 to 255.
pub struct Land {
    pub ground: Vec<u8>,
    pub lines: Vec<u8>,
}

pub fn draw(canvas: &Canvas) -> Land {
    let shapes = shapes();
    let [width, height] = canvas.pixels();
    let mask = || Mask::new(width, height).expect("a map has a size");
    let (mut ground, mut lines) = (mask(), mask());
    let coasts = path(canvas, &[&shapes.land, &shapes.lakes], true);
    if let Some(coasts) = &coasts {
        // Lakes lie inside of land, so counting edges leaves them out.
        ground.fill_path(coasts, FillRule::EvenOdd, true, Transform::identity());
    }
    let mut trace = |path: Option<Path>, width: f32, strength: u8| {
        let stroke = Stroke { width: width * canvas.scale, ..Stroke::default() };
        let mut layer = mask();
        if let Some(outline) = path.and_then(|path| path.stroke(&stroke, 1.0)) {
            layer.fill_path(&outline, FillRule::Winding, true, Transform::identity());
        }
        for (sum, &v) in lines.data_mut().iter_mut().zip(layer.data()) {
            *sum = (*sum).max((u16::from(v) * u16::from(strength) / 255) as u8);
        }
    };
    trace(coasts, 1.0, 255);
    trace(path(canvas, &[&shapes.borders], false), 1.0, 150);
    trace(path(canvas, &[&shapes.disputed], false), 1.0, 70);
    Land { ground: ground.take(), lines: lines.take() }
}

/// The lines that touch the canvas, without the points that would fall on the same pixel.
fn path(canvas: &Canvas, groups: &[&Group], closed: bool) -> Option<Path> {
    let [left, top, right, bottom] = canvas.reach().map(|v| v as f32);
    let mut path = PathBuilder::new();
    // The world goes on past its edge.
    for turn in [-1.0, 0.0, 1.0] {
        for (line, [x0, y0, x1, y1]) in groups.iter().copied().flatten() {
            if x1 + turn < left || x0 + turn > right || *y1 < top || *y0 > bottom {
                continue;
            }
            let mut last = [f32::NAN; 2];
            for (i, [x, y]) in line.iter().enumerate() {
                let at = canvas.pixel([f64::from(x + turn), f64::from(*y)]);
                if i == 0 {
                    path.move_to(at[0], at[1]);
                } else if (at[0] - last[0]).abs().max((at[1] - last[1]).abs()) < 0.7 && i + 1 < line.len() {
                    continue;
                } else {
                    path.line_to(at[0], at[1]);
                }
                last = at;
            }
            if closed {
                path.close();
            }
        }
    }
    path.finish()
}

#[derive(Clone)]
pub struct Town {
    pub name: Cow<'static, str>,
    pub at: [f64; 2],
    /// How soon it shows when zooming in, from 0 for the largest cities.
    pub rank: u8,
}

/// The most important first.
pub fn towns() -> &'static [Town] {
    static TOWNS: OnceLock<Vec<Town>> = OnceLock::new();
    TOWNS.get_or_init(|| {
        let town = |line: &'static str| {
            let mut parts = line.split('\t');
            let name = parts.next()?;
            let mut number = || parts.next()?.parse::<f64>().ok();
            let (lon, lat, rank) = (number()?, number()?, number()?);
            Some(Town { name: name.into(), at: world(lon, lat), rank: rank as u8 })
        };
        include_str!("../../assets/map/towns.tsv").lines().filter_map(town).collect()
    })
}
