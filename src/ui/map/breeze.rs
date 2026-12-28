use super::camera::Camera;
use crate::interpolation::lerp;
use crate::map::world::{Canvas, Edges, Point, View};
use crate::map::{Between, Moment, wind_to_the_east_and_north};
use std::sync::atomic::{AtomicU64, Ordering};

const POINTS_BETWEEN_DROPS: f32 = 18.0;
const DOTS_IN_A_TAIL: usize = 4;
const SECONDS_BETWEEN_DOTS: f32 = 0.24;
const TAIL_LASTS_UNTIL_BEFORE_ITS_LAST_DOT: f32 = SECONDS_BETWEEN_DOTS * (DOTS_IN_A_TAIL - 2) as f32;
const FADE_SECONDS: f32 = 0.45;
const ROOM: f32 = 20.0;
const PACE_IN_POINTS_FOR_A_METRE: f32 = 6.0;

fn pace(zoom: f64) -> f32 {
    let slower_with_more_of_the_world_on_screen = ((zoom / Camera::HOME_ZOOM) as f32).powf(0.25).clamp(0.45, 1.3);
    PACE_IN_POINTS_FOR_A_METRE * slower_with_more_of_the_world_on_screen
}

static FLOWS_MADE: AtomicU64 = AtomicU64::new(0);

pub struct Flow {
    made: u64,
    canvas: Canvas,
    across: usize,
    winds: Vec<[f32; 2]>,
}

impl Flow {
    const POINTS_BETWEEN_WINDS: f32 = 8.0;
    const PAST_A_POLE: [f32; 2] = [f32::NAN; 2];

    pub fn new(canvas: &Canvas, wind: &Moment) -> Flow {
        let [across, down] = canvas.size.map(|v| (v / Flow::POINTS_BETWEEN_WINDS).ceil() as usize + 1);
        let Edges { left, top, .. } = canvas.edges();
        let from_edge = |i: usize| f64::from(i as f32 * Flow::POINTS_BETWEEN_WINDS) / canvas.view.zoom;
        let to_the_right_and_down = |i: usize| {
            let at = [left + from_edge(i % across), top + from_edge(i / across)];
            if !(0.0..=1.0).contains(&at[1]) {
                return Flow::PAST_A_POLE;
            }
            let [east, north] = wind_to_the_east_and_north(wind, at);
            [east, -north]
        };
        Flow::of(*canvas, across, (0..across * down).map(to_the_right_and_down).collect())
    }

    fn of(canvas: Canvas, across: usize, winds: Vec<[f32; 2]>) -> Flow {
        Flow { made: FLOWS_MADE.fetch_add(1, Ordering::Relaxed), canvas, across, winds }
    }

    fn at(&self, at: Point) -> Option<[f32; 2]> {
        let Edges { left, top, .. } = self.canvas.copy_nearest_to(at[0]).edges();
        let winds_between = |widths_of_the_world: f64| {
            (widths_of_the_world * self.canvas.view.zoom) as f32 / Flow::POINTS_BETWEEN_WINDS
        };
        let [x, y] = [at[0] - left, at[1] - top].map(winds_between);
        if x < 0.0 || y < 0.0 || x as usize + 1 >= self.across {
            return None;
        }
        let i = y as usize * self.across + x as usize;
        let [above, below] = [self.winds.get(i..i + 2)?, self.winds.get(i + self.across..i + self.across + 2)?];
        let (right, down) = (x.fract(), y.fract());
        let wind = std::array::from_fn(|k| {
            let [a, b] = [above, below].map(|row| lerp(row[0][k], row[1][k], right));
            lerp(a, b, down)
        });
        wind.iter().all(|v: &f32| v.is_finite()).then_some(wind)
    }
}

impl Between<&Flow> {
    fn at(self, at: Point) -> Option<[f32; 2]> {
        let is_at_the_first = self.part_of_the_next <= 0.0;
        if is_at_the_first {
            return self.first.at(at);
        }
        let Between { first, next, part_of_the_next } = self.map(|flow| flow.at(at))?;
        Some(std::array::from_fn(|i| lerp(first[i], next[i], part_of_the_next)))
    }
}

