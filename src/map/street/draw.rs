use super::{Feature, StreetTile};
use crate::map::look::{Borders, PixelsToALine};
use crate::map::outline::{Ends, Outline};
use crate::map::style::{LEAST_ZOOM_WITH_THE_WATER_OF_THE_STREETS, Style};
use crate::map::tiles::{TileId, street_depth};
use crate::map::world::{Canvas, Square};
use crate::ui::palette::{Rgb, rgb};
use std::collections::BTreeSet;
use tiny_skia::{Color, FillRule, IntSize, LineCap, LineJoin, Mask, Paint, Path, PixmapMut, Rect, Stroke, Transform};

const EDGES_OF_A_ROAD: f32 = 1.2;

enum Look {
    Area(Rgb),
    Line { width: f32, color: Rgb },
    Road { width: f32, color: Rgb, edge: Option<Rgb> },
}

fn look(feature: Feature, depth: f32) -> Look {
    let width_from_depth_12 = |width: f32, least: f32| (width * 1.5_f32.powf(depth - 12.0)).max(least);
    let edge_from = |least_depth: f32, color: u32| (depth >= least_depth).then_some(rgb(color));
    let road = |width: f32, color: u32, edge: Option<Rgb>| Look::Road { width, color: rgb(color), edge };
    match feature {
        Feature::Town => Look::Area(rgb(0xE9E4DC)),
        Feature::Wood => Look::Area(rgb(0xCFE2BE)),
        Feature::Grass => Look::Area(rgb(0xDDEACB)),
        Feature::Sand => Look::Area(rgb(0xF3EACB)),
        Feature::Ice => Look::Area(rgb(0xF5FAFC)),
        Feature::Park => Look::Area(rgb(0xCDE5BC)),
        Feature::Water => Look::Area(Style::Street.water()),
        Feature::River => Look::Line { width: width_from_depth_12(1.2, 0.5), color: Style::Street.water() },
        Feature::Airport => Look::Area(rgb(0xE3E1E6)),
        Feature::Building => Look::Area(rgb(0xDFD8CE)),
        Feature::Rail => Look::Line { width: width_from_depth_12(0.8, 0.4), color: rgb(0xC3BFC4) },
        Feature::Path => road(width_from_depth_12(0.4, 0.4), 0xE3DACB, None),
        Feature::Street => road(width_from_depth_12(1.1, 0.4), 0xFFFFFF, edge_from(12.5, 0xDAD5CB)),
        Feature::Side => road(width_from_depth_12(2.2, 0.5), 0xFFFFFF, edge_from(10.5, 0xD3CCBF)),
        Feature::Main => road(width_from_depth_12(3.2, 0.5), 0xFBE6A8, edge_from(8.5, 0xDFC583)),
        Feature::Motorway => road(width_from_depth_12(3.8, 0.7), 0xF6C177, edge_from(7.0, 0xDB9F57)),
        Feature::Border => Look::Line { width: 1.0, color: rgb(0x9A8FA6) },
    }
}

fn paint(color: Rgb) -> Paint<'static> {
    let [r, g, b] = color.0;
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba(r, g, b, 1.0).expect("a colour goes from 0 to 1"));
    paint
}

pub fn draw_from_the_coarsest(picture: &mut PixmapMut, canvas: &Canvas, tiles: &[(TileId, &StreetTile)]) {
    for tiles_of_one_depth in tiles.chunk_by(|(a, _), (b, _)| a.depth == b.depth) {
        clear(picture, canvas, tiles_of_one_depth);
        draw(picture, canvas, tiles_of_one_depth);
    }
}

fn grounds(canvas: &Canvas, tiles: &[(TileId, &StreetTile)]) -> impl Iterator<Item = Rect> {
    let corners = tiles.iter().flat_map(|(id, _)| canvas.corner_pixels_of_copies(id.square()));
    corners.filter_map(|[[x0, y0], [x1, y1]]| Rect::from_ltrb(x0.floor(), y0.floor(), x1.ceil(), y1.ceil()))
}

