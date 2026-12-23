//! Wind that can be seen to blow: drops that drift with it over the map, each with a tail. They can
//! also stand still, as in a photo of them.
//!
//! They are drawn as one live shape, so nothing on the page is built again while they move.

use super::camera::Camera;
use super::palette::Rgb;
use crate::map::Moment;
use crate::map::paint::{Canvas, View, blow};
use rune::{LineCap, LiveShape, Shape};

/// Between two drops, in points.
const APART: f32 = 18.0;
/// Points kept of a tail, which are most of what the wind costs, and the seconds between two of
/// them.
const TAIL: usize = 4;
const BEAT: f32 = 0.24;
/// How old a tail's end is, in seconds. The oldest point is past it, so a tail never gets shorter
/// or longer at once when that point goes.
const LONG: f32 = BEAT * (TAIL - 2) as f32;
/// How far off the screen a drop may be.
const ROOM: f32 = 20.0;
/// Where winds meet or the map was zoomed out, drops gather. No more than this many stay in a
/// square of this size, in points.
const CROWD: u8 = 6;
const SQUARE: f32 = 30.0;
/// Points a second on the screen for every metre a second.
const PACE: f32 = 6.0;

/// The wind over a picture, worked out ahead so that a drop finds its own at once.
pub struct Flow {
    size: [f32; 2],
    across: usize,
    /// In m/s to the right and down, row by row. Not a number past the poles.
    cells: Vec<[f32; 2]>,
}

impl Flow {
    /// Between two values, in points.
    const CELL: f32 = 8.0;

    /// This takes a while, so call it from a background task.
    pub fn new(canvas: &Canvas, wind: &Moment) -> Flow {
        let [across, down] = canvas.size.map(|v| (v / Flow::CELL).ceil() as usize + 1);
        let [left, top, ..] = canvas.reach();
        let place = |i: usize| f64::from(i as f32 * Flow::CELL) / canvas.view.zoom;
        let cell = |i: usize| {
            let at = [left + place(i % across), top + place(i / across)];
            if !(0.0..=1.0).contains(&at[1]) {
                return [f32::NAN; 2];
            }
            let [east, north] = blow(wind, at);
            [east, -north]
        };
        Flow { size: canvas.size, across, cells: (0..across * down).map(cell).collect() }
    }

    /// The wind at a place on the page, if there is any.
    pub fn at(&self, page: [f32; 2], screen: [f32; 2]) -> Option<[f32; 2]> {
        let [x, y] = std::array::from_fn(|i| (page[i] + (self.size[i] - screen[i]) / 2.0) / Flow::CELL);
        if x < 0.0 || y < 0.0 || x as usize + 1 >= self.across {
            return None;
        }
        let i = y as usize * self.across + x as usize;
        let [above, below] = [self.cells.get(i..i + 2)?, self.cells.get(i + self.across..i + self.across + 2)?];
        let (right, down) = (x.fract(), y.fract());
        let wind = std::array::from_fn(|k| {
            let [a, b] = [above, below].map(|row| row[0][k] + (row[1][k] - row[0][k]) * right);
            a + (b - a) * down
        });
        wind.iter().all(|v: &f32| v.is_finite()).then_some(wind)
    }
}

struct Drop {
    /// Where it has been on the page, with the newest first.
    tail: [[f32; 2]; TAIL],
    /// How long ago that was, in seconds. Drops take turns, or all of the wind would throb.
    since: [f32; TAIL],
    age: f32,
    life: f32,
    /// In m/s.
    speed: f32,
}

impl Drop {
    /// The pieces of its tail, each with how fresh it is, from 1 at the drop to 0 at the end.
    fn pieces(&self) -> impl Iterator<Item = ([f32; 2], [f32; 2], f32)> {
        (1..TAIL).filter(|&i| self.since[i - 1] < LONG).map(|i| {
            let ([from, to], [young, old]) = ([self.tail[i - 1], self.tail[i]], [self.since[i - 1], self.since[i]]);
            let end = old.min(LONG);
            let part = if old > young { (end - young) / (old - young) } else { 0.0 };
            (from, std::array::from_fn(|k| from[k] + (to[k] - from[k]) * part), 1.0 - (young + end) / 2.0 / LONG)
        })
    }

