//! Reads street tiles (Mapbox's vector format, in OpenMapTiles' layout) and draws them.

use super::land::Town;
use super::paint::{Canvas, world_of_tile};
use super::tiles::TileId;
use crate::ui::palette::{Rgb, rgb};
use std::collections::HashMap;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};

pub const LAND: Rgb = rgb(0xF4F1EA);
pub const WATER: Rgb = rgb(0xA9CBE6);

/// What there is to draw, from the bottom up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Kind {
    Town,
    Wood,
    Grass,
    Sand,
    Ice,
    Park,
    Water,
    River,
    Airport,
    Building,
    Rail,
    Path,
    Street,
    Side,
    Main,
    Motorway,
    Border,
}

/// Points for each side of a tile, and what is drawn with them.
type Lines = Vec<Vec<[f32; 2]>>;

#[derive(Default)]
pub struct Tile {
    /// Positions go from 0 to 1 over the tile, and a little past it.
    shapes: HashMap<Kind, Lines>,
    towns: Vec<Town>,
}

// Reading

/// Fields of a protocol buffer: a number, and what it holds.
struct Fields<'a>(&'a [u8]);

enum Value<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    /// Four or eight bytes that nothing here needs.
    Other,
}

impl<'a> Fields<'a> {
    fn number(&mut self) -> Option<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.0.split_first()?;
            self.0 = rest;
            value |= u64::from(byte & 0x7F) << shift;
            if byte < 0x80 {
                return Some(value);
            }
        }
        None
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = (u64, Value<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        let key = self.number()?;
        let value = match key & 7 {
            0 => Value::Number(self.number()?),
            1 => self.take(8).map(|_| Value::Other)?,
            2 => {
                let count = self.number()?;
                Value::Bytes(self.take(count as usize)?)
            }
            5 => self.take(4).map(|_| Value::Other)?,
            _ => return None,
        };
        Some((key >> 3, value))
    }
}

/// Numbers packed one after the other.
fn numbers(bytes: &[u8]) -> Vec<u32> {
    let mut fields = Fields(bytes);
    std::iter::from_fn(|| fields.number()).map(|n| n as u32).collect()
}

/// A value of a tag, of which only words and whole numbers matter here.
#[derive(Clone, Copy)]
enum Tag<'a> {
    Word(&'a str),
    Number(i64),
    Other,
}

fn tag(bytes: &[u8]) -> Tag<'_> {
    match Fields(bytes).next() {
        Some((1, Value::Bytes(word))) => std::str::from_utf8(word).map_or(Tag::Other, Tag::Word),
        Some((4 | 5 | 7, Value::Number(n))) => Tag::Number(n as i64),
        // Signs are folded in.
        Some((6, Value::Number(n))) => Tag::Number((n >> 1) as i64 ^ -((n & 1) as i64)),
        _ => Tag::Other,
    }
}

/// The lines of a feature, from commands to move and to draw.
fn lines(commands: &[u32], extent: f32) -> Lines {
    let mut lines: Lines = Vec::new();
    let mut at = [0_i32; 2];
    let mut commands = commands.iter().copied();
    while let Some(command) = commands.next() {
        let (what, count) = (command & 7, command >> 3);
        for _ in 0..count {
            if what == 7 {
                // The start again, which closes a ring.
                if let Some(line) = lines.last_mut()
                    && let Some(&first) = line.first()
                {
                    line.push(first);
                }
                continue;
            }
            for v in &mut at {
                let Some(step) = commands.next() else { return lines };
                *v = v.wrapping_add((step >> 1) as i32 ^ -((step & 1) as i32));
            }
            let point = at.map(|v| v as f32 / extent);
            match lines.last_mut() {
                Some(line) if what == 2 => line.push(point),
                _ => lines.push(vec![point]),
            }
        }
    }
    lines
}

/// A feature's tags, looked up by name.
struct Tags<'a> {
    pairs: Vec<u32>,
    names: &'a [&'a str],
    values: &'a [Tag<'a>],
}