fn clear(picture: &mut PixmapMut, canvas: &Canvas, tiles: &[(TileId, &StreetTile)]) {
    for ground in grounds(canvas, tiles) {
        picture.fill_rect(ground, &paint(Style::Street.land()), Transform::identity(), None);
    }
}

fn draw(picture: &mut PixmapMut, canvas: &Canvas, tiles: &[(TileId, &StreetTile)]) {
    let depth = street_depth(&canvas.view) as f32;
    let mut roads_over_all_edges = Vec::new();
    let from_the_bottom_up: BTreeSet<Feature> =
        tiles.iter().flat_map(|(_, tile)| tile.shapes.keys().copied()).collect();
    for feature in from_the_bottom_up {
        let paths = |ends: Ends| -> Vec<Path> {
            let shapes = tiles.iter().filter_map(|(id, tile)| Some((id.square(), tile.shapes.get(&feature)?)));
            shapes.filter_map(|(square, shapes)| outline(canvas, square, shapes, ends)).collect()
        };
        match look(feature, depth) {
            Look::Area(color) => {
                for path in paths(Ends::Closed) {
                    picture.fill_path(&path, &paint(color), FillRule::EvenOdd, Transform::identity(), None);
                }
            }
            Look::Line { width, color } => stroke(picture, canvas, &paths(Ends::Open), width, color),
            Look::Road { width, color, edge } => {
                let paths = paths(Ends::Open);
                if let Some(edge) = edge {
                    stroke(picture, canvas, &paths, width + EDGES_OF_A_ROAD, edge);
                }
                roads_over_all_edges.push((paths, width, color));
            }
        }
    }
    for (paths, width, color) in roads_over_all_edges {
        stroke(picture, canvas, &paths, width, color);
    }
}

fn pen(canvas: &Canvas, width: f32) -> Stroke {
    let (line_cap, line_join) = (LineCap::Round, LineJoin::Round);
    Stroke { width: width * canvas.scale, line_cap, line_join, ..Stroke::default() }
}

fn stroke(picture: &mut PixmapMut, canvas: &Canvas, paths: &[Path], width: f32, color: Rgb) {
    for path in paths {
        picture.stroke_path(path, &paint(color), &pen(canvas, width), Transform::identity(), None);
    }
}

pub struct Streets {
    pub green: Vec<u8>,
    pub built: Vec<u8>,
    pub small: Vec<u8>,
    pub side: Vec<u8>,
    pub main: Vec<u8>,
    pub motorway: Vec<u8>,
}

impl Streets {
    pub fn on(canvas: &Canvas, tiles: &[(TileId, &StreetTile)], land: &mut [u8], borders: &mut Borders) -> Streets {
        let nothing = || vec![0; land.len()];
        let sheets = [
            (nothing(), &[Feature::Wood, Feature::Park, Feature::Grass][..]),
            (nothing(), &[Feature::Town, Feature::Airport]),
            (nothing(), &[Feature::Street]),
            (nothing(), &[Feature::Side]),
            (nothing(), &[Feature::Main]),
            (nothing(), &[Feature::Motorway]),
        ];
        let [green, built, small, side, main, motorway] = std::thread::scope(|scope| {
            let drawn =
                sheets.map(|(below, features)| scope.spawn(|| cover_from_the_coarsest(below, features, canvas, tiles)));
            if canvas.view.zoom >= LEAST_ZOOM_WITH_THE_WATER_OF_THE_STREETS {
                let sea = land.iter().map(|land| u8::MAX - land).collect();
                let water = cover_from_the_coarsest(sea, &[Feature::Water, Feature::River], canvas, tiles);
                land.iter_mut().zip(water).for_each(|(land, water)| *land = u8::MAX - water);
            }
            drawn.map(|sheet| sheet.join().expect("a sheet of the streets"))
        });
        draw_borders_from_the_coarsest(borders, canvas, tiles);
        Streets { green, built, small, side, main, motorway }
    }
}

