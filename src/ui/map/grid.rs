use super::camera::Camera;
use super::marks::write;
use crate::map::look::Lettering;
use crate::map::world::{EVERY_COPY_IN_REACH, Point, copy_nearest_to, world};
use rune::{Color, El, LineCap, Live, Shape, el};
use std::cell::{Cell, RefCell};

const STEPS_IN_DEGREES: [i32; 5] = [1, 2, 5, 10, 30];
const LEAST_POINTS_BETWEEN_LINES: f64 = 84.0;
const LEAST_POINTS_BETWEEN_FIGURES: f64 = 44.0;
const SCREENS_DRAWN_AROUND_THE_MIDDLE: f32 = 1.5;
const LEFT_OF_THE_FIGURES: f32 = 12.0;
const RIGHT_OF_THE_FIGURES: f32 = 84.0;
const BELOW_THE_FIGURES: f32 = 150.0;
const ROOM_FOR_A_FIGURE: [f32; 2] = [34.0, 16.0];

#[derive(Clone, Copy)]
enum Line {
    Meridian { x: f64 },
    Parallel { y: f64 },
}

struct Figure {
    line: Line,
    degrees: i32,
    offset: Live<[f32; 2]>,
    opacity: Live<f32>,
}

#[derive(Default)]
pub struct Grid {
    figures: RefCell<Vec<Figure>>,
    top_of_the_figures: Cell<f32>,
}

fn step(zoom: f64, least_points_between: f64) -> i32 {
    let points_for_a_degree = zoom / 360.0;
    let has_room = |step: &i32| points_for_a_degree * f64::from(*step) > least_points_between;
    let [.., widest] = STEPS_IN_DEGREES;
    STEPS_IN_DEGREES.into_iter().find(has_room).unwrap_or(widest)
}

fn step_of_the_lines(camera: &Camera) -> i32 {
    step(camera.base.zoom, LEAST_POINTS_BETWEEN_LINES)
}

fn step_of_the_figures(camera: &Camera) -> i32 {
    step(camera.view.zoom, LEAST_POINTS_BETWEEN_FIGURES).max(step_of_the_lines(camera))
}

fn lines_on_the_page(camera: &Camera) -> Vec<(i32, Line)> {
    let step = step_of_the_lines(camera);
    let is_drawn = |line: &Line| {
        let (from_the_middle, length) = match line {
            Line::Meridian { x } => (x - camera.base.center[0], camera.size[0]),
            Line::Parallel { y } => (y - camera.base.center[1], camera.size[1]),
        };
        (from_the_middle * camera.base.zoom).abs() < f64::from(length * SCREENS_DRAWN_AROUND_THE_MIDDLE)
    };
    let meridians = (-180..180).step_by(step as usize).flat_map(|lon| {
        let x = copy_nearest_to(camera.base.center[0], world(f64::from(lon), 0.0)[0]);
        EVERY_COPY_IN_REACH.map(|turn| (lon, Line::Meridian { x: x + turn }))
    });
    let parallels =
        (-80..=80).filter(|lat| lat % step == 0).map(|lat| (lat, Line::Parallel { y: world(0.0, f64::from(lat))[1] }));
    meridians.chain(parallels).filter(|(_, line)| is_drawn(line)).collect()
}

pub fn lines(camera: &Camera, color: Color) -> Shape {
    const WIDTH: f32 = 0.8;
    let [center_x, center_y] = camera.base.center;
    let [[left, right], [top, bottom]] = camera.size.map(|length| {
        let beyond = (SCREENS_DRAWN_AROUND_THE_MIDDLE - 0.5) * length;
        [-beyond, length + beyond]
    });
    lines_on_the_page(camera).into_iter().fold(Shape::new(), |shape, (_, line)| {
        let [from, to] = match line {
            Line::Meridian { x } => {
                let [x, _] = camera.place_of_this_copy_on_page([x, center_y]);
                [[x, top], [x, bottom]]
            }
            Line::Parallel { y } => {
                let [_, y] = camera.place_of_this_copy_on_page([center_x, y]);
                [[left, y], [right, y]]
            }
        };
        shape.segment(from, to, WIDTH, LineCap::Butt, color)
    })
}

fn degrees_in_words(degrees: i32, [minus, plus]: [&str; 2]) -> String {
    let belongs_to_both = degrees % 180 == 0;
    let half = match degrees {
        _ if belongs_to_both => "",
        ..0 => minus,
        _ => plus,
    };
    format!("{}°{half}", degrees.abs())
}

fn opacity_with_room_of(points: f32) -> f32 {
    const POINTS_TO_FADE_IN: f32 = 12.0;
    (points / POINTS_TO_FADE_IN).clamp(0.0, 1.0)
}

fn room_between([x, y]: [f32; 2], [a, b]: [f32; 2]) -> f32 {
    let [width, height] = ROOM_FOR_A_FIGURE;
    ((x - a).abs() - width).max((y - b).abs() - height)
}

impl Figure {
    fn words(&self) -> String {
        match self.line {
            Line::Meridian { .. } => degrees_in_words(self.degrees, ["W", "E"]),
            Line::Parallel { .. } => degrees_in_words(self.degrees, ["S", "N"]),
        }
    }

    fn place_on_screen(&self, camera: &Camera, top: f32) -> [f32; 2] {
        let on_screen = |at| camera.on_screen_from_page(camera.place_of_this_copy_on_page(at));
        let [center_x, center_y] = camera.base.center;
        match self.line {
            Line::Meridian { x } => [on_screen([x, center_y])[0], top],
            Line::Parallel { y } => [LEFT_OF_THE_FIGURES, on_screen([center_x, y])[1]],
        }
    }

