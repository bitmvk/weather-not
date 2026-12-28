use super::motion::{DRAG_AFTER_A_FLICK, Stopwatch, left_after};
use crate::interpolation::lerp;
use crate::map::world::{Canvas, Edges, Point, View, copy_nearest_to};
use rune::Live;

const PULL: f64 = 9.0;
const LONGEST_STEP: f64 = 0.05;
const POINTS_A_SECOND_OF_REST: f64 = 8.0;

enum Motion {
    Coast { points_a_second: [f64; 2] },
    Approach(View),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub corner: [f32; 2],
    pub size: [f32; 2],
}

pub struct Camera {
    pub view: View,
    pub base: View,
    pub size: [f32; 2],
    pub turns_around_the_world: f64,
    deepest: f64,
    pub offset: Live<[f32; 2]>,
    pub scale: Live<f32>,
    motion: Option<Motion>,
    points_a_second_of_the_finger: [f64; 2],
    stopwatch: Stopwatch,
}

impl Camera {
    pub const HOME_ZOOM: f64 = 9000.0;

    pub fn new(center: Point, deepest: f64) -> Camera {
        let view = View { center, zoom: Camera::HOME_ZOOM };
        let (offset, scale) = (Live::new([0.0; 2]), Live::new(1.0));
        let stopwatch = Stopwatch::default();
        Camera {
            view,
            base: view,
            size: [0.0; 2],
            turns_around_the_world: 0.0,
            deepest,
            offset,
            scale,
            motion: None,
            points_a_second_of_the_finger: [0.0; 2],
            stopwatch,
        }
    }

    pub fn screen(&self) -> Canvas {
        Canvas { view: self.view, size: self.size, scale: 1.0 }
    }

    pub fn is_moving(&self) -> bool {
        self.motion.is_some()
    }

    pub fn stop(&mut self) {
        self.motion = None;
        self.points_a_second_of_the_finger = [0.0; 2];
    }

    pub fn follow(&mut self, step: [f32; 2], points_a_second: [f32; 2]) {
        self.pan(step);
        self.points_a_second_of_the_finger = points_a_second.map(f64::from);
    }

    pub fn points_a_second(&self) -> f64 {
        let [x, y] = match self.motion {
            Some(Motion::Coast { points_a_second }) => points_a_second,
            _ => self.points_a_second_of_the_finger,
        };
        x.hypot(y)
    }

    pub fn is_approaching(&self) -> bool {
        matches!(self.motion, Some(Motion::Approach(_)))
    }

    pub fn view_after(&self, seconds: f64) -> View {
        let points = match self.motion {
            Some(Motion::Approach(to)) => return to,
            Some(Motion::Coast { points_a_second }) => {
                let seconds_at_this_pace = (1.0 - left_after(seconds, DRAG_AFTER_A_FLICK)) / DRAG_AFTER_A_FLICK;
                points_a_second.map(|v| v * seconds_at_this_pace)
            }
            None => self.points_a_second_of_the_finger.map(|v| v * seconds),
        };
        let View { center, zoom } = self.view;
        self.held(View { center: std::array::from_fn(|i| center[i] - points[i] / zoom), zoom })
    }

    pub fn jump(&mut self, view: View) {
        self.stop();
        self.look(view);
    }

    pub fn pan(&mut self, [dx, dy]: [f32; 2]) {
        let [x, y] = self.view.center;
        let zoom = self.view.zoom;
        self.look(View { center: [x - f64::from(dx) / zoom, y - f64::from(dy) / zoom], zoom });
    }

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

    pub fn coast(&mut self, points_a_second: [f32; 2], clock: f64) {
        self.stop();
        self.motion = Some(Motion::Coast { points_a_second: points_a_second.map(f64::from) });
        self.stopwatch = Stopwatch::started_at(clock);
    }

    pub fn approach(&mut self, view: View, clock: f64) {
        self.stop();
        self.motion = Some(Motion::Approach(self.held(view)));
        self.stopwatch = Stopwatch::started_at(clock);
    }

