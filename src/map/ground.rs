use super::Style;
use super::land::{DEEPEST_ZOOM_THAT_COASTS_ARE_FINE_ENOUGH_FOR, Land, Town};
use super::street;
use super::tiles::{PHOTO_SIDE, Placed, Tile, TileId};
use super::world::{Canvas, Square};
use tiny_skia::{IntSize, Pixmap};

#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub canvas: Canvas,
    pub style: Style,
    pub tiles: Vec<TileId>,
    pub has_outlines: bool,
}

impl Site {
    fn has_finer_coasts_than_ours(&self) -> bool {
        let is_deep = self.canvas.view.zoom > DEEPEST_ZOOM_THAT_COASTS_ARE_FINE_ENOUGH_FOR;
        is_deep && (self.style == Style::Satellite || !self.tiles.is_empty())
    }
}

pub struct Ground {
    pub site: Site,
    pub towns_of_tiles: Option<Vec<Town>>,
    pub(super) base: Vec<[u8; 4]>,
    pub(super) outlines: Option<Vec<u8>>,
}

impl Ground {
    pub fn new(site: Site, tiles: &[Placed]) -> Ground {
        assert!(tiles.iter().map(|(id, _)| id).eq(&site.tiles), "a ground is drawn with the tiles of its site");
        let land = Land::on(&site.canvas);
        let mut base = land_and_water(&land.cover(), site.style);
        let mut towns_of_tiles = None;
        match site.style {
            Style::Night => {}
            Style::Street => towns_of_tiles = draw_streets(&mut base, &site.canvas, tiles),
            Style::Satellite => {
                for (id, tile) in tiles {
                    if let Tile::Photo(photo) = &**tile {
                        draw_photo(&mut base, &site.canvas, id.square(), photo);
                    }
                }
            }
        }
        let outlines = (site.has_outlines && !site.has_finer_coasts_than_ours()).then(|| land.coasts_and_borders());
        Ground { site, towns_of_tiles, base, outlines }
    }
}

fn land_and_water(land_cover: &[u8], style: Style) -> Vec<[u8; 4]> {
    let (water, land) = (style.water(), style.land());
    let colors: [[u8; 4]; 256] = std::array::from_fn(|cover| {
        let [r, g, b] = water.mix(land, cover as f32 / 255.0).0.map(|v| (v * 255.0) as u8);
        [r, g, b, 255]
    });
    land_cover.iter().map(|&cover| colors[usize::from(cover)]).collect()
}

fn draw_streets(base: &mut Vec<[u8; 4]>, canvas: &Canvas, tiles: &[Placed]) -> Option<Vec<Town>> {
    let streets: Vec<_> = tiles
        .iter()
        .filter_map(|(id, tile)| if let Tile::Street(streets) = &**tile { Some((*id, streets)) } else { None })
        .collect();
    let [width, height] = canvas.pixels();
    let bytes = std::mem::take(base).into_flattened();
    let picture = IntSize::from_wh(width, height).and_then(|size| Pixmap::from_vec(bytes, size));
    let mut picture = picture.expect("a map has a size");
    street::draw_from_the_coarsest(&mut picture, canvas, &streets);
    *base = picture.data().as_chunks::<4>().0.to_vec();
    let mut towns: Vec<Town> = streets.iter().flat_map(|(id, tile)| tile.towns(*id)).collect();
    towns.sort_by_key(|town| town.rank_from_largest);
    let has_towns_from_this_far = !towns.is_empty();
    has_towns_from_this_far.then_some(towns)
}

struct Between {
    first: usize,
    next: usize,
    part_of_next_in_256: u32,
}

impl Between {
    fn pixel_middles(pixel: i32, from: f32, to: f32) -> Between {
        let last = PHOTO_SIDE - 1;
        let at = ((pixel as f32 + 0.5 - from) / (to - from) * PHOTO_SIDE as f32 - 0.5).clamp(0.0, last as f32);
        Between {
            first: at as usize,
            next: (at as usize + 1).min(last),
            part_of_next_in_256: (at.fract() * 256.0) as u32,
        }
    }

    fn mix(&self, value: impl Fn(usize) -> u32) -> u32 {
        value(self.first) * (256 - self.part_of_next_in_256) + value(self.next) * self.part_of_next_in_256
    }
}

fn draw_photo(base: &mut [[u8; 4]], canvas: &Canvas, square: Square, photo: &[u8]) {
    let (photo, _) = photo.as_chunks::<3>();
    let [width, height] = canvas.pixels().map(|v| v as i32);
    for [[x0, y0], [x1, y1]] in canvas.corner_pixels_of_copies(square) {
        let on_canvas =
            |from: f32, to: f32, end: i32| (from.round() as i32).clamp(0, end)..(to.round() as i32).clamp(0, end);
        let columns = on_canvas(x0, x1, width);
        let across: Vec<Between> = columns.clone().map(|x| Between::pixel_middles(x, x0, x1)).collect();
        for y in on_canvas(y0, y1, height) {
            let down = Between::pixel_middles(y, y0, y1);
            let line = &mut base[(y * width + columns.start) as usize..];
            for (pixel, across) in line.iter_mut().zip(&across) {
                for channel in 0..3 {
                    let value = |x: usize, y: usize| u32::from(photo[y * PHOTO_SIDE + x][channel]);
                    pixel[channel] = (down.mix(|y| across.mix(|x| value(x, y))) >> 16) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tiles::Source;
    use super::super::world::{View, world};
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_photo_lands_on_its_place() {
        let view = View { center: world(-4.25, 55.86), zoom: 9000.0 };
        let canvas = Canvas { view, size: [360.0, 400.0], scale: 1.0 };
        let red = Arc::new(Tile::Photo([200, 30, 20].repeat(PHOTO_SIDE * PHOTO_SIDE)));
        let north_west_quarter_up_to_greenwich = TileId { source: Source::Photos, depth: 1, x: 0, y: 0 };
        let tiles = vec![north_west_quarter_up_to_greenwich];
        let site = Site { canvas, style: Style::Satellite, tiles, has_outlines: false };
        let ground = Ground::new(site, &[(north_west_quarter_up_to_greenwich, red)]);
        let red_at = |lon: f64| {
            let [x, y] = canvas.pixel(world(lon, 56.0)).map(|v| v as usize);
            ground.base[y * 360 + x][0]
        };
        assert!(red_at(-10.0) >= 199 && red_at(1.5) < 100, "{} {}", red_at(-10.0), red_at(1.5));
    }
}