pub struct Winds<'a> {
    pub around_the_screen: Option<Between<&'a Flow>>,
    pub of_the_world: Option<Between<&'a Flow>>,
}

impl Winds<'_> {
    pub fn are_unknown(&self) -> bool {
        self.around_the_screen.is_none() && self.of_the_world.is_none()
    }

    fn made(&self) -> [Option<Between<u64>>; 2] {
        [self.around_the_screen, self.of_the_world].map(|winds| winds?.map(|flow| Some(flow.made)))
    }

    fn at(&self, at: Point) -> Option<[f32; 2]> {
        [self.around_the_screen, self.of_the_world].into_iter().flatten().find_map(|flow| flow.at(at))
    }
}

#[derive(Clone, Copy)]
struct Dot {
    at: [f32; 2],
    age: f32,
}

struct TailPiece {
    from: [f32; 2],
    to: [f32; 2],
    freshness: f32,
}

pub struct Streak {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub points_wide_on_screen: f32,
    pub strength: f32,
}

struct Drop {
    tail_from_the_drop: [Dot; DOTS_IN_A_TAIL],
    age: f32,
    life: f32,
    metres_per_second: f32,
}

impl Drop {
    fn place(&self) -> [f32; 2] {
        self.tail_from_the_drop[0].at
    }

    fn tail_pieces(&self) -> impl Iterator<Item = TailPiece> {
        const LAST: f32 = TAIL_LASTS_UNTIL_BEFORE_ITS_LAST_DOT;
        self.tail_from_the_drop.windows(2).filter(|dots| dots[0].age < LAST).map(|dots| {
            let (Dot { at: from, age: young }, Dot { at: to, age: old }) = (dots[0], dots[1]);
            let end = old.min(LAST);
            let part = if old > young { (end - young) / (old - young) } else { 0.0 };
            let to = std::array::from_fn(|i| lerp(from[i], to[i], part));
            TailPiece { from, to, freshness: 1.0 - (young + end) / 2.0 / LAST }
        })
    }

    fn is_going(&self) -> bool {
        self.life - self.age <= FADE_SECONDS
    }

    fn blow(&mut self, wind: [f32; 2], pace: f32, passed: f32) {
        let tail = &mut self.tail_from_the_drop;
        tail[1..].iter_mut().for_each(|dot| dot.age += passed);
        if tail[1].age >= SECONDS_BETWEEN_DOTS {
            tail.copy_within(..DOTS_IN_A_TAIL - 1, 1);
            tail[1].age = passed;
        }
        tail[0].at = std::array::from_fn(|i| tail[0].at[i] + wind[i] * pace * passed);
        self.metres_per_second = wind[0].hypot(wind[1]);
    }
}

struct Screen {
    corner: [f32; 2],
    size: [f32; 2],
    scale: f32,
}

impl Screen {
    fn on_page(camera: &Camera) -> Screen {
        let scale = camera.scale.get();
        Screen { corner: camera.on_page_from_screen([0.0; 2]), size: camera.size.map(|v| v / scale), scale }
    }
}

struct Crowd<'a> {
    screen: &'a Screen,
    across: usize,
    drops_in_squares: Vec<u8>,
}