impl<'a> Tags<'a> {
    fn get(&self, name: &str) -> Option<Tag<'a>> {
        let pair = |pair: &&[u32; 2]| self.names.get(pair[0] as usize) == Some(&name);
        let pair = self.pairs.as_chunks::<2>().0.iter().find(pair)?;
        self.values.get(pair[1] as usize).copied()
    }

    fn word(&self, name: &str) -> &'a str {
        if let Some(Tag::Word(word)) = self.get(name) { word } else { "" }
    }

    fn number(&self, name: &str) -> Option<i64> {
        if let Some(Tag::Number(number)) = self.get(name) { Some(number) } else { None }
    }
}

/// What a feature is drawn as, if at all. `form` is 2 for lines and 3 for areas.
fn kind(layer: &str, tags: &Tags, form: u64) -> Option<Kind> {
    let class = tags.word("class");
    Some(match (layer, form) {
        ("water", 3) => Kind::Water,
        ("waterway", 2) => Kind::River,
        ("park", 3) => Kind::Park,
        ("building", 3) => Kind::Building,
        ("aeroway", 3) => Kind::Airport,
        ("landcover", 3) => match class {
            "wood" => Kind::Wood,
            "grass" | "farmland" | "wetland" => Kind::Grass,
            "sand" => Kind::Sand,
            "ice" => Kind::Ice,
            _ => return None,
        },
        ("landuse", 3) => match class {
            "residential" | "suburb" | "commercial" | "industrial" | "retail" => Kind::Town,
            "cemetery" | "pitch" | "playground" | "stadium" => Kind::Grass,
            _ => return None,
        },
        ("transportation", 2) => match class {
            "motorway" => Kind::Motorway,
            "trunk" | "primary" => Kind::Main,
            "secondary" | "tertiary" => Kind::Side,
            "minor" | "service" => Kind::Street,
            "path" | "track" => Kind::Path,
            "rail" | "transit" => Kind::Rail,
            _ => return None,
        },
        ("boundary", 2) => {
            let is_country = tags.number("admin_level") == Some(2) && tags.number("maritime") != Some(1);
            return is_country.then_some(Kind::Border);
        }
        _ => return None,
    })
}

impl Tile {
    /// Reads a tile. What it cannot make sense of is left out.
    pub fn read(file: &[u8]) -> Tile {
        let mut tile = Tile::default();
        for (field, value) in Fields(file) {
            if let (3, Value::Bytes(layer)) = (field, value) {
                tile.read_layer(layer);
            }
        }
        // The largest first, which get their name before others.
        tile.towns.sort_by_key(|town| town.rank);
        tile
    }

    fn read_layer(&mut self, layer: &[u8]) {
        let (mut name, mut names, mut values, mut features, mut extent) =
            ("", Vec::new(), Vec::new(), Vec::new(), 4096);
        let word = |bytes| std::str::from_utf8(bytes).unwrap_or_default();
        for field in Fields(layer) {
            match field {
                (1, Value::Bytes(bytes)) => name = word(bytes),
                (2, Value::Bytes(bytes)) => features.push(bytes),
                (3, Value::Bytes(bytes)) => names.push(word(bytes)),
                (4, Value::Bytes(bytes)) => values.push(tag(bytes)),
                (5, Value::Number(n)) => extent = n.max(1),
                _ => {}
            }
        }
        for feature in features {
            let (mut pairs, mut form, mut shape) = (Vec::new(), 0, Vec::new());
            for field in Fields(feature) {
                match field {
                    (2, Value::Bytes(bytes)) => pairs = numbers(bytes),
                    (3, Value::Number(n)) => form = n,
                    (4, Value::Bytes(bytes)) => shape = numbers(bytes),
                    _ => {}
                }
            }
            let tags = Tags { pairs, names: &names, values: &values };
            if name == "place" {
                self.towns.extend(lines(&shape, extent as f32).first().and_then(|at| town(&tags, at[0])));
            } else if let Some(kind) = kind(name, &tags, form) {
                self.shapes.entry(kind).or_default().extend(lines(&shape, extent as f32));
            }
        }
    }

