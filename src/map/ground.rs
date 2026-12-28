use super::Style;
use super::land::{DEEPEST_ZOOM_THAT_COASTS_ARE_FINE_ENOUGH_FOR, Land, Town};
use super::look::{FURTHEST_A_LOOK_SEES_IN_POINTS, Facts, Terrain, facts};
use super::street::{self, StreetColors, StreetTile};
use super::tiles::{PHOTO_SIDE, Placed, Tile, TileId};
use super::world::{Canvas, Square};
use crate::ui::palette::Rgb;
use std::ops::Range;
use tiny_skia::PixmapMut;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    PictureWithOutlines,
    PictureWithoutOutlines,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub canvas: Canvas,
    pub style: Style,
    pub tiles: Vec<TileId>,
    pub finish: Finish,
}

pub struct Ground {
    pub site: Site,
    pub(super) drawn: Drawn,
}

pub(super) enum Drawn {
    Picture { base: Vec<[u8; 4]>, outlines: Option<Outlines> },
    Facts(Facts),
}

pub(super) struct Outlines {
    pub cover: Vec<u8>,
    pub color: Rgb,
    pub strength: f32,
}

impl Drawn {
    fn cut(&self, width: usize, part: &[Range<usize>; 2]) -> Drawn {
        match self {
            Drawn::Picture { base, outlines } => {
                let outlines = outlines.as_ref();
                let outlines = outlines.map(|all| Outlines { cover: cut(&all.cover, width, part), ..*all });
                Drawn::Picture { base: cut(base, width, part), outlines }
            }
            Drawn::Facts(Facts { land, streets }) => {
                let streets = streets.as_ref().map(|streets| cut(streets, width, part));
                Drawn::Facts(Facts { land: cut(land, width, part), streets })
            }
        }
    }
}

fn cut<T: Copy>(pixels: &[T], width: usize, [columns, rows]: &[Range<usize>; 2]) -> Vec<T> {
    rows.clone().flat_map(|y| &pixels[y * width..][columns.clone()]).copied().collect()
}

impl Ground {
    pub fn new(site: Site, tiles: &[Placed]) -> Ground {
        let everywhere = site.canvas.pixels().map(|v| 0..v as usize);
        Ground { drawn: draw(&site, tiles, everywhere), site }
    }

    pub fn drawn_at_once(sites: Vec<Site>, tiles: &[Placed]) -> Vec<Ground> {
        let Some(first) = sites.first() else { return Vec::new() };
        let canvases = sites.iter().map(|site| site.canvas);
        let shown = Canvas::around_all(canvases.clone(), 0.0);
        let canvas = Canvas::around_all(canvases, FURTHEST_A_LOOK_SEES_IN_POINTS);
        let ids = tiles.iter().map(|(id, _)| *id).collect();
        let all = draw(&Site { canvas, tiles: ids, ..first.clone() }, tiles, canvas.pixels_of(&shown));
        let width = shown.pixels()[0] as usize;
        let part = |site: Site| Ground { drawn: all.cut(width, &shown.pixels_of(&site.canvas)), site };
        sites.into_iter().map(part).collect()
    }
}

fn draw(site: &Site, tiles: &[Placed], shown: [Range<usize>; 2]) -> Drawn {
    assert!(tiles.iter().map(|(id, _)| id).eq(&site.tiles), "a ground is drawn with the tiles of its site");
    let land = Land::on(&site.canvas);
    let streets = street_tiles(tiles);
    match site.style {
        Style::Designed(_) => {
            Drawn::Facts(facts(&Terrain::new(&site.canvas, &land, &streets, shown), site.canvas.view.zoom))
        }
        style => {
            let mut base = flat_ground(&land, style);
            if let Style::Street(colors) = style {
                draw_streets(&mut base, &site.canvas, &streets, colors);
            }
            draw_photos(&mut base, &site.canvas, tiles);
            let outlines = coasts_and_borders(&land, site);
            Drawn::Picture { base, outlines }.cut(site.canvas.pixels()[0] as usize, &shown)
        }
    }
}

fn flat_ground(land: &Land, style: Style) -> Vec<[u8; 4]> {
    let (water_color, land_color) = (style.water(), style.land());
    let colors: [[u8; 4]; 256] = std::array::from_fn(|cover| {
        let [r, g, b] = water_color.mix(land_color, cover as f32 / 255.0).0.map(|v| (v * 255.0) as u8);
        [r, g, b, 255]
    });
    land.cover().iter().map(|&cover| colors[usize::from(cover)]).collect()
}

fn coasts_and_borders(land: &Land, site: &Site) -> Option<Outlines> {
    let is_too_deep_for_our_coasts = site.canvas.view.zoom > DEEPEST_ZOOM_THAT_COASTS_ARE_FINE_ENOUGH_FOR;
    let has_finer_coasts = is_too_deep_for_our_coasts && (site.style == Style::Satellite || !site.tiles.is_empty());
    match site.style.coasts_and_borders() {
        Some((color, strength)) if site.finish == Finish::PictureWithOutlines && !has_finer_coasts => {
            Some(Outlines { cover: land.coasts_and_borders(), color, strength })
        }
        _ => None,
    }
}

fn street_tiles(tiles: &[Placed]) -> Vec<(TileId, &StreetTile)> {
    let of_streets = tiles.iter().filter_map(|(id, tile)| match &**tile {
        Tile::Street(streets) => Some((*id, streets)),
        Tile::Photo(_) | Tile::NotThisDeep => None,
    });
    of_streets.collect()
}

pub fn towns_on(tiles: &[Placed]) -> Option<Vec<Town>> {
    let mut towns: Vec<Town> = street_tiles(tiles).iter().flat_map(|(id, tile)| tile.towns(*id)).collect();
    towns.sort_by_key(|town| town.rank_from_largest);
    let has_towns_from_this_far = !towns.is_empty();
    has_towns_from_this_far.then_some(towns)
}

fn draw_streets(base: &mut [[u8; 4]], canvas: &Canvas, streets: &[(TileId, &StreetTile)], colors: &StreetColors) {
    let [width, height] = canvas.pixels();
    let mut picture = PixmapMut::from_bytes(base.as_flattened_mut(), width, height).expect("a map has a size");
    street::draw_from_the_coarsest(&mut picture, canvas, streets, colors);
}

fn draw_photos(base: &mut [[u8; 4]], canvas: &Canvas, tiles: &[Placed]) {
    for (id, tile) in tiles {
        if let Tile::Photo(photo) = &**tile {
            draw_photo(base, canvas, id.square(), photo);
        }
    }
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
        let site = Site { canvas, style: Style::Satellite, tiles, finish: Finish::PictureWithoutOutlines };
        let ground = Ground::new(site, &[(north_west_quarter_up_to_greenwich, red)]);
        let Drawn::Picture { base, .. } = ground.drawn else { panic!("a photo is a picture") };
        let red_at = |lon: f64| {
            let [x, y] = canvas.pixel(world(lon, 56.0)).map(|v| v as usize);
            base[y * 360 + x][0]
        };
        assert!(red_at(-10.0) >= 199 && red_at(1.5) < 100, "{} {}", red_at(-10.0), red_at(1.5));
    }
}