impl Crowd<'_> {
    const MOST: u8 = 6;
    const SIDE: f32 = 30.0;

    fn on(screen: &Screen) -> Crowd<'_> {
        let [across, down] = screen.size.map(|v| ((v * screen.scale + 2.0 * ROOM) / Crowd::SIDE) as usize + 1);
        Crowd { screen, across, drops_in_squares: vec![0; across * down] }
    }

    fn square(&self, at: [f32; 2]) -> Option<usize> {
        let Screen { corner, size, scale } = self.screen;
        let [x, y] = std::array::from_fn(|i| at[i] - corner[i] + ROOM / scale);
        let is_far_off = |v: f32, size: f32| v < 0.0 || v > size + 2.0 * ROOM / scale;
        (!is_far_off(x, size[0]) && !is_far_off(y, size[1]))
            .then(|| (y * scale / Crowd::SIDE) as usize * self.across + (x * scale / Crowd::SIDE) as usize)
    }

    fn add(&mut self, at: [f32; 2]) {
        if let Some(square) = self.square(at) {
            self.drops_in_squares[square] = self.drops_in_squares[square].saturating_add(1);
        }
    }

    fn has_room(&self, at: [f32; 2]) -> bool {
        self.square(at).is_some_and(|square| self.drops_in_squares[square] < Crowd::MOST)
    }
}

struct Random(u32);

impl Random {
    fn next_between_0_and_1(&mut self) -> f32 {
        self.0 = xorshift_by_marsaglia(self.0.max(1));
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn of_square(row: i64, column: i64) -> Random {
        let mut random = Random((row as u32).wrapping_mul(0x9E37_79B1) ^ (column as u32).wrapping_mul(0x85EB_CA77) | 1);
        (0..3).for_each(|_| _ = random.next_between_0_and_1());
        random
    }

    fn drop_on(&mut self, screen: &Screen) -> Drop {
        let at = std::array::from_fn(|i| screen.corner[i] + self.next_between_0_and_1() * screen.size[i]);
        let turn = self.next_between_0_and_1() * SECONDS_BETWEEN_DOTS;
        let age = |i: usize| if i == 0 { 0.0 } else { turn + (i - 1) as f32 * SECONDS_BETWEEN_DOTS };
        let tail_from_the_drop = std::array::from_fn(|i| Dot { at, age: age(i) });
        Drop { tail_from_the_drop, age: 0.0, life: 2.4 + 2.6 * self.next_between_0_and_1(), metres_per_second: 0.0 }
    }
}

fn xorshift_by_marsaglia(mut n: u32) -> u32 {
    n ^= n << 13;
    n ^= n >> 17;
    n ^= n << 5;
    n
}

#[derive(Clone, Copy, PartialEq)]
struct StandsFor {
    base: View,
    size: [f32; 2],
    reach: [f32; 2],
    winds: [Option<Between<u64>>; 2],
}

pub struct Breeze {
    drops: Vec<Drop>,
    random: Random,
    stands_for: Option<StandsFor>,
}

impl Default for Breeze {
    fn default() -> Breeze {
        Breeze { drops: Vec::new(), random: Random(1), stands_for: None }
    }
}

impl Breeze {
    pub fn is_empty(&self) -> bool {
        self.drops.is_empty()
    }

    pub fn clear(&mut self) {
        self.drops.clear();
        self.stands_for = None;
    }

    #[cfg(test)]
    pub fn places(&self) -> impl Iterator<Item = [f32; 2]> {
        self.drops.iter().map(Drop::place)
    }

    pub fn keep_over_the_ground(&mut self, from: View, to: View, size: [f32; 2]) {
        let ratio = (to.zoom / from.zoom) as f32;
        let mut moved = std::array::from_fn::<f64, 2, _>(|i| from.center[i] - to.center[i]);
        let turns_around_the_world = moved[0].round();
        moved[0] -= turns_around_the_world;
        for dot in self.drops.iter_mut().flat_map(|drop| &mut drop.tail_from_the_drop) {
            dot.at = std::array::from_fn(|i| {
                let middle = size[i] / 2.0;
                (dot.at[i] - middle) * ratio + (moved[i] * to.zoom) as f32 + middle
            });
        }
    }