    pub fn go_to(&mut self, place: Point, zoom: f64, clock: f64) {
        let the_short_way_around_the_world = copy_nearest_to(self.view.center[0], place[0]);
        self.approach(View { center: [the_short_way_around_the_world, place[1]], zoom }, clock);
    }

    pub fn advance(&mut self, clock: f64) {
        let passed = self.stopwatch.lap(clock, LONGEST_STEP);
        match self.motion {
            Some(Motion::Coast { points_a_second }) => {
                self.pan(points_a_second.map(|v| (v * passed) as f32));
                let points_a_second = points_a_second.map(|v| v * left_after(passed, DRAG_AFTER_A_FLICK));
                let is_moving = points_a_second[0].hypot(points_a_second[1]) > POINTS_A_SECOND_OF_REST;
                self.motion = is_moving.then_some(Motion::Coast { points_a_second });
            }
            Some(Motion::Approach(to)) => {
                let part = 1.0 - left_after(passed, PULL);
                let from = self.view;
                let points_left =
                    from.center.iter().zip(to.center).map(|(a, b)| (a - b).abs() * to.zoom).fold(0.0, f64::max);
                if points_left < 0.3 && (from.zoom / to.zoom - 1.0).abs() < 0.001 {
                    self.jump(to);
                } else {
                    let center = std::array::from_fn(|i| lerp(from.center[i], to.center[i], part));
                    self.look(View { center, zoom: from.zoom * (to.zoom / from.zoom).powf(part) });
                }
            }
            None => {}
        }
    }

    pub fn rebase(&mut self, base: View) {
        self.base = base.on_the_first_turn();
        self.look(self.view);
    }

    fn turn_back_to_the_page(&mut self) {
        let turns = (self.view.center[0] - self.base.center[0]).round();
        self.view.center[0] -= turns;
        self.turns_around_the_world += turns;
        if let Some(Motion::Approach(to)) = &mut self.motion {
            to.center[0] -= turns;
        }
    }

    pub fn place_on_page(&self, [x, y]: Point) -> [f32; 2] {
        self.place_of_this_copy_on_page([copy_nearest_to(self.base.center[0], x), y])
    }

    pub fn place_of_this_copy_on_page(&self, at: Point) -> [f32; 2] {
        self.place(self.base, at)
    }

    pub fn place_of_this_copy_on_screen(&self, at: Point) -> [f32; 2] {
        self.place(self.view, at)
    }

    fn place(&self, View { center, zoom }: View, at: Point) -> [f32; 2] {
        std::array::from_fn(|i| ((at[i] - center[i]) * zoom) as f32 + self.size[i] / 2.0)
    }

    pub fn edges_on_screen(&self, edges: &Edges) -> Place {
        let [corner, opposite] =
            [[edges.left, edges.top], [edges.right, edges.bottom]].map(|at| self.place_of_this_copy_on_screen(at));
        Place { corner, size: std::array::from_fn(|i| opposite[i] - corner[i]) }
    }

    pub fn place_on_screen(&self, at: Point) -> [f32; 2] {
        self.on_screen_from_page(self.place_on_page(at))
    }

    pub fn on_screen_from_page(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let ([dx, dy], scale) = (self.offset.get(), self.scale.get());
        [x * scale + dx, y * scale + dy]
    }

    pub fn on_page_from_screen(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let ([dx, dy], scale) = (self.offset.get(), self.scale.get());
        [(x - dx) / scale, (y - dy) / scale]
    }

    fn point(&self, View { center, zoom }: View, at: [f32; 2]) -> Point {
        std::array::from_fn(|i| center[i] + f64::from(at[i] - self.size[i] / 2.0) / zoom)
    }

    pub fn point_on_screen(&self, at: [f32; 2]) -> Point {
        self.point(self.view, at)
    }

    pub fn point_on_page(&self, at: [f32; 2]) -> Point {
        self.point(self.base, at)
    }

    pub fn set_size(&mut self, size: [f32; 2]) {
        self.size = size;
        self.look(self.view);
    }

