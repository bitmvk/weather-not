//! What lies under the weather when it is not the dark map that is built in: square tiles of the
//! world, each a quarter of the one above it. Streets come from OpenFreeMap and photos from
//! VersaTiles. Neither needs a key.

use super::paint::Canvas;
use super::{Style, street};
use crate::net::{self, Error};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

/// Pixels along each side of a photo.
pub const SIDE: usize = 512;
const PHOTOS: &str = "https://tiles.versatiles.org/tiles/satellite-raster";
/// Says where this week's tiles are.
const STREETS: &str = "https://tiles.openfreemap.org/planet";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileId {
    pub style: Style,
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

pub enum Tile {
    /// Red, green and blue.
    Photo(Vec<u8>),
    Street(street::Tile),
    /// There is none this deep, so the one above it has to do.
    Nothing,
}

impl TileId {
    fn above(self) -> Option<TileId> {
        Some(TileId { z: self.z.checked_sub(1)?, x: self.x / 2, y: self.y / 2, ..self })
    }

    /// Its left and top edge in the world, and its size.
    pub fn place(self) -> ([f64; 2], f64) {
        let size = 0.5_f64.powi(i32::from(self.z));
        ([f64::from(self.x) * size, f64::from(self.y) * size], size)
    }

    /// The tiles that cover a canvas.
    pub fn covering(style: Style, canvas: &Canvas) -> Vec<TileId> {
        // Photos are shown close to their own size. Streets are drawn, so they are always sharp.
        let (points, deepest) = match style {
            Style::Night => return Vec::new(),
            Style::Street => (512.0, 14.0),
            Style::Satellite => (SIDE as f64 / f64::from(canvas.scale) * 1.4, 12.0),
        };
        let z = (canvas.view.zoom / points).log2().floor().clamp(0.0, deepest) as u8;
        let count = f64::from(1_u32 << z);
        let [left, top, right, bottom] = canvas.reach().map(|edge| (edge * count).floor());
        let rows = top.max(0.0) as u32..=bottom.min(count - 1.0).max(0.0) as u32;
        // No column twice when all of the world is on screen.
        let columns = (left as i64..=right as i64).take(1 << z);
        let column = |x: i64| x.rem_euclid(1 << z) as u32;
        columns.flat_map(|x| rows.clone().map(move |y| TileId { style, z, x: column(x), y })).collect()
    }

    /// Downloads it. Blocks, so call it from a background task.
    pub fn fetch(self) -> Result<Tile, Error> {
        let TileId { style, z, x, y } = self;
        let server = if style == Style::Street { streets()? } else { format!("{PHOTOS}/{{z}}/{{x}}/{{y}}") };
        let url = [("{z}", z.into()), ("{x}", x), ("{y}", y)]
            .iter()
            .fold(server, |url, (name, value)| url.replace(name, &value.to_string()));
        let file = match net::file(&url) {
            Ok(file) => file,
            Err(Error::NotCovered) => return Ok(Tile::Nothing),
            Err(error) => return Err(error),
        };
        if style == Style::Street { Ok(Tile::Street(street::Tile::read(&file))) } else { photo(&file) }
    }
}

/// The address of a street tile, with gaps for its place. It changes every week.
fn streets() -> Result<String, Error> {
    #[derive(Deserialize)]
    struct About {
        tiles: Vec<String>,
    }
    static ADDRESS: Mutex<Option<String>> = Mutex::new(None);
    if let Some(address) = ADDRESS.lock().ok().and_then(|address| address.clone()) {
        return Ok(address);
    }
    let about = net::get::<About>(STREETS)?.body;
    let address = about.tiles.into_iter().next().ok_or_else(|| Error::Bad("No street tiles".into()))?;
    if let Ok(mut known) = ADDRESS.lock() {
        *known = Some(address.clone());
    }
    Ok(address)
}

fn photo(file: &[u8]) -> Result<Tile, Error> {
    let bad = |error: image_webp::DecodingError| Error::Bad(error.to_string());
    let mut picture = image_webp::WebPDecoder::new(Cursor::new(file)).map_err(bad)?;
    let size = picture.dimensions();
    let mut pixels = vec![0; picture.output_buffer_size().unwrap_or(0)];
    picture.read_image(&mut pixels).map_err(bad)?;
    if size != (SIDE as u32, SIDE as u32) {
        return Err(Error::Bad("The photo has a new size".into()));
    }
    if picture.has_alpha() {
        pixels = pixels.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect();
    }
    Ok(Tile::Photo(pixels))
}

/// The tiles that are here.
#[derive(Default)]
pub struct Tiles(HashMap<TileId, Arc<Tile>>);

impl Tiles {
    /// Keeps a tile, and lets go of all that a canvas does not need once there are many.
    pub fn insert(&mut self, id: TileId, tile: Tile, wanted: &[TileId]) {
        if self.0.len() >= 60 {
            self.0.retain(|id, _| wanted.contains(id));
        }
        self.0.insert(id, Arc::new(tile));
    }

    pub fn contains(&self, id: TileId) -> bool {
        self.0.contains_key(&id)
    }

    /// The best there is for each of these places, with the coarsest first.
    pub fn best(&self, wanted: &[TileId]) -> Vec<(TileId, Arc<Tile>)> {
        let mut best: Vec<(TileId, Arc<Tile>)> = Vec::new();
        for &id in wanted {
            let mut line = std::iter::successors(Some(id), |id| id.above());
            let found = line.find_map(|id| {
                let tile = self.0.get(&id).filter(|tile| !matches!(***tile, Tile::Nothing))?;
                Some((id, tile.clone()))
            });
            if let Some(found) = found.filter(|(id, _)| best.iter().all(|(other, _)| other != id)) {
                best.push(found);
            }
        }
        best.sort_by_key(|(id, _)| id.z);
        best
    }
}

#[cfg(test)]
mod tests {
    use super::super::paint::{View, world};
    use super::*;

    #[test]
    fn covers_the_screen_once() {
        let canvas =
            |zoom: f64| Canvas { view: View { center: world(179.0, 10.0), zoom }, size: [540.0, 1040.0], scale: 2.0 };
        for style in [Style::Street, Style::Satellite] {
            for zoom in [360.0, 9000.0, 900_000.0] {
                let tiles = TileId::covering(style, &canvas(zoom));
                let mut once = tiles.clone();
                once.sort_by_key(|id| (id.x, id.y));
                once.dedup();
                assert!(once.len() == tiles.len() && (1..=24).contains(&tiles.len()), "{style:?} {zoom}: {tiles:?}");
            }
        }
        // Both sides of the date line.
        let columns: Vec<u32> = TileId::covering(Style::Street, &canvas(9000.0)).iter().map(|id| id.x).collect();
        assert!(columns.contains(&15) && columns.contains(&0));
        assert!(TileId::covering(Style::Night, &canvas(9000.0)).is_empty());
    }

    #[test]
    fn a_missing_tile_leaves_the_one_above() {
        let id = |z, x, y| TileId { style: Style::Satellite, z, x, y };
        let mut tiles = Tiles::default();
        tiles.insert(id(3, 2, 2), Tile::Photo(Vec::new()), &[]);
        tiles.insert(id(4, 5, 5), Tile::Photo(Vec::new()), &[]);
        tiles.insert(id(4, 5, 4), Tile::Nothing, &[]);
        let best: Vec<TileId> = tiles.best(&[id(4, 5, 5), id(4, 5, 4), id(4, 4, 4)]).iter().map(|b| b.0).collect();
        assert_eq!(best, [id(3, 2, 2), id(4, 5, 5)]);
    }
}