    /// Its towns, for a tile at this place.
    pub fn towns(&self, id: TileId) -> impl Iterator<Item = Town> {
        self.towns.iter().map(move |town| {
            let at = world_of_tile(id, [town.at[0] as f32, town.at[1] as f32]);
            Town { at, ..town.clone() }
        })
    }
}

/// A town with its position still on the tile.
fn town(tags: &Tags, at: [f32; 2]) -> Option<Town> {
    // Print only has Latin letters.
    let name = ["name:latin", "name_en", "name:en", "name"].map(|key| tags.word(key));
    let name = name.into_iter().find(|name| !name.is_empty() && name.chars().all(|c| (c as u32) < 0x250))?;
    let rank = tags.number("rank").unwrap_or(15).clamp(0, 30) as u8;
    let rank = match tags.word("class") {
        "city" => rank,
        "town" => rank.max(8),
        "village" => rank.max(11),
        "suburb" | "quarter" => rank.max(13),
        "hamlet" | "neighbourhood" => rank.max(15),
        _ => return None,
    };
    Some(Town { name: name.to_owned().into(), at: at.map(f64::from), rank })
}

// Drawing

/// The line of a kind at a zoom where the world is `2^depth` tiles wide: its width in points, its
/// colour, and that of its edge.
fn stroke(kind: Kind, depth: f32) -> (f32, Rgb, Option<Rgb>) {
    // As wide as `width` at depth 12, less further out and more further in.
    let grow = |width: f32, least: f32| (width * 1.5_f32.powf(depth - 12.0)).max(least);
    let edge = |color: u32, from: f32| (depth >= from).then_some(rgb(color));
    match kind {
        Kind::River => (grow(1.2, 0.5), WATER, None),
        Kind::Rail => (grow(0.8, 0.4), rgb(0xC3BFC4), None),
        Kind::Path => (grow(0.4, 0.4), rgb(0xE3DACB), None),
        Kind::Street => (grow(1.1, 0.4), rgb(0xFFFFFF), edge(0xDAD5CB, 12.5)),
        Kind::Side => (grow(2.2, 0.5), rgb(0xFFFFFF), edge(0xD3CCBF, 10.5)),
        Kind::Main => (grow(3.2, 0.5), rgb(0xFBE6A8), edge(0xDFC583, 8.5)),
        Kind::Motorway => (grow(3.8, 0.7), rgb(0xF6C177), edge(0xDB9F57, 7.0)),
        _ => (1.0, rgb(0x9A8FA6), None),
    }
}

fn area(kind: Kind) -> Option<Rgb> {
    Some(match kind {
        Kind::Town => rgb(0xE9E4DC),
        Kind::Wood => rgb(0xCFE2BE),
        Kind::Grass => rgb(0xDDEACB),
        Kind::Sand => rgb(0xF3EACB),
        Kind::Ice => rgb(0xF5FAFC),
        Kind::Park => rgb(0xCDE5BC),
        Kind::Water => WATER,
        Kind::Airport => rgb(0xE3E1E6),
        Kind::Building => rgb(0xDFD8CE),
        _ => return None,
    })
}

fn paint(color: Rgb) -> Paint<'static> {
    let [r, g, b] = color.0;
    let mut paint = Paint::default();
    paint.set_color(tiny_skia::Color::from_rgba(r, g, b, 1.0).unwrap_or(tiny_skia::Color::WHITE));
    paint
}