    fn room_to_the_edges(&self, camera: &Camera, top: f32) -> f32 {
        let ([x, y], [width, height]) = (self.place_on_screen(camera, top), camera.size);
        match self.line {
            Line::Meridian { .. } => (x - LEFT_OF_THE_FIGURES).min(width - RIGHT_OF_THE_FIGURES - x),
            Line::Parallel { .. } => (y - top).min(height - BELOW_THE_FIGURES - y),
        }
    }
}

impl Grid {
    pub fn lay_out_figures(&self, camera: &Camera, top: f32, letters: impl Fn(Point) -> &'static Lettering) -> Vec<El> {
        let new = |(degrees, line)| Figure { line, degrees, offset: Live::new([0.0; 2]), opacity: Live::new(0.0) };
        self.figures.replace(lines_on_the_page(camera).into_iter().map(new).collect());
        self.top_of_the_figures.set(top);
        self.follow(camera);
        let draw = |figure: &Figure| {
            let letters = letters(camera.point_on_screen(figure.place_on_screen(camera, top)));
            let words = write(letters, &figure.words(), 11.0, 600.0).absolute(4.0, 1.0);
            let at_the_edge = el().absolute(0.0, 0.0).size(1.0, 1.0).live_offset(&figure.offset);
            at_the_edge.live_opacity(&figure.opacity).child(words)
        };
        self.figures.borrow().iter().map(draw).collect()
    }

    #[cfg(test)]
    pub fn has_figures_on_screen(&self) -> bool {
        self.figures.borrow().iter().any(|figure| figure.opacity.get() > 0.0)
    }

    pub fn follow(&self, camera: &Camera) {
        let top = self.top_of_the_figures.get();
        let step = step_of_the_figures(camera);
        let figures = self.figures.borrow();
        let mut along_the_top = Vec::new();
        for figure in figures.iter() {
            let place = figure.place_on_screen(camera, top);
            let has_its_turn = figure.degrees % step == 0;
            let room_to_the_edges = figure.room_to_the_edges(camera, top);
            let is_shown = has_its_turn && room_to_the_edges > 0.0;
            let room = match figure.line {
                Line::Meridian { .. } => {
                    along_the_top.extend(is_shown.then_some(place));
                    room_to_the_edges
                }
                Line::Parallel { .. } => {
                    along_the_top.iter().map(|other| room_between(place, *other)).fold(room_to_the_edges, f32::min)
                }
            };
            figure.offset.snap(place);
            figure.opacity.snap(if is_shown { opacity_with_room_of(room) } else { 0.0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::world::View;

    const SCREEN: [f32; 2] = [360.0, 800.0];
    const TOP: f32 = 60.0;

    fn laid_out_at(zoom: f64) -> (Camera, Grid) {
        let mut camera = Camera::new([0.49, 0.31], 52_000.0);
        camera.set_size(SCREEN);
        camera.jump(View { zoom, ..camera.view });
        camera.rebase(camera.view);
        let grid = Grid::default();
        grid.lay_out_figures(&camera, TOP, |_| crate::map::Style::Night.lettering());
        (camera, grid)
    }

    fn shown(grid: &Grid) -> Vec<(String, [f32; 2])> {
        let figures = grid.figures.borrow();
        let shown = figures.iter().filter(|figure| figure.opacity.get() > 0.0);
        shown.map(|figure| (figure.words(), figure.offset.get())).collect()
    }

    #[test]
    fn figures_stay_at_the_edges_and_on_their_lines_while_the_map_is_panned_and_zoomed() {
        let (mut camera, grid) = laid_out_at(9000.0);
        for frame in 0..60 {
            camera.pan([2.0, -3.0]);
            camera.zoom(if frame < 30 { 1.02 } else { 0.97 }, [200.0, 300.0]);
            grid.follow(&camera);
            let figures = grid.figures.borrow();
            let shown = figures.iter().filter(|figure| figure.opacity.get() > 0.0);
            let (along_the_top, down_the_side): (Vec<_>, Vec<_>) =
                shown.partition(|figure| matches!(figure.line, Line::Meridian { .. }));
            assert!(!along_the_top.is_empty() && !down_the_side.is_empty(), "frame {frame}");
            for figure in along_the_top {
                let [x, y] = figure.offset.get();
                let [x_of_the_line, _] = camera.place_on_screen(world(f64::from(figure.degrees), 0.0));
                assert!(y == TOP && (x - x_of_the_line).abs() < 0.1, "{} in frame {frame}", figure.words());
            }
            for figure in down_the_side {
                let [x, y] = figure.offset.get();
                let [_, y_of_the_line] = camera.place_on_screen(world(0.0, f64::from(figure.degrees)));
                let is_on_its_line = (y - y_of_the_line).abs() < 0.1;
                assert!(x == LEFT_OF_THE_FIGURES && is_on_its_line, "{} in frame {frame}", figure.words());
            }
        }
    }

    #[test]
    fn figures_never_lie_on_each_other_however_far_the_map_is_zoomed_out() {
        let (mut camera, grid) = laid_out_at(20_000.0);
        while camera.view.zoom > SCREEN[0].into() {
            camera.zoom(0.95, [180.0, 400.0]);
            grid.follow(&camera);
            let shown = shown(&grid);
            for (i, (words, place)) in shown.iter().enumerate() {
                let others = &shown[i + 1..];
                assert!(others.iter().all(|(_, other)| room_between(*place, *other) > 0.0), "{words}");
            }
        }
    }

    #[test]
    fn the_equator_and_the_date_line_belong_to_no_half() {
        let lon = |lon| degrees_in_words(lon, ["W", "E"]);
        assert_eq!([-180, -30, 0, 30].map(lon), ["180°", "30°W", "0°", "30°E"]);
    }
}
