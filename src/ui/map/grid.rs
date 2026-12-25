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

fn degrees_in_words(degrees: i32, [minus, plus]: [&str; 2]) -> String {
    let belongs_to_both = degrees % 180 == 0;
    let half = match degrees {
        _ if belongs_to_both => "",
        ..0 => minus,
        _ => plus,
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
        let (camera, top) = (self.camera, self.top_of_the_figures);
        let [width, height] = camera.size;
        let corner = camera.point(camera.view, [LEFT_OF_THE_FIGURES, top]);
        let is_on_screen = |(at, _): &(Point, String)| {
            let [x, y] = camera.place_on_screen(*at);
            (LEFT_OF_THE_FIGURES..width - 84.0).contains(&x) && (top - 1.0..height - 150.0).contains(&y)
        };
        let along_the_top = self.meridians().map(|(lon, x)| {
            let at = [copy_nearest_to(camera.base.center[0], x), corner[1]];
            (at, degrees_in_words(lon, ["W", "E"]))
        });
        let along_the_top: Vec<_> = along_the_top.filter(is_on_screen).collect();
        let is_free = |(at, _): &(Point, String)| {
            let [x, y] = camera.place_on_screen(*at);
            along_the_top.iter().all(|(other, _)| {
                let [a, b] = camera.place_on_screen(*other);
                (x - a).abs() > ROOM_FOR_A_FIGURE[0] || (y - b).abs() > ROOM_FOR_A_FIGURE[1]
            })
        };
        let down_the_side = self.parallels().map(|(lat, y)| ([corner[0], y], degrees_in_words(lat, ["S", "N"])));
        let down_the_side: Vec<_> = down_the_side.filter(is_on_screen).filter(is_free).collect();
        let draw = |(at, words): &(Point, String)| {
            pinned(camera, *at).child(ink(*at).words(words, 11.0, 600.0).absolute(4.0, 1.0))
        };
        along_the_top.iter().chain(&down_the_side).map(draw).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_equator_and_the_date_line_belong_to_no_half() {
        let lon = |lon| degrees_in_words(lon, ["W", "E"]);
        assert_eq!([-180, -30, 0, 30].map(lon), ["180°", "30°W", "0°", "30°E"]);
    }
}
