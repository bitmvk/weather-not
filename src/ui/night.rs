//! The side of the world that the sun does not shine on, over the map: darker, and with a line where
//! the sun rises and sets.
//!
//! It is one live shape, as the wind is. So it moves with every frame while time goes by, and does
//! not wait for the next picture of the weather.

use super::camera::Camera;
use super::palette::rgb;
use crate::map::Style;
use crate::map::paint::{self, View};
use crate::map::sun::Dusk;
use rune::{LineCap, LiveShape, Shape};

/// How dark it is.
const DARK: f32 = 0.46;
/// Some light is left on the side of the day. This is how far it reaches, in points, and in how many
/// steps it fades.
const GLOW: f32 = 22.0;
const STEPS: usize = 8;
/// How far off the screen it is still drawn.
const ROOM: f32 = 30.0;

/// What it was last drawn for.
type Seen = (i64, View, View, Style);

#[derive(Default)]
pub struct Night {
    pub shape: LiveShape,
    seen: Option<Seen>,
}

impl Night {
    pub fn clear(&mut self) {
        if self.seen.take().is_some() {
            self.shape.set(Shape::new());
        }
    }

    /// Draws it for a time, unless it is there already.
    pub fn draw(&mut self, time: i64, camera: &Camera, style: Style) {
        let seen = Some((time, camera.base, camera.view, style));
        if self.seen == seen {
            return;
        }
        self.seen = seen;
        let (base, scale, offset) = (camera.base, camera.scale.get(), camera.offset.get());
        // What the screen shows of the page.
        let [left, top] = [0, 1].map(|i| (-ROOM - offset[i]) / scale);
        let [right, bottom] = [0, 1].map(|i| (camera.size[i] + ROOM - offset[i]) / scale);
        let place = |i: usize, v: f64| ((v - base.center[i]) * base.zoom) as f32 + camera.size[i] / 2.0;

        let dusk = Dusk::new(time, (camera.view.zoom / 8.0).clamp(90.0, 1440.0) as usize);
        // The world ends there, or the screen does.
        let end = if dusk.is_north { place(1, 0.0).max(top) } else { place(1, 1.0).min(bottom) };
        let held = |y: f32| if dusk.is_north { y.max(end) } else { y.min(end) };
        let mut dark = Vec::new();
        let mut glow: [Vec<[f32; 2]>; STEPS] = Default::default();
        let mut line = Vec::new();
        let world_x = |x: f32| base.center[0] + f64::from(x - camera.size[0] / 2.0) / base.zoom;
        let first = dusk.line[0][0];
        for turn in (world_x(left) - first).floor() as i64..=(world_x(right) - first).floor() as i64 {
            let points: Vec<[f32; 2]> =
                dusk.line.iter().map(|at| [place(0, at[0] + turn as f64), place(1, at[1])]).collect();
            // To the side of the day.
            let away = |i: usize| {
                let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(points.len() - 1)]);
                let ([x, y], long) = ([b[0] - a[0], b[1] - a[1]], (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6));
                let side = if dusk.is_north { 1.0 } else { -1.0 } / long;
                [-y * side, x * side]
            };
            for i in 0..points.len() - 1 {
                let (a, b) = (points[i], points[i + 1]);
                if b[0] < left || a[0] > right {
                    continue;
                }
                let quad = |a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]| [a, b, c, a, c, d];
                dark.extend(quad([a[0], held(a[1])], [b[0], held(b[1])], [b[0], end], [a[0], end]));
                let is_seen = a[1].max(b[1]) > top && a[1].min(b[1]) < bottom;
                // On an equinox it goes over the poles, which are past the end of the map.
                let is_on_map = [i, i + 1].iter().any(|&i| (1e-6..1.0 - 1e-6).contains(&dusk.line[i][1]));
                if !is_seen || !is_on_map {
                    continue;
                }
                line.push([a, b]);
                let (from, to) = (away(i), away(i + 1));
                for (step, glow) in glow.iter_mut().enumerate() {
                    let at = |at: [f32; 2], away: [f32; 2], step: usize| {
                        let far = GLOW * step as f32 / STEPS as f32 / scale;
                        [at[0] + away[0] * far, at[1] + away[1] * far]
                    };
                    glow.extend(quad(at(a, from, step), at(b, to, step), at(b, to, step + 1), at(a, from, step + 1)));
                }
            }
        }
        let ink = paint::dusk(style);
        let mut shape = Shape::new().triangles(dark, [rgb(0x040916).alpha(DARK)]);
        for (step, glow) in glow.into_iter().enumerate() {
            let left = 1.0 - (step as f32 + 0.5) / STEPS as f32;
            shape = shape.triangles(glow, [ink.alpha(0.3 * left * left)]);
        }
        for [a, b] in line {
            shape = shape.segment(a, b, 1.6 / scale, LineCap::Butt, ink.into());
        }
        self.shape.set(shape);
    }
}
