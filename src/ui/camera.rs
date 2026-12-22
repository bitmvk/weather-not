//! Moving around the map with one finger or two.
//!
//! The page is built around one view, and what a finger does only draws it somewhere else and at
//! another size, so nothing is built again while the map moves.

use crate::map::paint::View;
use rune::Live;

/// How fast a flick slows down, and how fast the map reaches a place it was sent to.
const DRAG: f64 = 4.2;
const PULL: f64 = 9.0;

enum Motion {
    /// On after a flick, in points a second.
    Coast([f64; 2]),
    /// On the way to a view.
    Approach(View),
}

pub struct Camera {
    pub view: View,
    /// The view the page was built around.
    pub base: View,
    /// The size of the screen, once it is known.
    pub size: [f32; 2],
    /// The deepest zoom, in points for the whole world.
    pub deepest: f64,
    /// What makes the page look like `view`.
    pub offset: Live<[f32; 2]>,
    pub scale: Live<f32>,
    motion: Option<Motion>,
    clock: f64,
}

impl Camera {
    pub fn new(center: [f64; 2], deepest: f64) -> Camera {
        let view = View { center, zoom: 9000.0 };
        let (offset, scale) = (Live::new([0.0; 2]), Live::new(1.0));
        Camera { view, base: view, size: [0.0; 2], deepest, offset, scale, motion: None, clock: 0.0 }
    }

    pub fn is_moving(&self) -> bool {
        self.motion.is_some()
    }

    pub fn stop(&mut self) {
        self.motion = None;
    }

    /// Goes to a view at once.
    pub fn jump(&mut self, view: View) {
        self.stop();
        self.look(view);
    }

    pub fn pan(&mut self, [dx, dy]: [f32; 2]) {
        let [x, y] = self.view.center;
        let zoom = self.view.zoom;
        self.look(View { center: [x - f64::from(dx) / zoom, y - f64::from(dy) / zoom], zoom });
    }

    /// Zooms while one point of the screen stays where it is.
    pub fn zoom(&mut self, factor: f32, at: [f32; 2]) {
        self.look(self.zoomed(factor, at));
    }

    pub fn zoomed(&self, factor: f32, at: [f32; 2]) -> View {
        let zoom = self.held(View { zoom: self.view.zoom * f64::from(factor), ..self.view }).zoom;
        let center = std::array::from_fn(|i| {
            let from_middle = f64::from(at[i] - self.size[i] / 2.0);
            self.view.center[i] + from_middle / self.view.zoom - from_middle / zoom
        });
        View { center, zoom }
    }

    /// Carries on at the speed a finger left it with, in points a second.
    pub fn coast(&mut self, velocity: [f32; 2], clock: f64) {
        (self.motion, self.clock) = (Some(Motion::Coast(velocity.map(f64::from))), clock);
    }

    pub fn approach(&mut self, view: View, clock: f64) {
        (self.motion, self.clock) = (Some(Motion::Approach(self.held(view))), clock);
    }

    /// Moves on by itself for a frame, if it is moving.
    pub fn advance(&mut self, clock: f64) {
        let passed = (clock - self.clock).clamp(0.0, 0.05);
        self.clock = clock;
        match self.motion {
            Some(Motion::Coast(velocity)) => {
                self.pan(velocity.map(|v| (v * passed) as f32));
                let velocity = velocity.map(|v| v * (-DRAG * passed).exp());
                self.motion = (velocity[0].hypot(velocity[1]) > 8.0).then_some(Motion::Coast(velocity));
            }
            Some(Motion::Approach(to)) => {
                let part = 1.0 - (-PULL * passed).exp();
                let from = self.view;
                let left = from.center.iter().zip(to.center).map(|(a, b)| (a - b).abs() * to.zoom).fold(0.0, f64::max);
                if left < 0.3 && (from.zoom / to.zoom - 1.0).abs() < 0.001 {
                    self.jump(to);
                } else {
                    let center = std::array::from_fn(|i| from.center[i] + (to.center[i] - from.center[i]) * part);
                    self.look(View { center, zoom: from.zoom * (to.zoom / from.zoom).powf(part) });
                }
            }
            None => {}
        }
    }

    /// Builds the page around another view, with the same part of the world on screen.
    pub fn rebase(&mut self, base: View) {
        // Someone going round and round the world would otherwise end up far from zero.
        let turns = self.view.center[0].floor();
        self.view.center[0] -= turns;
        if let Some(Motion::Approach(to)) = &mut self.motion {
            to.center[0] -= turns;
        }
        self.base = View { center: [base.center[0] - turns, base.center[1]], ..base };
        self.look(self.view);
    }

