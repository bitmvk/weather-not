use super::{Feature, StreetColors, StreetTile};
use crate::map::look::{Borders, PixelsToALine};
use crate::map::outline::{Ends, Outline};
use crate::map::style::LEAST_ZOOM_WITH_THE_WATER_OF_THE_STREETS;
use crate::map::tiles::{TileId, street_depth};
use crate::map::world::{Canvas, Square};
use crate::ui::palette::Rgb;
use std::collections::BTreeSet;
use tiny_skia::{Color, FillRule, IntSize, LineCap, LineJoin, Mask, Paint, Path, PixmapMut, Rect, Stroke, Transform};

const EDGES_OF_A_ROAD: f32 = 1.2;

enum Shape {
    Area,
    Line { width: f32 },
    Road { width: f32, has_edges: bool },
}

fn shape(feature: Feature, depth: f32) -> Shape {
    const NEVER: f32 = f32::INFINITY;
    let width_from_depth_12 = |width: f32, least: f32| (width * 1.5_f32.powf(depth - 12.0)).max(least);
    let line = |width: f32| Shape::Line { width };
    let road =
        |width: f32, least_depth_with_edges: f32| Shape::Road { width, has_edges: depth >= least_depth_with_edges };
    match feature {
        Feature::Town
        | Feature::Wood
        | Feature::Grass
        | Feature::Sand
        | Feature::Ice
        | Feature::Park
        | Feature::Water
        | Feature::Airport
        | Feature::Building => Shape::Area,
        Feature::River => line(width_from_depth_12(1.2, 0.5)),
        Feature::Rail => line(width_from_depth_12(0.8, 0.4)),
        Feature::Border => line(1.0),
        Feature::Path => road(width_from_depth_12(0.4, 0.4), NEVER),
        Feature::Street => road(width_from_depth_12(1.1, 0.4), 12.5),
        Feature::Side => road(width_from_depth_12(2.2, 0.5), 10.5),
        Feature::Main => road(width_from_depth_12(3.2, 0.5), 8.5),
        Feature::Motorway => road(width_from_depth_12(3.8, 0.7), 7.0),
    }
}

fn paint(color: Rgb) -> Paint<'static> {
    let [r, g, b] = color.0;
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba(r, g, b, 1.0).expect("a colour goes from 0 to 1"));
    paint
}

pub fn draw_from_the_coarsest(
    picture: &mut PixmapMut,
    canvas: &Canvas,
    tiles: &[(TileId, &StreetTile)],
    colors: &StreetColors,
) {
    for tiles_of_one_depth in tiles.chunk_by(|(a, _), (b, _)| a.depth == b.depth) {
        clear(picture, canvas, tiles_of_one_depth, colors.land);
        draw(picture, canvas, tiles_of_one_depth, colors);
    }
}

fn grounds(canvas: &Canvas, tiles: &[(TileId, &StreetTile)]) -> impl Iterator<Item = Rect> {
    let corners = tiles.iter().flat_map(|(id, _)| canvas.corner_pixels_of_copies(id.square()));
    corners.filter_map(|[[x0, y0], [x1, y1]]| Rect::from_ltrb(x0.floor(), y0.floor(), x1.ceil(), y1.ceil()))
}

fn clear(picture: &mut PixmapMut, canvas: &Canvas, tiles: &[(TileId, &StreetTile)], land: Rgb) {
    for ground in grounds(canvas, tiles) {
        picture.fill_rect(ground, &paint(land), Transform::identity(), None);
    }
}

fn draw(picture: &mut PixmapMut, canvas: &Canvas, tiles: &[(TileId, &StreetTile)], colors: &StreetColors) {
    let depth = street_depth(&canvas.view) as f32;
    let mut roads_over_all_edges = Vec::new();
    let from_the_bottom_up: BTreeSet<Feature> =
        tiles.iter().flat_map(|(_, tile)| tile.shapes.keys().copied()).collect();
    for feature in from_the_bottom_up {
        let paths = |ends: Ends| -> Vec<Path> {
            let shapes = tiles.iter().filter_map(|(id, tile)| Some((id.square(), tile.shapes.get(&feature)?)));
            shapes.filter_map(|(square, shapes)| outline(canvas, square, shapes, ends)).collect()
        };
        let color = colors.of(feature);
        match shape(feature, depth) {
            Shape::Area => {
                for path in paths(Ends::Closed) {
                    picture.fill_path(&path, &paint(color), FillRule::EvenOdd, Transform::identity(), None);
                }
            }
            Shape::Line { width } => stroke(picture, canvas, &paths(Ends::Open), width, color),
            Shape::Road { width, has_edges } => {
                let paths = paths(Ends::Open);
                if has_edges {
                    stroke(picture, canvas, &paths, width + EDGES_OF_A_ROAD, colors.edge_of(feature));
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
                let (path, rule) = match shape(*feature, depth) {
                    Shape::Area => (outline(Ends::Closed), FillRule::EvenOdd),
                    Shape::Line { width } | Shape::Road { width, .. } => {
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