fn cover_from_the_coarsest(
    below: Vec<u8>,
    features: &[Feature],
    canvas: &Canvas,
    tiles: &[(TileId, &StreetTile)],
) -> Vec<u8> {
    let [width, height] = canvas.pixels();
    let size = IntSize::from_wh(width, height).expect("a map has a size");
    let mut cover = Mask::from_vec(below, size).expect("a cover as large as the map");
    let depth = street_depth(&canvas.view) as f32;
    for tiles_of_one_depth in tiles.chunk_by(|(a, _), (b, _)| a.depth == b.depth) {
        const NOT_COVERED: u8 = 0;
        grounds(canvas, tiles_of_one_depth)
            .for_each(|ground| fill(cover.data_mut(), [width, height], ground, NOT_COVERED));
        for feature in features {
            for (id, tile) in tiles_of_one_depth {
                let Some(shapes) = tile.shapes.get(feature) else { continue };
                let outline = |ends: Ends| outline(canvas, id.square(), shapes, ends);
                let (path, rule) = match look(*feature, depth) {
                    Look::Area(_) => (outline(Ends::Closed), FillRule::EvenOdd),
                    Look::Line { width, .. } | Look::Road { width, .. } => {
                        let line = outline(Ends::Open).and_then(|path| path.stroke(&pen(canvas, width), 1.0));
                        (line, FillRule::Winding)
                    }
                };
                if let Some(path) = path {
                    cover.fill_path(&path, rule, true, Transform::identity());
                }
            }
        }
    }
    cover.take()
}

fn draw_borders_from_the_coarsest(borders: &mut Borders, canvas: &Canvas, tiles: &[(TileId, &StreetTile)]) {
    let size = canvas.pixels();
    for tiles_of_one_depth in tiles.chunk_by(|(a, _), (b, _)| a.depth == b.depth) {
        for ground in grounds(canvas, tiles_of_one_depth) {
            for pixels in [&mut borders.recognised, &mut borders.disputed] {
                fill(pixels.values_mut(), size, ground, PixelsToALine::OUT_OF_REACH);
            }
        }
        for (id, tile) in tiles_of_one_depth {
            let shapes = tile.shapes.get(&Feature::Border);
            let path = shapes.and_then(|shapes| outline(canvas, id.square(), shapes, Ends::Open));
            path.iter().for_each(|path| borders.recognised.come_near(path));
        }
    }
}

fn fill<T: Copy>(pixels: &mut [T], [width, height]: [u32; 2], ground: Rect, value: T) {
    let (width, height) = (width as usize, height as usize);
    let columns = (ground.left().max(0.0) as usize).min(width)..(ground.right().max(0.0) as usize).min(width);
    let rows = (ground.top().max(0.0) as usize).min(height)..(ground.bottom().max(0.0) as usize).min(height);
    for row in pixels.chunks_exact_mut(width).take(rows.end).skip(rows.start) {
        row[columns.clone()].fill(value);
    }
}

fn outline(canvas: &Canvas, square: Square, shapes: &[Vec<[f32; 2]>], ends: Ends) -> Option<Path> {
    let [right_edge, bottom_edge] = canvas.pixels().map(f64::from);
    let side = square.side * canvas.view.zoom * f64::from(canvas.scale);
    let mut outline = Outline::new(ends);
    for [[x0, y0], _] in canvas.exact_corner_pixels_of_copies(square) {
        let is_far_off = |start: f64, end: f64| start > end + side || start + side < -side;
        if !is_far_off(x0, right_edge) && !is_far_off(y0, bottom_edge) {
            let pixel = |[x, y]: &[f32; 2]| [x0 + f64::from(*x) * side, y0 + f64::from(*y) * side];
            shapes.iter().for_each(|shape| outline.add(shape.iter().map(pixel)));
        }
    }
    outline.finish()
}
