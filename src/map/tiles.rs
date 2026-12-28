use super::street::StreetTile;
use super::world::{Canvas, Edges, Square, View};
use super::{Style, webp};
use crate::net::{self, Error};
use crate::weather::DAY;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

pub const PHOTO_SIDE: usize = 512;
const PHOTOS: &str = "https://tiles.versatiles.org/tiles/satellite-raster/{z}/{x}/{y}";
const ABOUT_STREETS: &str = "https://tiles.openfreemap.org/planet";
const A_WEEKLY_STREET_ADDRESS_IS_GOOD_FOR: Duration = Duration::from_secs(DAY as u64);
const STREET_POINTS: f64 = 512.0;
const PHOTO_IS_STRETCHED_BY: f64 = 1.4;
const MOST_KEPT: usize = 60;

pub fn street_depth(view: &View) -> f64 {
    (view.zoom / STREET_POINTS).log2()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Streets,
    Photos,
}

impl Source {
    pub fn credit_owed_on_the_map(self) -> &'static str {
        match self {
            Source::Streets => "OpenFreeMap © OpenMapTiles, data from OpenStreetMap",
            Source::Photos => "VersaTiles, Copernicus Sentinel-2, NASA",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileId {
    pub source: Source,
    pub depth: u8,
    pub x: u32,
    pub y: u32,
}

pub enum Tile {
    Photo(Vec<u8>),
    Street(StreetTile),
    NotThisDeep,
}

impl TileId {
    fn above(self) -> Option<TileId> {
        Some(TileId { depth: self.depth.checked_sub(1)?, x: self.x / 2, y: self.y / 2, ..self })
    }

    pub fn square(self) -> Square {
        let side = 0.5_f64.powi(i32::from(self.depth));
        Square { corner: [f64::from(self.x) * side, f64::from(self.y) * side], side }
    }

    pub fn covering(style: Style, canvas: &Canvas) -> Vec<TileId> {
        let Some(source) = style.source_of_tiles(canvas.view.zoom) else { return Vec::new() };
        let (depth, deepest) = match source {
            Source::Streets => (street_depth(&canvas.view), 14.0),
            Source::Photos => {
                let points = PHOTO_SIDE as f64 / f64::from(canvas.scale) * PHOTO_IS_STRETCHED_BY;
                ((canvas.view.zoom / points).log2(), 12.0)
            }
        };
        let depth = depth.floor().clamp(0.0, deepest) as u8;
        let across = 1_u32 << depth;
        let tile = |edge: f64| (edge * f64::from(across)).floor();
        let Edges { left, top, right, bottom } = canvas.edges();
        let rows = tile(top).max(0.0) as u32..=tile(bottom).min(f64::from(across - 1)).max(0.0) as u32;
        let columns_once_around = (tile(left) as i64..=tile(right) as i64).take(across as usize);
        columns_once_around
            .map(|x| x.rem_euclid(i64::from(across)) as u32)
            .flat_map(|x| rows.clone().map(move |y| TileId { source, depth, x, y }))
            .collect()
    }

    pub fn fetch(self) -> Result<Tile, Error> {
        let address = match self.source {
            Source::Photos => PHOTOS.to_owned(),
            Source::Streets => street_address()?,
        };
        let place = [("{z}", self.depth.into()), ("{x}", self.x), ("{y}", self.y)];
        let url = place.iter().fold(address, |url, (gap, number)| url.replace(gap, &number.to_string()));
        match (net::file(&url), self.source) {
            (Ok(file), Source::Photos) => photo(&file),
            (Ok(file), Source::Streets) => Ok(Tile::Street(StreetTile::read(&file))),
            (Err(Error::NotCovered), _) => Ok(Tile::NotThisDeep),
            (Err(error), _) => Err(error),
        }
    }
}

fn street_address() -> Result<String, Error> {
    #[derive(Deserialize)]
    struct About {
        tiles: Vec<String>,
    }
    static KNOWN: Mutex<Option<(String, SystemTime)>> = Mutex::new(None);
    let known = || KNOWN.lock().expect("nothing panics while it holds the address");
    let is_good = |since: &SystemTime| since.elapsed().is_ok_and(|age| age < A_WEEKLY_STREET_ADDRESS_IS_GOOD_FOR);
    if let Some((address, _)) = known().as_ref().filter(|(_, since)| is_good(since)) {
        return Ok(address.clone());
    }
    let about = net::get::<About>(ABOUT_STREETS)?.body;
    let address = about.tiles.into_iter().next().ok_or_else(|| Error::Bad("No street tiles".into()))?;
    *known() = Some((address.clone(), SystemTime::now()));
    Ok(address)
}

fn photo(file: &[u8]) -> Result<Tile, Error> {
    let webp::Picture { width, height, channels, mut bytes } = webp::unpack(file)?;
    if [width, height] != [PHOTO_SIDE; 2] {
        return Err(Error::Bad("The photo has a new size".into()));
    }
    if channels == 4 {
        bytes = bytes.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect();
    }
    Ok(Tile::Photo(bytes))
}

pub type Placed = (TileId, Arc<Tile>);

#[derive(Default)]
pub struct Tiles {
    here: HashMap<TileId, Arc<Tile>>,
    changes: usize,
}

impl Tiles {
    pub fn fetch_the_best(style: Style, canvas: &Canvas) -> (Vec<Placed>, Vec<(TileId, Error)>) {
        let (wanted, mut tiles, mut failed) = (TileId::covering(style, canvas), Tiles::default(), Vec::new());
        for &id in &wanted {
            match id.fetch() {
                Ok(tile) => tiles.insert(id, tile, &wanted),
                Err(error) => failed.push((id, error)),
            }
        }
        (tiles.best_from_the_coarsest(&wanted), failed)
    }

    pub fn changes(&self) -> usize {
        self.changes
    }

    pub fn insert(&mut self, id: TileId, tile: Tile, wanted: &[TileId]) {
        if self.here.len() >= MOST_KEPT {
            self.here.retain(|id, _| wanted.contains(id));
        }
        self.here.insert(id, Arc::new(tile));
        self.changes += 1;
    }

    pub fn contains(&self, id: TileId) -> bool {
        self.here.contains_key(&id)
    }

    pub fn best_from_the_coarsest(&self, wanted: &[TileId]) -> Vec<Placed> {
        let mut best: Vec<Placed> = Vec::new();
        for &id in wanted {
            let mut upwards = std::iter::successors(Some(id), |id| id.above());
            let found = upwards.find_map(|id| {
                let tile = self.here.get(&id).filter(|tile| !matches!(***tile, Tile::NotThisDeep))?;
                Some((id, tile.clone()))
            });
            best.extend(found.filter(|(id, _)| best.iter().all(|(other, _)| other != id)));
        }
        best.sort_by_key(|(id, _)| id.depth);
        best
    }
}

#[cfg(test)]
mod tests {
    use super::super::world::world;
    use super::*;
    use crate::map::STREETS_BY_DAY;

    #[test]
    fn covers_the_screen_once() {
        let near_the_date_line = world(179.0, 10.0);
        let canvas =
            |zoom| Canvas { view: View { center: near_the_date_line, zoom }, size: [540.0, 1040.0], scale: 2.0 };
        for style in [Style::Street(&STREETS_BY_DAY), Style::Satellite] {
            for zoom in [360.0, 9000.0, 900_000.0] {
                let tiles = TileId::covering(style, &canvas(zoom));
                let mut once = tiles.clone();
                once.sort_by_key(|id| (id.x, id.y));
                once.dedup();
                assert!(once.len() == tiles.len() && (1..=24).contains(&tiles.len()), "{style:?} {zoom}: {tiles:?}");
            }
        }
        let columns: Vec<u32> =
            TileId::covering(Style::Street(&STREETS_BY_DAY), &canvas(9000.0)).iter().map(|id| id.x).collect();
        assert!(columns.contains(&15) && columns.contains(&0), "both sides of the date line");
        assert!(TileId::covering(Style::Night, &canvas(9000.0)).is_empty());
    }

    #[test]
    fn a_missing_tile_leaves_the_one_above() {
        let id = |depth, x, y| TileId { source: Source::Photos, depth, x, y };
        let mut tiles = Tiles::default();
        tiles.insert(id(3, 2, 2), Tile::Photo(Vec::new()), &[]);
        tiles.insert(id(4, 5, 5), Tile::Photo(Vec::new()), &[]);
        tiles.insert(id(4, 5, 4), Tile::NotThisDeep, &[]);
        let best = tiles.best_from_the_coarsest(&[id(4, 5, 5), id(4, 5, 4), id(4, 4, 4)]);
        assert_eq!(best.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [id(3, 2, 2), id(4, 5, 5)]);
    }
}