    pub fn set_deepest_zoom(&mut self, deepest: f64) {
        if self.deepest != deepest {
            self.deepest = deepest;
            self.jump(self.view);
        }
    }

    pub fn is_at_the_deepest(&self) -> bool {
        const AS_GOOD_AS: f64 = 0.95;
        self.view.zoom > self.deepest * AS_GOOD_AS
    }

    fn held(&self, view: View) -> View {
        let all_of_the_world = f64::from(self.size[0]).max(1.0);
        let zoom = view.zoom.clamp(all_of_the_world, self.deepest);
        View { center: [view.center[0], view.center[1].clamp(0.0, 1.0)], zoom }
    }

    fn look(&mut self, view: View) {
        self.view = self.held(view);
        self.turn_back_to_the_page();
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

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 0.05 && (a[1] - b[1]).abs() < 0.05
    }

    #[test]
    fn fingers_stay_on_their_spot() {
        let mut camera = camera();
        let town = [0.4882, 0.3134];
        let before = camera.place_on_screen(town);
        camera.pan([30.0, -12.0]);
        assert!(close(camera.place_on_screen(town), [before[0] + 30.0, before[1] - 12.0]));
        let at = camera.place_on_screen(town);
        camera.zoom(1.7, at);
        assert!(close(camera.place_on_screen(town), at));
        camera.rebase(camera.view);
        assert!(close(camera.place_on_screen(town), at), "building the page again moves nothing");
    }

    #[test]
    fn every_place_can_come_to_the_middle() {
        let mut camera = camera();
        camera.zoom(0.0001, [180.0, 400.0]);
        assert_eq!(camera.view.zoom, 360.0, "all of the world is as wide as the screen");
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
        let three_times_around = camera.view.zoom as f32 * 3.0;
        camera.pan([-three_times_around, 0.0]);
        assert!((camera.view.center[0] - 0.49).abs() < 1e-6);
        assert_eq!(camera.turns_around_the_world, 3.0);
        camera.rebase(camera.view);
        assert!((0.0..1.0).contains(&((camera.place_on_page(town)[0] - 180.0) / camera.view.zoom as f32 + 0.5)));
    }

    #[test]
    fn whole_turns_around_the_world_move_nothing_and_need_no_new_page() {
        let mut camera = camera();
        camera.zoom(0.05, [180.0, 400.0]);
        camera.rebase(camera.view);
        let before = camera.offset.get();
        for part_of_a_turn in 1..=40 {
            camera.pan([camera.view.zoom as f32 / 10.0, 0.0]);
            let from_the_page = camera.view.center[0] - camera.base.center[0];
            assert!(from_the_page.abs() < 0.5 + 1e-6, "{part_of_a_turn}: {from_the_page}");
        }
        assert_eq!(camera.turns_around_the_world, -4.0);
        assert!((camera.offset.get()[0] - before[0]).abs() < 0.05);
    }

    #[test]
    fn an_approach_goes_on_past_half_a_turn() {
        let mut camera = camera();
        camera.zoom(0.05, [180.0, 400.0]);
        camera.rebase(View { center: [0.0, 0.31], ..camera.view });
        camera.jump(View { center: [0.45, 0.31], ..camera.view });
        let from = camera.view.center[0] + camera.turns_around_the_world;
        camera.go_to([0.8, 0.31], camera.view.zoom, 0.0);
        (1..200).for_each(|frame| camera.advance(f64::from(frame) / 60.0));
        let gone = camera.view.center[0] + camera.turns_around_the_world - from;
        assert!(!camera.is_moving() && (gone - 0.35).abs() < 1e-3, "{gone}");
    }

    #[test]
    fn goes_back_over_the_date_line_the_short_way() {
        let mut camera = camera();
        camera.jump(View { center: [0.98, 0.31], zoom: 9000.0 });
        camera.go_to([0.03, 0.31], 9000.0, 0.0);
        camera.advance(1.0 / 60.0);
        assert!(camera.view.center[0] > 0.98);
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
