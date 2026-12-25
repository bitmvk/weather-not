use super::camera::Camera;
use super::marks::{Ink, pinned};
use crate::map::world::{EVERY_COPY_IN_REACH, Point, View, copy_nearest_to, world};
use rune::{Color, El, LineCap, Shape};

const STEPS_IN_DEGREES: [i32; 5] = [1, 2, 5, 10, 30];
const LEAST_POINTS_BETWEEN_LINES: f64 = 84.0;
const LEFT_OF_THE_FIGURES: f32 = 12.0;
const ROOM_FOR_A_FIGURE: [f32; 2] = [34.0, 16.0];

pub struct Grid<'a> {
    pub camera: &'a Camera,
    pub top_of_the_figures: f32,
}

struct Figure {
    at: Point,
    words: String,
}

struct Halves {
    minus: &'static str,
    plus: &'static str,
}

fn degrees_in_words(degrees: i32, halves: Halves) -> String {
    let belongs_to_both = degrees % 180 == 0;
    let half = match degrees {
        _ if belongs_to_both => "",
        ..0 => halves.minus,
        _ => halves.plus,
    };
    format!("{}°{half}", degrees.abs())
}

impl Grid<'_> {
    fn step(&self) -> i32 {
        let points_for_a_degree = self.camera.base.zoom / 360.0;
        let has_room = |step: &i32| points_for_a_degree * f64::from(*step) > LEAST_POINTS_BETWEEN_LINES;
        let [.., widest] = STEPS_IN_DEGREES;
        STEPS_IN_DEGREES.into_iter().find(has_room).unwrap_or(widest)
    }

    fn meridians(&self) -> impl Iterator<Item = (i32, f64)> {
        (-180..180).step_by(self.step() as usize).map(|lon| (lon, world(f64::from(lon), 0.0)[0]))
    }

    fn parallels(&self) -> impl Iterator<Item = (i32, f64)> {
        let step = self.step();
        (-80..=80).filter(move |lat| lat % step == 0).map(|lat| (lat, world(0.0, f64::from(lat))[1]))
    }

    pub fn lines(&self, color: Color) -> Shape {
        const WIDTH: f32 = 0.8;
        let (View { center, zoom }, [width, height]) = (self.camera.base, self.camera.size);
        let mut shape = Shape::new();
        for (_, x) in self.meridians() {
            for turn in EVERY_COPY_IN_REACH {
                let from_middle = (copy_nearest_to(center[0], x) + turn - center[0]) * zoom;
                if from_middle.abs() < f64::from(width) * 0.75 {
                    let x = from_middle as f32 + width / 2.0;
                    shape = shape.segment([x, -0.25 * height], [x, 1.25 * height], WIDTH, LineCap::Butt, color);
                }
            }
        }
        for (_, y) in self.parallels() {
            let y = ((y - center[1]) * zoom) as f32 + height / 2.0;
            if (-0.25 * height..1.25 * height).contains(&y) {
                shape = shape.segment([-0.25 * width, y], [1.25 * width, y], WIDTH, LineCap::Butt, color);
            }
        }
        shape
    }

    pub fn figures(&self, ink: impl Fn(Point) -> Ink) -> Vec<El> {
        let corner = self.camera.point_on_screen([LEFT_OF_THE_FIGURES, self.top_of_the_figures]);
        let along_the_top = self.meridians().map(|(lon, x)| Figure {
            at: [copy_nearest_to(self.camera.base.center[0], x), corner[1]],
            words: degrees_in_words(lon, Halves { minus: "W", plus: "E" }),
        });
        let along_the_top: Vec<Figure> = along_the_top.filter(|figure| self.is_on_screen(figure)).collect();
        let down_the_side = self.parallels().map(|(lat, y)| Figure {
            at: [corner[0], y],
            words: degrees_in_words(lat, Halves { minus: "S", plus: "N" }),
        });
        let is_free = |figure: &Figure| along_the_top.iter().all(|other| !self.is_on(figure, other));
        let down_the_side: Vec<Figure> =
            down_the_side.filter(|figure| self.is_on_screen(figure) && is_free(figure)).collect();
        let draw = |Figure { at, words }: &Figure| {
            pinned(self.camera, *at).child(ink(*at).words(words, 11.0, 600.0).absolute(4.0, 1.0))
        };
        along_the_top.iter().chain(&down_the_side).map(draw).collect()
    }

    fn is_on_screen(&self, figure: &Figure) -> bool {
        let ([x, y], [width, height]) = (self.camera.place_on_screen(figure.at), self.camera.size);
        (LEFT_OF_THE_FIGURES..width - 84.0).contains(&x) && (self.top_of_the_figures - 1.0..height - 150.0).contains(&y)
    }

    fn is_on(&self, figure: &Figure, other: &Figure) -> bool {
        let [[x, y], [a, b]] = [figure, other].map(|figure| self.camera.place_on_screen(figure.at));
        let [width, height] = ROOM_FOR_A_FIGURE;
        (x - a).abs() <= width && (y - b).abs() <= height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_equator_and_the_date_line_belong_to_no_half() {
        let lon = |lon| degrees_in_words(lon, Halves { minus: "W", plus: "E" });
        assert_eq!([-180, -30, 0, 30].map(lon), ["180°", "30°W", "0°", "30°E"]);
    }
}