    /// Whether it is on its way out.
    fn is_going(&self) -> bool {
        self.life - self.age <= FADE
    }
}

#[derive(Default)]
pub struct Breeze {
    pub shape: LiveShape,
    drops: Vec<Drop>,
    /// How many drops are in each square of the screen.
    crowd: Vec<u8>,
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

    /// Where the drops are on the page.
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

    /// Lays out drops that stand still, on all of the picture. Each has its place on the ground, which
    /// stays the same until the zoom changes.
    pub fn stand(&mut self, camera: &Camera, flow: &Flow, ink: Rgb) {
        let (view, size) = (camera.base, camera.size);
        let pace = PACE * ((view.zoom / 9000.0) as f32).powf(0.25).clamp(0.45, 1.3);
        // All of them show at once, and of those that move a part is always fading.
        let apart = f64::from(APART) * 1.35;
        // Squares of the ground, counted from the corner of the world.
        let squares = |i: usize| {
            let (middle, reach) = (view.center[i] * view.zoom, f64::from(flow.size[i]) / 2.0);
            ((middle - reach) / apart).floor() as i64..((middle + reach) / apart).ceil() as i64
        };
        self.drops.clear();
        for (row, column) in squares(1).flat_map(|row| squares(0).map(move |column| (row, column))) {
            // Somewhere in its square, or they would stand in lines.
            self.seed = (row as u32).wrapping_mul(0x9E37_79B1) ^ (column as u32).wrapping_mul(0x85EB_CA77) | 1;
            (0..3).for_each(|_| _ = self.random());
            let at = [column, row].map(|square| (square as f64 + f64::from(self.random())) * apart);
            let mut at: [f32; 2] = std::array::from_fn(|i| (at[i] - view.center[i] * view.zoom) as f32 + size[i] / 2.0);
            let Some(wind) = flow.at(at, size) else { continue };
            let mut tail = [at; TAIL];
            for place in tail.iter_mut().skip(1) {
                let Some(wind) = flow.at(at, size) else { break };
                at = std::array::from_fn(|i| at[i] - wind[i] * pace * BEAT);
                *place = at;
            }
            let since = std::array::from_fn(|i| LONG * i as f32 / (TAIL - 1) as f32);
            self.drops.push(Drop { tail, since, age: 1.0, life: 2.0, speed: wind[0].hypot(wind[1]) });
        }
        self.draw(ink, 1.0);
    }