    pub fn stand(&mut self, camera: &Camera, reach: [f32; 2], winds: &Winds) {
        const WIDER_AS_NONE_IS_FADING: f64 = 1.35;
        let stands_for = Some(StandsFor { base: camera.base, size: camera.size, reach, winds: winds.made() });
        if self.stands_for == stands_for {
            return;
        }
        self.stands_for = stands_for;
        let view = camera.base;
        let pace = pace(view.zoom);
        let apart = f64::from(POINTS_BETWEEN_DROPS) * WIDER_AS_NONE_IS_FADING;
        let squares_of_the_ground = |i: usize| {
            let (middle, reach) = (view.center[i] * view.zoom, f64::from(reach[i]) / 2.0);
            ((middle - reach) / apart).floor() as i64..((middle + reach) / apart).ceil() as i64
        };
        self.drops.clear();
        for row in squares_of_the_ground(1) {
            for column in squares_of_the_ground(0) {
                let mut random = Random::of_square(row, column);
                let on_ground = [column, row]
                    .map(|square| (square as f64 + f64::from(random.next_between_0_and_1())) * apart / view.zoom);
                let mut at = camera.place_of_this_copy_on_page(on_ground);
                let Some([right, down]) = winds.at(camera.point_on_page(at)) else { continue };
                let tail_from_the_drop = std::array::from_fn(|i| {
                    if let Some(wind) = winds.at(camera.point_on_page(at)).filter(|_| i > 0) {
                        at = std::array::from_fn(|i| at[i] - wind[i] * pace * SECONDS_BETWEEN_DOTS);
                    }
                    Dot { at, age: TAIL_LASTS_UNTIL_BEFORE_ITS_LAST_DOT * i as f32 / (DOTS_IN_A_TAIL - 1) as f32 }
                });
                let (age, life) = (1.0, 2.0);
                self.drops.push(Drop { tail_from_the_drop, age, life, metres_per_second: right.hypot(down) });
            }
        }
    }

    pub fn advance(&mut self, passed: f32, camera: &Camera, winds: &Winds) {
        const TRIES_TO_FIND_ROOM: usize = 4;
        let drops_that_stood_start_afresh = self.stands_for.is_some();
        if drops_that_stood_start_afresh {
            self.clear();
        }
        let screen = Screen::on_page(camera);
        let Screen { size, scale, .. } = screen;
        let count = (size[0] * size[1] / (POINTS_BETWEEN_DROPS / scale).powi(2)) as usize;
        self.drops.truncate(count);
        while self.drops.len() < count {
            let mut drop = self.random.drop_on(&screen);
            drop.age = self.random.next_between_0_and_1() * drop.life;
            self.drops.push(drop);
        }
        let pace = pace(camera.view.zoom) / scale;
        let mut crowd = Crowd::on(&screen);
        self.drops.iter().filter(|drop| !drop.is_going()).for_each(|drop| crowd.add(drop.place()));
        for drop in &mut self.drops {
            drop.age += passed;
            let square = crowd.square(drop.place()).filter(|_| drop.age < drop.life);
            let Some((square, wind)) = square.zip(winds.at(camera.point_on_page(drop.place()))) else {
                for _ in 0..TRIES_TO_FIND_ROOM {
                    *drop = self.random.drop_on(&screen);
                    if crowd.has_room(drop.place()) {
                        break;
                    }
                }
                crowd.add(drop.place());
                continue;
            };
            if crowd.drops_in_squares[square] > Crowd::MOST && !drop.is_going() {
                drop.life = drop.age + FADE_SECONDS;
                crowd.drops_in_squares[square] -= 1;
            }
            drop.blow(wind, pace, passed);
        }
    }