    /// Where a point in the world is on the page, which is where it is on screen until the map
    /// moves. The world goes on past its edge, so this takes the nearest of its copies.
    pub fn place(&self, [x, y]: [f64; 2]) -> [f32; 2] {
        let View { center, zoom } = self.base;
        let x = x + (center[0] - x).round();
        [((x - center[0]) * zoom) as f32 + self.size[0] / 2.0, ((y - center[1]) * zoom) as f32 + self.size[1] / 2.0]
    }

    /// The point in the world at a place on the page.
    #[cfg(test)]
    pub fn unplace(&self, at: [f32; 2]) -> [f64; 2] {
        let View { center, zoom } = self.base;
        std::array::from_fn(|i| center[i] + f64::from(at[i] - self.size[i] / 2.0) / zoom)
    }

    /// Keeps the middle of the screen on the world, which can be made small enough to see all of.
    /// There is space to see past its top and bottom, so every place can come to the middle.
    fn held(&self, view: View) -> View {
        let zoom = view.zoom.clamp(f64::from(self.size[0]).max(1.0), self.deepest);
        View { center: [view.center[0], view.center[1].clamp(0.0, 1.0)], zoom }
    }

    fn look(&mut self, view: View) {
        self.view = self.held(view);
        let scale = self.view.zoom / self.base.zoom;
        self.scale.snap(scale as f32);
        self.offset.snap(std::array::from_fn(|i| {
            let moved = (self.base.center[i] - self.view.center[i]) * self.view.zoom;
            (moved + f64::from(self.size[i]) / 2.0 * (1.0 - scale)) as f32
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        let mut camera = Camera::new([0.49, 0.31], 52_000.0);
        camera.size = [360.0, 800.0];
        camera
    }

    /// Where a point in the world is drawn.
    fn drawn(camera: &Camera, at: [f64; 2]) -> [f32; 2] {
        let ([x, y], [dx, dy], scale) = (camera.place(at), camera.offset.get(), camera.scale.get());
        [x * scale + dx, y * scale + dy]
    }

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 0.05 && (a[1] - b[1]).abs() < 0.05
    }

    #[test]
    fn fingers_stay_on_their_spot() {
        let mut camera = camera();
        let town = [0.4882, 0.3134];
        let before = drawn(&camera, town);
        camera.pan([30.0, -12.0]);
        assert!(close(drawn(&camera, town), [before[0] + 30.0, before[1] - 12.0]));
        let at = drawn(&camera, town);
        camera.zoom(1.7, at);
        assert!(close(drawn(&camera, town), at));
        // Building the page again moves nothing.
        camera.rebase(camera.view);
        assert!(close(drawn(&camera, town), at));
    }

    #[test]
    fn every_place_can_come_to_the_middle() {
        let mut camera = camera();
        camera.zoom(0.0001, [180.0, 400.0]);
        // All of the world, as wide as the screen.
        assert_eq!(camera.view.zoom, 360.0);
        camera.pan([0.0, 1e9]);
        assert_eq!(camera.view.center[1], 0.0);
        camera.pan([0.0, -1e9]);
        assert_eq!(camera.view.center[1], 1.0);
        camera.zoom(1e6, [180.0, 400.0]);
        assert_eq!(camera.view.zoom, 52_000.0);
    }

    #[test]
    fn goes_round_the_world() {
        let mut camera = camera();
        camera.zoom(0.1, [180.0, 400.0]);
        let town = [0.9, 0.31];
        // Off the left edge, which comes back in on the right.
        camera.pan([-camera.view.zoom as f32 * 3.0, 0.0]);
        let was = camera.view;
        camera.rebase(was);
        assert!((0.0..1.0).contains(&camera.view.center[0]));
        assert!((camera.view.center[0] - 0.49).abs() < 1e-6);
        assert!((0.0..1.0).contains(&((camera.place(town)[0] - 180.0) / camera.view.zoom as f32 + 0.5)));
    }

    #[test]
    fn a_flick_slows_down_and_stops() {
        let mut camera = camera();
        camera.coast([900.0, 0.0], 0.0);
        let mut frames = 0;
        while camera.is_moving() {
            frames += 1;
            camera.advance(f64::from(frames) / 60.0);
            assert!(frames < 200);
        }
        let moved = (0.49 - camera.view.center[0]) * camera.view.zoom;
        assert!((150.0..260.0).contains(&moved), "{moved}");
    }
}