    /// Moves every drop on for some seconds and draws them.
    pub fn advance(&mut self, passed: f32, camera: &Camera, flow: &Flow, ink: Rgb) {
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
        // The same wind crosses less of the screen when more of the world is on it.
        let pace = PACE * ((camera.view.zoom / 9000.0) as f32).powf(0.25).clamp(0.45, 1.3) / scale;
        let across = ((size[0] + 2.0 * ROOM) * scale / SQUARE) as usize + 2;
        let down = ((size[1] + 2.0 * ROOM) * scale / SQUARE) as usize + 2;
        // The square of the screen a place is in, if it is not too far off.
        let square = |at: [f32; 2]| {
            let [x, y] = std::array::from_fn(|i| at[i] - corner[i] + ROOM / scale);
            let is_out = x < 0.0 || y < 0.0 || x > size[0] + 2.0 * ROOM / scale || y > size[1] + 2.0 * ROOM / scale;
            (!is_out).then(|| (y * scale / SQUARE) as usize * across + (x * scale / SQUARE) as usize)
        };

        let mut drops = std::mem::take(&mut self.drops);
        self.crowd.clear();
        self.crowd.resize(across * down, 0);
        for i in drops.iter().filter(|drop| !drop.is_going()).filter_map(|drop| square(drop.tail[0])) {
            self.crowd[i] = self.crowd[i].saturating_add(1);
        }
        for drop in &mut drops {
            drop.age += passed;
            let there = square(drop.tail[0]).filter(|_| drop.age < drop.life);
            let Some((i, wind)) = there.zip(flow.at(drop.tail[0], camera.size)) else {
                // Where there is room, or it would have to go again at once.
                for _ in 0..4 {
                    *drop = self.fresh(corner, size);
                    if square(drop.tail[0]).is_some_and(|i| self.crowd[i] < CROWD) {
                        break;
                    }
                }
                if let Some(i) = square(drop.tail[0]) {
                    self.crowd[i] = self.crowd[i].saturating_add(1);
                }
                continue;
            };
            if self.crowd[i] > CROWD && !drop.is_going() {
                drop.life = drop.age + FADE;
                self.crowd[i] -= 1;
            }
            drop.since.iter_mut().skip(1).for_each(|since| *since += passed);
            if drop.since[1] >= BEAT {
                drop.tail.copy_within(..TAIL - 1, 1);
                drop.since.copy_within(..TAIL - 1, 1);
                drop.since[1] = passed;
            }
            drop.speed = wind[0].hypot(wind[1]);
            drop.tail[0] = std::array::from_fn(|i| drop.tail[0][i] + wind[i] * pace * passed);
        }
        self.drops = drops;
        self.draw(ink, scale);
    }

    fn fresh(&mut self, corner: [f32; 2], size: [f32; 2]) -> Drop {
        let at = std::array::from_fn(|i| corner[i] + self.random() * size[i]);
        let turn = self.random() * BEAT;
        let since = std::array::from_fn(|i| if i == 0 { 0.0 } else { turn + (i - 1) as f32 * BEAT });
        Drop { tail: [at; TAIL], since, age: 0.0, life: 2.4 + 2.6 * self.random(), speed: 0.0 }
    }

    fn draw(&self, ink: Rgb, scale: f32) {
        self.shape.update(|mut shape| {
            for drop in &self.drops {
                // They come and go softly.
                let fade = (drop.age / FADE).min((drop.life - drop.age) / FADE).clamp(0.0, 1.0);
                // A gale stands out, and what hardly blows hardly shows.
                let strength = (drop.speed / 18.0).min(1.0);
                let (thick, strong) = (0.9 + 1.1 * strength, fade * (0.55 + 0.45 * strength));
                for (from, to, part) in drop.pieces().filter(|(from, to, _)| from != to && strong > 0.0) {
                    let width = thick * (0.4 + 0.6 * part) / scale;
                    shape = shape.segment(from, to, width, LineCap::Butt, ink.alpha(strong * part));
                }
            }
            shape
        });
    }
}

