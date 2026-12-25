use super::camera::Camera;
use crate::map::Style;
use crate::map::dusk::Dusk;
use crate::map::world::View;
use crate::ui::palette::rgb;
use crate::units::UnixSeconds;
use crate::weather::sun::Sun;
use rune::{LineCap, LiveShape, Shape};

const SHADE_STRENGTH: f32 = 0.46;
const GLOW_REACH: f32 = 22.0;
const GLOW_STEPS: usize = 8;
const GLOW_STRENGTH: f32 = 0.3;
const LINE_WIDTH: f32 = 1.6;
const ROOM_AROUND_THE_SCREEN: f32 = 30.0;
const POLES_ARE_WITHIN: f64 = 1e-6;

type Triangles = Vec<[f32; 2]>;

#[derive(PartialEq)]
struct DrawnFor {
    time: UnixSeconds,
    base: View,
    view: View,
    size: [f32; 2],
    style: Style,
}

#[derive(Default)]
pub struct Night {
    pub shape: LiveShape,
    drawn_for: Option<DrawnFor>,
}

impl Night {
    pub fn clear(&mut self) {
        if self.drawn_for.take().is_some() {
            self.shape.set(Shape::new());
        }
    }

    pub fn draw(&mut self, time: UnixSeconds, camera: &Camera, style: Style) {
        let wanted = Some(DrawnFor { time, base: camera.base, view: camera.view, size: camera.size, style });
        if self.drawn_for != wanted {
            self.drawn_for = wanted;
            self.shape.set(shape(time, camera, style));
        }
    }
}

fn shape(time: UnixSeconds, camera: &Camera, style: Style) -> Shape {
    let (base, scale, offset) = (camera.base, camera.scale.get(), camera.offset.get());
    let [left, top] = [0, 1].map(|i| (-ROOM_AROUND_THE_SCREEN - offset[i]) / scale);
    let [right, bottom] = [0, 1].map(|i| (camera.size[i] + ROOM_AROUND_THE_SCREEN - offset[i]) / scale);
    let on_page = |i: usize, v: f64| ((v - base.center[i]) * base.zoom) as f32 + camera.size[i] / 2.0;

    let steps = (camera.view.zoom / 8.0).clamp(90.0, 1440.0) as usize;
    let Dusk { line_from_west_to_east, is_night_to_the_north } = Dusk::new(&Sun::at(time), steps);
    let end_of_the_night = if is_night_to_the_north { on_page(1, 0.0).max(top) } else { on_page(1, 1.0).min(bottom) };
    let held = |y: f32| if is_night_to_the_north { y.max(end_of_the_night) } else { y.min(end_of_the_night) };

    let mut shade = Triangles::new();
    let mut glow: [Triangles; GLOW_STEPS] = Default::default();
    let mut line = Vec::new();
    let turn_at = |x: f32| {
        let in_the_world = base.center[0] + f64::from(x - camera.size[0] / 2.0) / base.zoom;
        (in_the_world - line_from_west_to_east[0][0]).floor() as i64
    };
    for turn in turn_at(left)..=turn_at(right) {
        let points: Vec<[f32; 2]> =
            line_from_west_to_east.iter().map(|at| [on_page(0, at[0] + turn as f64), on_page(1, at[1])]).collect();
        let towards_the_day = |i: usize| {
            let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(points.len() - 1)]);
            let ([x, y], long) = ([b[0] - a[0], b[1] - a[1]], (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6));
            let side = if is_night_to_the_north { 1.0 } else { -1.0 } / long;
            [-y * side, x * side]
        };
        for i in 0..points.len() - 1 {
            let (a, b) = (points[i], points[i + 1]);
            if b[0] < left || a[0] > right {
                continue;
            }
            shade.extend(quad(
                [a[0], held(a[1])],
                [b[0], held(b[1])],
                [b[0], end_of_the_night],
                [a[0], end_of_the_night],
            ));
            let is_on_screen = a[1].max(b[1]) > top && a[1].min(b[1]) < bottom;
            let is_on_map = line_from_west_to_east[i..=i + 1]
                .iter()
                .any(|at| (POLES_ARE_WITHIN..1.0 - POLES_ARE_WITHIN).contains(&at[1]));
            if !is_on_screen || !is_on_map {
                continue;
            }
            line.push([a, b]);
            let (from, to) = (towards_the_day(i), towards_the_day(i + 1));
            for (step, glow) in glow.iter_mut().enumerate() {
                let out = |at: [f32; 2], away: [f32; 2], step: usize| {
                    let far = GLOW_REACH * step as f32 / GLOW_STEPS as f32 / scale;
                    [at[0] + away[0] * far, at[1] + away[1] * far]
                };
                glow.extend(quad(out(a, from, step), out(b, to, step), out(b, to, step + 1), out(a, from, step + 1)));
            }
        }
    }

    let ink = style.dusk();
    let mut shape = Shape::new().triangles(shade, [rgb(0x040916).alpha(SHADE_STRENGTH)]);
    for (step, glow) in glow.into_iter().enumerate() {
        let left = 1.0 - (step as f32 + 0.5) / GLOW_STEPS as f32;
        shape = shape.triangles(glow, [ink.alpha(GLOW_STRENGTH * left * left)]);
    }
    for [a, b] in line {
        shape = shape.segment(a, b, LINE_WIDTH / scale, LineCap::Butt, ink.into());
    }
    shape
}

fn quad(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> [[f32; 2]; 6] {
    [a, b, c, a, c, d]
}
