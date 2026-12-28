mod colors;
mod draw;
mod protobuf;

pub use colors::{STREETS_BY_DAY, STREETS_BY_NIGHT, StreetColors};
pub use draw::{Streets, draw_from_the_coarsest};

use super::land::Town;
use super::tiles::TileId;
use protobuf::{Fields, Value, from_zigzag, packed_numbers, text};
use std::collections::BTreeMap;

const FIRST_CHARACTER_NOT_IN_OUR_FONTS: char = '\u{250}';

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Feature {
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

#[derive(Default)]
pub struct StreetTile {
    shapes: BTreeMap<Feature, Vec<Vec<[f32; 2]>>>,
    towns: Vec<TownOnTile>,
}

#[cfg(test)]
impl StreetTile {
    pub fn sample_with_water_in_the_east_and_a_road_down_the_west() -> StreetTile {
        let water = vec![[0.5, 0.0], [1.0, 0.0], [1.0, 1.0], [0.5, 1.0]];
        let road = vec![[0.25, 0.0], [0.25, 1.0]];
        StreetTile { shapes: [(Feature::Water, vec![water]), (Feature::Main, vec![road])].into(), towns: Vec::new() }
    }
}

struct TownOnTile {
    name: String,
    at: [f32; 2],
    rank_from_largest: u8,
}

#[derive(Clone, Copy)]
enum Tag<'a> {
    Word(&'a str),
    Number(i64),
    Other,
}

fn tag(bytes: &[u8]) -> Tag<'_> {
    match Fields(bytes).next() {
        Some((1, Value::Bytes(word))) => text(word).map_or(Tag::Other, Tag::Word),
        Some((4 | 5 | 7, Value::Number(n))) => Tag::Number(n as i64),
        Some((6, Value::Number(n))) => Tag::Number(from_zigzag(n)),
        _ => Tag::Other,
    }
}

fn shapes(mut commands: impl Iterator<Item = u32>, extent: f32) -> Vec<Vec<[f32; 2]>> {
    const LINE_TO: u32 = 2;
    const CLOSE: u32 = 7;
    let mut shapes: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut at = [0_i32; 2];
    while let Some(command) = commands.next() {
        let (what, count) = (command & 7, command >> 3);
        for _ in 0..count {
            if what == CLOSE {
                if let Some(shape) = shapes.last_mut() {
                    shape.extend_from_within(..1);
                }
                continue;
            }
            for v in &mut at {
                let Some(step) = commands.next() else { return shapes };
                *v = v.wrapping_add(from_zigzag(step.into()) as i32);
            }
            let point = at.map(|v| v as f32 / extent);
            match shapes.last_mut() {
                Some(shape) if what == LINE_TO => shape.push(point),
                _ => shapes.push(vec![point]),
            }
        }
    }
    shapes
}

struct Tags<'a> {
    pairs: Vec<u32>,
    names: &'a [&'a str],
    values: &'a [Tag<'a>],
}