    pub fn streaks(&self) -> impl Iterator<Item = Streak> {
        const METRES_A_SECOND_OF_A_GALE: f32 = 18.0;
        self.drops.iter().flat_map(|drop| {
            let fade = (drop.age / FADE_SECONDS).min((drop.life - drop.age) / FADE_SECONDS).clamp(0.0, 1.0);
            let force = (drop.metres_per_second / METRES_A_SECOND_OF_A_GALE).min(1.0);
            let (thickness, strength) = (0.9 + 1.1 * force, fade * (0.55 + 0.45 * force));
            let is_seen = move |piece: &TailPiece| strength > 0.0 && piece.from != piece.to;
            drop.tail_pieces().filter(is_seen).map(move |TailPiece { from, to, freshness }| Streak {
                from,
                to,
                points_wide_on_screen: thickness * (0.4 + 0.6 * freshness),
                strength: strength * freshness,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::map::painter::ATLAS_CANVAS;

    const SCREEN: [f32; 2] = [360.0, 800.0];

    fn camera(zoom: f64) -> Camera {
        let mut camera = Camera::new([0.98, 0.3], 1e6);
        camera.size = SCREEN;
        camera.jump(View { center: [0.98, 0.3], zoom });
        camera.rebase(camera.view);
        camera
    }

    fn steady_on(canvas: Canvas, wind: [f32; 2]) -> Flow {
        let [across, down] = canvas.size.map(|v| (v / Flow::POINTS_BETWEEN_WINDS).ceil() as usize + 1);
        Flow::of(canvas, across, vec![wind; across * down])
    }

    fn steady(wind: [f32; 2]) -> Flow {
        steady_on(ATLAS_CANVAS, wind)
    }

    fn only(flow: &Flow) -> Winds<'_> {
        Winds { around_the_screen: Some(Between::only(flow)), of_the_world: None }
    }

    #[test]
    fn lines_blow_on_where_only_the_wind_of_the_world_is_known() {
        let camera = camera(Camera::HOME_ZOOM);
        let around_another_place =
            Canvas { view: View { center: [0.4, 0.3], ..camera.view }, size: SCREEN, scale: 1.0 };
        let (near, world) = (steady_on(around_another_place, [9.0, 0.0]), steady([2.0, 1.0]));
        let winds = Winds { around_the_screen: Some(Between::only(&near)), of_the_world: Some(Between::only(&world)) };
        assert_eq!([[0.4, 0.3], [0.98, 0.3], [1.4, 0.3]].map(|at| winds.at(at).unwrap()[0]), [9.0, 2.0, 9.0]);
        let seconds_until_a_drop_is_seen = 1.0;
        let seen_with = |winds: &Winds| {
            let mut breeze = Breeze::default();
            let frames = (seconds_until_a_drop_is_seen * 60.0) as usize;
            (0..frames).for_each(|_| breeze.advance(1.0 / 60.0, &camera, winds));
            breeze.drops.iter().filter(|drop| drop.age > FADE_SECONDS).count() as f32 / breeze.drops.len() as f32
        };
        assert!(seen_with(&winds) > 0.5 && seen_with(&only(&near)) <= 0.0);
    }

    #[test]
    fn the_wind_turns_evenly_from_one_stop_of_the_forecast_to_the_next() {
        let [first, next] = [[8.0, 0.0], [0.0, 4.0]].map(steady);
        let between = Between { first: &first, next: &next, part_of_the_next: 0.25 };
        assert_eq!(between.at([0.5, 0.5]), Some([6.0, 1.0]));
    }

    #[test]
    fn drops_stay_over_their_ground() {
        let mut camera = camera(Camera::HOME_ZOOM);
        let mut breeze = Breeze::default();
        breeze.drops.push(breeze.random.drop_on(&Screen::on_page(&camera)));
        let was = camera.point_on_page(breeze.drops[0].place());
        let (from, to) = (camera.base, View { center: [1.01, 0.31], zoom: 14_000.0 });
        camera.rebase(to);
        breeze.keep_over_the_ground(from, camera.base, camera.size);
        let is = camera.point_on_page(breeze.drops[0].place());
        let without_turns_around_the_world = (was[0] - is[0]) - (was[0] - is[0]).round();
        assert!(without_turns_around_the_world.abs() < 1e-5 && (was[1] - is[1]).abs() < 1e-5, "{was:?} {is:?}");
    }

    #[test]
    fn a_drop_just_off_the_screen_is_counted_at_any_zoom() {
        for height in (780..810).map(|height| height as f32) {
            for scale in [0.05, 0.5, 1.0, 3.0] {
                let screen = Screen { corner: [0.0; 2], size: [SCREEN[0], height].map(|v| v / scale), scale };
                let mut crowd = Crowd::on(&screen);
                crowd.add(screen.size.map(|v| v + 0.99 * ROOM / scale));
                assert_eq!(crowd.drops_in_squares.iter().sum::<u8>(), 1, "{height} at {scale}");
            }
        }
    }

    #[test]
    fn drops_spread_out_after_zooming_out() {
        let (mut camera, mut breeze, flow) = (camera(18_000.0), Breeze::default(), steady([2.0, 1.0]));
        let crowd = |breeze: &Breeze| {
            let is_near = |at: &[f32; 2]| (0..2).all(|i| (at[i] / SCREEN[i] - 0.5).abs() < 0.05);
            breeze.places().filter(is_near).count() as f32 / breeze.drops.len() as f32
        };
        (0..60).for_each(|_| breeze.advance(1.0 / 60.0, &camera, &only(&flow)));
        let from = camera.base;
        camera.jump(View { zoom: 1800.0, ..from });
        camera.rebase(camera.view);
        breeze.keep_over_the_ground(from, camera.base, camera.size);
        assert!(crowd(&breeze) > 0.9);
        (0..30).for_each(|_| breeze.advance(1.0 / 60.0, &camera, &only(&flow)));
        assert!(crowd(&breeze) < 0.04, "half a second later {} are still in the middle", crowd(&breeze));
    }

    #[test]
    fn still_drops_keep_their_place() {
        let (mut camera, flow) = (camera(Camera::HOME_ZOOM), steady([6.0, 2.0]));
        let stand = |camera: &Camera| {
            let mut breeze = Breeze::default();
            breeze.stand(camera, SCREEN.map(|v| v * 1.5), &only(&flow));
            breeze.places().map(|at| camera.point_on_page(at)).collect::<Vec<_>>()
        };
        let before = stand(&camera);
        camera.jump(View { center: [0.984, 0.303], zoom: Camera::HOME_ZOOM });
        camera.rebase(camera.view);
        let after = stand(&camera);
        let is_there = |at: &&[f64; 2]| after.iter().any(|b| (at[0] - b[0]).hypot(at[1] - b[1]) < 1e-5);
        let kept = before.iter().filter(is_there).count();
        assert!(before.len() > 500 && kept as f32 > before.len() as f32 * 0.8, "{kept} of {}", before.len());
    }

    #[test]
    fn the_wind_does_not_throb() {
        const SECONDS_TO_GROW: f32 = 0.8;
        let (camera, flow, mut breeze) = (camera(Camera::HOME_ZOOM), steady([8.0, 3.0]), Breeze::default());
        let ink = |drop: &Drop| {
            let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
            drop.tail_pieces().map(|piece| piece.freshness * far(piece.from, piece.to)).sum::<f32>()
        };
        let step = |breeze: &mut Breeze| breeze.advance(1.0 / 60.0, &camera, &only(&flow));
        (0..60).for_each(|_| step(&mut breeze));
        let (mut before, mut compared) = (Vec::new(), 0);
        let mut totals = Vec::new();
        for _ in 0..120 {
            step(&mut breeze);
            let now: Vec<(f32, f32)> = breeze.drops.iter().map(|drop| (drop.age, ink(drop))).collect();
            for (was, is) in
                before.iter().zip(&now).filter(|(was, is): &(&(f32, f32), _)| was.0 > SECONDS_TO_GROW && is.0 > was.0)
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
        let camera = camera(Camera::HOME_ZOOM);
        let moved = |speed: f32| {
            let mut breeze = Breeze::default();
            breeze.advance(0.0, &camera, &only(&steady([speed, 0.0])));
            breeze.drops.iter_mut().for_each(|drop| (drop.age, drop.life) = (0.5, 3.0));
            let before = breeze.drops[0].place();
            breeze.advance(0.05, &camera, &only(&steady([speed, 0.0])));
            breeze.drops[0].place()[0] - before[0]
        };
        assert!((moved(20.0) / moved(2.0) - 10.0).abs() < 0.1);
    }
}
