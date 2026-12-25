use super::{Feature, Shape, StreetTile};
use crate::map::Style;
use crate::map::outline::{Ends, Outline};
use crate::map::tiles::{TileId, street_depth};
use crate::map::world::{Canvas, Square};
use crate::ui::palette::{Rgb, rgb};
use std::collections::BTreeSet;
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PixmapMut, Rect, Stroke, Transform};

const EDGES_OF_A_ROAD: f32 = 1.2;

enum Look {
    Area(Rgb),
    Line { width: f32, color: Rgb },
    Road { width: f32, color: Rgb, edge: Option<Rgb> },
}

fn look(feature: Feature, depth: f32) -> Look {
    const GROWS_BY: f32 = 1.5;
    let width_from_depth_12 = |width: f32, least: f32| (width * GROWS_BY.powf(depth - 12.0)).max(least);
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

fn clear(picture: &mut PixmapMut, canvas: &Canvas, tiles: &[(TileId, &StreetTile)]) {
    for [[x0, y0], [x1, y1]] in tiles.iter().flat_map(|(id, _)| canvas.corner_pixels_of_copies(id.square())) {
        if let Some(ground) = Rect::from_ltrb(x0.floor(), y0.floor(), x1.ceil(), y1.ceil()) {
            picture.fill_rect(ground, &paint(Style::Street.land()), Transform::identity(), None);
        }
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

fn stroke(picture: &mut PixmapMut, canvas: &Canvas, paths: &[Path], width: f32, color: Rgb) {
    let (line_cap, line_join) = (LineCap::Round, LineJoin::Round);
    let stroke = Stroke { width: width * canvas.scale, line_cap, line_join, ..Stroke::default() };
    for path in paths {
        picture.stroke_path(path, &paint(color), &stroke, Transform::identity(), None);
    }
}

fn outline(canvas: &Canvas, square: Square, shapes: &[Shape], ends: Ends) -> Option<Path> {
    let [right_edge, bottom_edge] = canvas.pixels().map(|v| v as f32);
    let side = (square.side * canvas.view.zoom) as f32 * canvas.scale;
    let mut outline = Outline::new(ends);
    for [[x0, y0], _] in canvas.corner_pixels_of_copies(square) {
        let is_far_off = |start: f32, end: f32| start > end + side || start + side < -side;
        if !is_far_off(x0, right_edge) && !is_far_off(y0, bottom_edge) {
            shapes.iter().for_each(|shape| outline.add(shape.iter().map(|[x, y]| [x0 + x * side, y0 + y * side])));
        }
    }
    outline.finish()
}