/// Seconds a drop takes to come and to go.
const FADE: f32 = 0.45;

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: [f32; 2] = [360.0, 800.0];

    fn camera(zoom: f64) -> Camera {
        let mut camera = Camera::new([0.98, 0.3], 1e6);
        camera.size = SCREEN;
        camera.jump(View { center: [0.98, 0.3], zoom });
        camera.rebase(camera.view);
        camera
    }

    /// The same wind everywhere.
    fn steady(wind: [f32; 2]) -> Flow {
        let size = SCREEN.map(|v| v * 1.5);
        let [across, down] = size.map(|v| (v / Flow::CELL).ceil() as usize + 1);
        Flow { size, across, cells: vec![wind; across * down] }
    }

    #[test]
    fn drops_stay_over_their_ground() {
        let mut camera = camera(9000.0);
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

    #[test]
    fn drops_spread_out_after_zooming_out() {
        let (mut camera, mut breeze, flow) = (camera(18_000.0), Breeze::default(), steady([2.0, 1.0]));
        let crowd = |breeze: &Breeze| {
            // The middle tenth of the screen in both directions.
            let is_near = |at: &[f32; 2]| (0..2).all(|i| (at[i] / SCREEN[i] - 0.5).abs() < 0.05);
            breeze.places().iter().filter(|at| is_near(at)).count() as f32 / breeze.drops.len() as f32
        };
        (0..60).for_each(|_| breeze.advance(1.0 / 60.0, &camera, &flow, Rgb([1.0; 3])));
        let from = camera.base;
        camera.jump(View { zoom: 1800.0, ..from });
        camera.rebase(camera.view);
        breeze.follow(from, camera.base, camera.size);
        assert!(crowd(&breeze) > 0.9);
        (0..30).for_each(|_| breeze.advance(1.0 / 60.0, &camera, &flow, Rgb([1.0; 3])));
        // Half a second later they are all over it again, instead of one in a hundred.
        assert!(crowd(&breeze) < 0.04, "{}", crowd(&breeze));
    }

    #[test]
    fn still_drops_keep_their_place() {
        let (mut camera, flow) = (camera(9000.0), steady([6.0, 2.0]));
        let stand = |camera: &Camera| {
            let mut breeze = Breeze::default();
            breeze.stand(camera, &flow, Rgb([1.0; 3]));
            breeze.places().iter().map(|at| camera.unplace(*at)).collect::<Vec<_>>()
        };
        let before = stand(&camera);
        camera.jump(View { center: [0.984, 0.303], zoom: 9000.0 });
        camera.rebase(camera.view);
        let after = stand(&camera);
        let is_there = |at: &&[f64; 2]| after.iter().any(|b| (at[0] - b[0]).hypot(at[1] - b[1]) < 1e-5);
        let kept = before.iter().filter(is_there).count();
        assert!(before.len() > 500 && kept as f32 > before.len() as f32 * 0.8, "{kept} of {}", before.len());
    }

    #[test]
    fn the_wind_does_not_throb() {
        let (camera, flow, mut breeze) = (camera(9000.0), steady([8.0, 3.0]), Breeze::default());
        // How long and bright a drop's tail is, and all of the wind.
        let ink = |drop: &Drop| {
            let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
            drop.pieces().map(|(from, to, part)| part * far(from, to)).sum::<f32>()
        };
        let step = |breeze: &mut Breeze| breeze.advance(1.0 / 60.0, &camera, &flow, Rgb([1.0; 3]));
        (0..60).for_each(|_| step(&mut breeze));
        let (mut before, mut compared) = (Vec::new(), 0);
        let mut totals = Vec::new();
        for _ in 0..120 {
            step(&mut breeze);
            let now: Vec<(f32, f32)> = breeze.drops.iter().map(|drop| (drop.age, ink(drop))).collect();
            // Its first moments are for growing.
            for (was, is) in before.iter().zip(&now).filter(|(was, is): &(&(f32, f32), _)| was.0 > 0.8 && is.0 > was.0)
            {
                assert!((is.1 / was.1 - 1.0).abs() < 0.02, "a tail leapt from {} to {}", was.1, is.1);
                compared += 1;
            }
            totals.push(now.iter().map(|(_, ink)| ink).sum::<f32>());
            before = now;
        }
        assert!(compared > 10_000);
        let (least, most) = totals.iter().fold((f32::MAX, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!(most / least < 1.1, "from {least} to {most}");
    }

    #[test]
    fn strong_wind_is_faster() {
        let camera = camera(9000.0);
        let moved = |speed: f32| {
            let mut breeze = Breeze::default();
            breeze.advance(0.0, &camera, &steady([speed, 0.0]), Rgb([1.0; 3]));
            breeze.drops.iter_mut().for_each(|drop| (drop.age, drop.life) = (0.5, 3.0));
            let before = breeze.drops[0].tail[0];
            breeze.advance(0.05, &camera, &steady([speed, 0.0]), Rgb([1.0; 3]));
            breeze.drops[0].tail[0][0] - before[0]
        };
        assert!((moved(20.0) / moved(2.0) - 10.0).abs() < 0.1);
    }
}