/// Draws tiles over what is on the picture already.
pub fn draw(picture: &mut Pixmap, canvas: &Canvas, tiles: &[(TileId, &Tile)]) {
    let depth = (canvas.view.zoom / 512.0).log2() as f32;
    // Every tile clears its own ground, which may show the one above it.
    for (id, _) in tiles {
        for turn in [-1.0, 0.0, 1.0] {
            let ([left, top], size) = id.place();
            let [x0, y0] = canvas.pixel([left + turn, top]);
            let [x1, y1] = canvas.pixel([left + turn + size, top + size]);
            if let Some(ground) = Rect::from_ltrb(x0.floor(), y0.floor(), x1.ceil(), y1.ceil()) {
                picture.fill_rect(ground, &paint(LAND), Transform::identity(), None);
            }
        }
    }
    let mut kinds: Vec<Kind> = tiles.iter().flat_map(|(_, tile)| tile.shapes.keys().copied()).collect();
    kinds.sort();
    kinds.dedup();
    let path = |kind: Kind, closed: bool| -> Vec<Path> {
        tiles.iter().filter_map(|(id, tile)| outline(canvas, *id, tile.shapes.get(&kind)?, closed)).collect()
    };
    // Lines of the same kind of road cross without edges between them, so all edges go first.
    for with_edges in [true, false] {
        for &kind in &kinds {
            if let Some(color) = area(kind) {
                for path in path(kind, true).iter().filter(|_| with_edges) {
                    picture.fill_path(path, &paint(color), FillRule::EvenOdd, Transform::identity(), None);
                }
                continue;
            }
            let (width, color, edge) = stroke(kind, depth);
            let is_road = kind >= Kind::Path && kind <= Kind::Motorway;
            let line = match (with_edges, edge) {
                (true, Some(edge)) => Some((width + 1.2, edge)),
                (true, None) => (!is_road).then_some((width, color)),
                (false, _) => is_road.then_some((width, color)),
            };
            let Some((width, color)) = line else { continue };
            let stroke = Stroke {
                width: width * canvas.scale,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            for path in path(kind, false) {
                picture.stroke_path(&path, &paint(color), &stroke, Transform::identity(), None);
            }
        }
    }
}

/// The lines of a tile in pixels, without points that fall on the one before.
fn outline(canvas: &Canvas, id: TileId, lines: &Lines, closed: bool) -> Option<Path> {
    let mut path = PathBuilder::new();
    let ([left, top], size) = id.place();
    let [right_edge, bottom_edge] = canvas.pixels().map(|v| v as f32);
    for turn in [-1.0, 0.0, 1.0] {
        let [x0, y0] = canvas.pixel([left + turn, top]);
        let side = (size * canvas.view.zoom) as f32 * canvas.scale;
        if x0 > right_edge + side || x0 + side < -side || y0 > bottom_edge + side || y0 + side < -side {
            continue;
        }
        for line in lines {
            let mut last = [f32::NAN; 2];
            for (i, [x, y]) in line.iter().enumerate() {
                let at = [x0 + x * side, y0 + y * side];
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A field of a protocol buffer that holds bytes.
    fn bytes(field: u8, value: &[u8]) -> Vec<u8> {
        [&[field << 3 | 2, value.len() as u8], value].concat()
    }

    #[test]
    fn reads_a_tile() {
        // A square lake: move to (10, 10), then 20 right, 20 down and 20 left, and close.
        let shape = [9, 20, 20, 26, 40, 0, 0, 40, 39, 0, 15];
        let lake = [&[3 << 3, 3][..], &bytes(4, &shape)].concat();
        let water = [bytes(1, b"water"), bytes(2, &lake), vec![5 << 3, 100]].concat();
        // Someone's town at (50, 50).
        let feature = [&bytes(2, &[0, 0, 1, 1, 2, 2])[..], &[3 << 3, 1], &bytes(4, &[9, 100, 100])].concat();
        let place = [
            bytes(1, b"place"),
            bytes(2, &feature),
            bytes(3, b"class"),
            bytes(3, b"name"),
            bytes(3, b"rank"),
            bytes(4, &bytes(1, b"city")),
            bytes(4, &bytes(1, "Malmö".as_bytes())),
            bytes(4, &[4 << 3, 3]),
            vec![5 << 3, 100],
        ]
        .concat();
        let tile = Tile::read(&[bytes(3, &water), bytes(3, &place)].concat());
        assert_eq!(tile.shapes[&Kind::Water], [[[0.1, 0.1], [0.3, 0.1], [0.3, 0.3], [0.1, 0.3], [0.1, 0.1]]]);
        let town = &tile.towns[0];
        assert_eq!((&*town.name, town.at[0], town.rank), ("Malmö", 0.5, 3));
        // Half a file is not a reason to stop.
        Tile::read(&bytes(3, &water)[..20]);
        Tile::read(&[0xFF; 40]);
    }
}
