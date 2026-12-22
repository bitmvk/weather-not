//! Wind that can be seen to blow: drops that drift with it over the map, each with a tail.
//!
//! They are drawn as one live shape, so nothing on the page is built again while they move.

use super::camera::Camera;
use super::palette::Rgb;
use crate::map::Moment;
use crate::map::paint::{View, blow};
use rune::{LineCap, LiveShape, Shape};

/// Between two drops, in points.
const APART: f32 = 17.0;
/// Points kept of a tail, which are most of what the wind costs, and the seconds between two of them.
const TAIL: usize = 4;
const BEAT: f32 = 0.16;
/// How far off the screen a drop may be.
const ROOM: f32 = 30.0;

struct Drop {
    /// Where it has been on the page, with the newest first.
    tail: [[f32; 2]; TAIL],
    age: f32,
    life: f32,
}

#[derive(Default)]
pub struct Breeze {
    pub shape: LiveShape,
    drops: Vec<Drop>,
    /// Since the tails last grew.
    since: f32,
    seed: u32,
}

impl Breeze {
    /// From 0 to 1.
    fn random(&mut self) -> f32 {
        // Marsaglia's xorshift.
        let mut n = self.seed.max(1);
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        self.seed = n;
        (n >> 8) as f32 / (1 << 24) as f32
    }

    pub fn is_empty(&self) -> bool {
        self.drops.is_empty()
    }

    pub fn clear(&mut self) {
        if !self.drops.is_empty() {
            self.drops.clear();
            self.shape.set(Shape::new());
        }
    }

    /// Where the drops are.
    #[cfg(test)]
    pub fn places(&self) -> Vec<[f32; 2]> {
        self.drops.iter().map(|drop| drop.tail[0]).collect()
    }

    /// Keeps the drops over their ground when the page is built around another view.
    pub fn follow(&mut self, from: View, to: View, size: [f32; 2]) {
        let ratio = (to.zoom / from.zoom) as f32;
        let mut moved = std::array::from_fn::<f64, 2, _>(|i| from.center[i] - to.center[i]);
        // The world goes on past its edge.
        moved[0] -= moved[0].round();
        for drop in &mut self.drops {
            for at in &mut drop.tail {
                *at = std::array::from_fn(|i| {
                    let middle = size[i] / 2.0;
                    (at[i] - middle) * ratio + (moved[i] * to.zoom) as f32 + middle
                });
            }
        }
    }

    /// Moves every drop on for some seconds and draws them.
    pub fn advance(&mut self, passed: f32, camera: &Camera, wind: &Moment, ink: Rgb) {
        let ([dx, dy], scale) = (camera.offset.get(), camera.scale.get());
        // What the screen shows of the page.
        let corner = [-dx / scale, -dy / scale];
        let size = camera.size.map(|v| v / scale);
        let count = (size[0] * size[1] / (APART / scale).powi(2)) as usize;
        self.drops.truncate(count);
        while self.drops.len() < count {
            let drop = self.fresh(corner, size);
            // Not all at once.
            let age = self.random() * drop.life;
            self.drops.push(Drop { age, ..drop });
        }
        self.since += passed;
        let grows = self.since >= BEAT;
        if grows {
            self.since %= BEAT;
        }
        let mut drops = std::mem::take(&mut self.drops);
        for drop in &mut drops {
            drop.age += passed;
            let is_out = (0..2).any(|i| {
                let at = drop.tail[0][i] - corner[i];
                at < -ROOM || at > size[i] + ROOM
            });
            let at = camera.unplace(drop.tail[0]);
            // Past the poles there is only space.
            let is_out = is_out || !(0.0..1.0).contains(&at[1]);
            if drop.age > drop.life || is_out {
                *drop = self.fresh(corner, size);
                continue;
            }
            if grows {
                drop.tail.copy_within(..TAIL - 1, 1);
            }
            let [east, north] = blow(wind, at);
            // Strong wind is faster, but not by so much that it cannot be followed.
            let speed = east.hypot(north).max(0.01);
            let step = 7.5 * speed.powf(0.8) / speed * passed / scale;
            drop.tail[0][0] += east * step;
            drop.tail[0][1] -= north * step;
        }
        self.drops = drops;
        self.draw(ink, scale);
    }

    fn fresh(&mut self, corner: [f32; 2], size: [f32; 2]) -> Drop {
        let at = std::array::from_fn(|i| corner[i] - ROOM + self.random() * (size[i] + 2.0 * ROOM));
        Drop { tail: [at; TAIL], age: 0.0, life: 1.5 + 2.5 * self.random() }
    }

    fn draw(&self, ink: Rgb, scale: f32) {
        self.shape.update(|mut shape| {
            for drop in &self.drops {
                // They come and go softly.
                let fade = (drop.age / 0.4).min((drop.life - drop.age) / 0.5).clamp(0.0, 1.0);
                for (i, pair) in drop.tail.windows(2).enumerate() {
                    let part = 1.0 - i as f32 / (TAIL - 1) as f32;
                    let color = ink.alpha(0.75 * fade * part);
                    shape = shape.segment(pair[0], pair[1], (0.7 + 0.8 * part) / scale, LineCap::Butt, color);
                }
            }
            shape
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_stay_over_their_ground() {
        let mut camera = Camera::new([0.98, 0.3], 1e6);
        camera.size = [360.0, 800.0];
        let mut breeze = Breeze::default();
        let drop = breeze.fresh([0.0; 2], camera.size);
        breeze.drops.push(drop);
        let was = camera.unplace(breeze.drops[0].tail[0]);
        let (from, to) = (camera.base, View { center: [1.01, 0.31], zoom: 14_000.0 });
        camera.rebase(to);
        breeze.follow(from, camera.base, camera.size);
        let is = camera.unplace(breeze.drops[0].tail[0]);
        // The view went over the date line, where the world starts again.
        let across = (was[0] - is[0]) - (was[0] - is[0]).round();
        assert!(across.abs() < 1e-5 && (was[1] - is[1]).abs() < 1e-5, "{was:?} {is:?}");
    }
}