impl<'a> Tags<'a> {
    fn get(&self, name: &str) -> Option<Tag<'a>> {
        let has_name = |pair: &&[u32; 2]| self.names.get(pair[0] as usize) == Some(&name);
        let [_, value] = self.pairs.as_chunks::<2>().0.iter().find(has_name)?;
        self.values.get(*value as usize).copied()
    }

    fn word(&self, name: &str) -> &'a str {
        if let Some(Tag::Word(word)) = self.get(name) { word } else { "" }
    }

    fn number(&self, name: &str) -> Option<i64> {
        if let Some(Tag::Number(number)) = self.get(name) { Some(number) } else { None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Geometry {
    Point,
    Line,
    Area,
    Unknown,
}

impl Geometry {
    fn from_number(n: u64) -> Geometry {
        match n {
            1 => Geometry::Point,
            2 => Geometry::Line,
            3 => Geometry::Area,
            _ => Geometry::Unknown,
        }
    }
}

fn feature(layer: &str, tags: &Tags, geometry: Geometry) -> Option<Feature> {
    let class = tags.word("class");
    Some(match (layer, geometry) {
        ("water", Geometry::Area) => Feature::Water,
        ("waterway", Geometry::Line) => Feature::River,
        ("park", Geometry::Area) => Feature::Park,
        ("building", Geometry::Area) => Feature::Building,
        ("aeroway", Geometry::Area) => Feature::Airport,
        ("landcover", Geometry::Area) => match class {
            "wood" => Feature::Wood,
            "grass" | "farmland" | "wetland" => Feature::Grass,
            "sand" => Feature::Sand,
            "ice" => Feature::Ice,
            _ => return None,
        },
        ("landuse", Geometry::Area) => match class {
            "residential" | "suburb" | "commercial" | "industrial" | "retail" => Feature::Town,
            "cemetery" | "pitch" | "playground" | "stadium" => Feature::Grass,
            _ => return None,
        },
        ("transportation", Geometry::Line) => match class {
            "motorway" => Feature::Motorway,
            "trunk" | "primary" => Feature::Main,
            "secondary" | "tertiary" => Feature::Side,
            "minor" | "service" => Feature::Street,
            "path" | "track" => Feature::Path,
            "rail" | "transit" => Feature::Rail,
            _ => return None,
        },
        ("boundary", Geometry::Line) => {
            let is_country = tags.number("admin_level") == Some(2) && tags.number("maritime") != Some(1);
            return is_country.then_some(Feature::Border);
        }
        _ => return None,
    })
}

impl StreetTile {
    pub fn read(file: &[u8]) -> StreetTile {
        let mut tile = StreetTile::default();
        for (field, value) in Fields(file) {
            if let (3, Value::Bytes(layer)) = (field, value) {
                tile.read_layer(layer);
            }
        }
        tile
    }

    fn read_layer(&mut self, layer: &[u8]) {
        let (mut layer_name, mut names, mut values, mut features) = ("", Vec::new(), Vec::new(), Vec::new());
        let mut extent = 4096;
        for field in Fields(layer) {
            match field {
                (1, Value::Bytes(bytes)) => layer_name = text(bytes).unwrap_or_default(),
                (2, Value::Bytes(bytes)) => features.push(bytes),
                (3, Value::Bytes(bytes)) => names.push(text(bytes).unwrap_or_default()),
                (4, Value::Bytes(bytes)) => values.push(tag(bytes)),
                (5, Value::Number(n)) => extent = n.max(1),
                _ => {}
            }
        }
        for bytes in features {
            let (mut pairs, mut geometry, mut commands) = (Vec::new(), Geometry::Unknown, &[][..]);
            for field in Fields(bytes) {
                match field {
                    (2, Value::Bytes(bytes)) => pairs = packed_numbers(bytes).collect(),
                    (3, Value::Number(n)) => geometry = Geometry::from_number(n),
                    (4, Value::Bytes(bytes)) => commands = bytes,
                    _ => {}
                }
            }
            let tags = Tags { pairs, names: &names, values: &values };
            let shapes = || shapes(packed_numbers(commands), extent as f32);
            if layer_name == "place" {
                self.towns.extend(shapes().first().and_then(|at| town(&tags, at[0])));
            } else if let Some(feature) = feature(layer_name, &tags, geometry) {
                self.shapes.entry(feature).or_default().extend(shapes());
            }
        }
    }

    pub fn towns(&self, id: TileId) -> impl Iterator<Item = Town> {
        self.towns.iter().map(move |town| Town {
            name: town.name.clone().into(),
            at: id.square().at(town.at),
            rank_from_largest: town.rank_from_largest,
        })
    }
}

fn town(tags: &Tags, at: [f32; 2]) -> Option<TownOnTile> {
    const RANK_OF_UNRANKED: i64 = 15;
    let names = ["name:latin", "name_en", "name:en", "name"].map(|key| tags.word(key));
    let can_be_printed = |name: &str| !name.is_empty() && name.chars().all(|c| c < FIRST_CHARACTER_NOT_IN_OUR_FONTS);
    let name = names.into_iter().find(|name| can_be_printed(name))?;
    let highest_rank = match tags.word("class") {
        "city" => 0,
        "town" => 8,
        "village" => 11,
        "suburb" | "quarter" => 13,
        "hamlet" | "neighbourhood" => 15,
        _ => return None,
    };
    let rank = tags.number("rank").unwrap_or(RANK_OF_UNRANKED).clamp(0, 30) as u8;
    Some(TownOnTile { name: name.to_owned(), at, rank_from_largest: rank.max(highest_rank) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR;
    use crate::map::look::{Borders, PixelsToALine};
    use crate::map::tiles::Source;
    use crate::map::world::{Canvas, View};
    use std::ops::Range;
    use tiny_skia::Pixmap;

    fn number(field: u8, value: u8) -> Vec<u8> {
        vec![field << 3, value]
    }

    fn bytes(field: u8, value: &[u8]) -> Vec<u8> {
        [&[field << 3 | 2, value.len() as u8], value].concat()
    }

    fn water_layer() -> Vec<u8> {
        let square_from_10_to_30 = [9, 20, 20, 26, 40, 0, 0, 40, 39, 0, 15];
        let lake = [number(3, 3), bytes(4, &square_from_10_to_30)].concat();
        bytes(3, &[bytes(1, b"water"), bytes(2, &lake), number(5, 100)].concat())
    }

    #[test]
    fn reads_a_tile() {
        let town_at_50_50 = [bytes(2, &[0, 0, 1, 1, 2, 2]), number(3, 1), bytes(4, &[9, 100, 100])].concat();
        let place = [
            bytes(1, b"place"),
            bytes(2, &town_at_50_50),
            bytes(3, b"class"),
            bytes(3, b"name"),
            bytes(3, b"rank"),
            bytes(4, &bytes(1, b"city")),
            bytes(4, &bytes(1, "Malmö".as_bytes())),
            bytes(4, &number(4, 3)),
            number(5, 100),
        ]
        .concat();
        let tile = StreetTile::read(&[water_layer(), bytes(3, &place)].concat());
        assert_eq!(tile.shapes[&Feature::Water], [[[0.1, 0.1], [0.3, 0.1], [0.3, 0.3], [0.1, 0.3], [0.1, 0.1]]]);
        let town = &tile.towns[0];
        assert_eq!((&*town.name, town.at[0], town.rank_from_largest), ("Malmö", 0.5, 3));
    }

    #[test]
    fn half_a_tile_is_not_a_reason_to_stop() {
        StreetTile::read(&water_layer()[..20]);
        StreetTile::read(&[0xFF; 40]);
    }

    #[test]
    fn a_fine_tile_hides_the_coarse_one_under_it() {
        let filled_with = |feature: Feature| {
            let all_of_it = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
            StreetTile { shapes: [(feature, vec![all_of_it])].into(), towns: Vec::new() }
        };
        let (coarse, fine) = (filled_with(Feature::Building), filled_with(Feature::Wood));
        let id = |depth| TileId { source: Source::Streets, depth, x: 0, y: 0 };
        let canvas = Canvas { view: View { center: [0.5; 2], zoom: 100.0 }, size: [100.0; 2], scale: 1.0 };
        let mut picture = Pixmap::new(100, 100).unwrap();
        draw_from_the_coarsest(&mut picture.as_mut(), &canvas, &[(id(0), &coarse), (id(1), &fine)], &STREETS_BY_DAY);
        let mut alone = Pixmap::new(100, 100).unwrap();
        draw_from_the_coarsest(&mut alone.as_mut(), &canvas, &[(id(1), &fine)], &STREETS_BY_DAY);
        assert_eq!(picture.pixel(25, 25), alone.pixel(25, 25));
        assert_ne!(picture.pixel(75, 75), picture.pixel(25, 25), "the coarse one still shows beside it");
    }

    #[test]
    fn a_tile_replaces_our_own_land_and_leaves_it_where_there_is_no_tile() {
        let tile = StreetTile::sample_with_water_in_the_east_and_a_road_down_the_west();
        let north_west_quarter = TileId { source: Source::Streets, depth: 11, x: 1023, y: 1023 };
        let canvas = Canvas { view: View { center: [0.5; 2], zoom: 102_400.0 }, size: [100.0; 2], scale: 1.0 };
        const NEAR: f32 = 3.0;
        let near_everywhere = || {
            let mut pixels = PixelsToALine::nowhere_near([100, 100], 5.0);
            pixels.values_mut().fill(NEAR);
            pixels
        };
        let mut land = vec![255; 100 * 100];
        let mut borders = Borders { recognised: near_everywhere(), disputed: near_everywhere() };
        let streets = Streets::on(&canvas, &[(north_west_quarter, &tile)], &mut land, &mut borders);
        let at = |mask: &[u8], x: usize, y: usize| mask[y * 100 + x];
        let (west_of_the_tile, its_road, its_water) = ((5, 25), (12, 25), (40, 25));
        let outside = [(75, 25), (25, 75), (75, 75)];
        assert_eq!([west_of_the_tile, its_road, its_water].map(|(x, y)| at(&land, x, y)), [255, 255, 0]);
        assert!(at(&streets.main, its_road.0, its_road.1) > 0 && at(&streets.main, its_water.0, its_water.1) == 0);
        let to_a_border =
            |(x, y): (usize, usize)| [&borders.recognised, &borders.disputed].map(|to| to.at(y * 100 + x));
        assert_eq!(to_a_border(its_water), [PixelsToALine::OUT_OF_REACH; 2], "the tile has no border here");
        for (x, y) in outside {
            assert_eq!((at(&land, x, y), at(&streets.main, x, y)), (255, 0), "{x} {y}");
            assert_eq!(to_a_border((x, y)), [NEAR; 2], "{x} {y}");
        }
    }

    #[test]
    fn lakes_of_the_tiles_wait_until_the_look_from_afar_is_gone() {
        let tile = StreetTile::sample_with_water_in_the_east_and_a_road_down_the_west();
        let everywhere = TileId { source: Source::Streets, depth: 0, x: 0, y: 0 };
        let has_water = |zoom: f64| {
            let canvas = Canvas { view: View { center: [0.8, 0.5], zoom }, size: [8.0; 2], scale: 1.0 };
            let mut land = vec![255; 8 * 8];
            let nowhere = || PixelsToALine::nowhere_near([8, 8], 5.0);
            let mut borders = Borders { recognised: nowhere(), disputed: nowhere() };
            Streets::on(&canvas, &[(everywhere, &tile)], &mut land, &mut borders);
            land.contains(&0)
        };
        let Range { start, end } = ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR;
        assert_eq!([start, end * 0.99, end].map(has_water), [false, false, true]);
    }
}
