mod view;

pub use view::{HEIGHT_OF_PLAY, WIDTH, WIDTH_OF_STORM_WINDS, view};

use super::motion::{DRAG_AFTER_A_FLICK, Stopwatch, left_after};
use super::{Choice, Map};
use crate::ui::app::State;
use crate::units::UnixSeconds;
use crate::weather::HOUR;
use rune::{Drag, Haptic, Live, Phase, Tx};

const POINTS_FOR_AN_HOUR: f32 = 12.0;
const PULL_TO_A_PICKED_TIME: f64 = 10.0;
const POINTS_A_SECOND_OF_A_FLICK: f32 = 60.0;
const POINTS_OF_A_TAP: f32 = 8.0;

fn seconds(points: f32) -> UnixSeconds {
    (points / POINTS_FOR_AN_HOUR * HOUR as f32) as i64
}

pub struct Tape {
    shift: Live<[f32; 2]>,
    motion: Motion,
}

impl Default for Tape {
    fn default() -> Tape {
        Tape { shift: Live::new([0.0; 2]), motion: Motion::Still }
    }
}

enum Motion {
    Still,
    Held { time_when_taken: UnixSeconds },
    Gliding(Glide),
    Playing(Play),
}

struct Glide {
    to: UnixSeconds,
    seconds_of_weather_left: f64,
    rate: f64,
    stopwatch: Stopwatch,
}

struct Play {
    from: UnixSeconds,
    seconds_at_the_end: f64,
    stopwatch: Stopwatch,
}

impl Tape {
    pub fn is_playing(&self) -> bool {
        self.playing_from().is_some()
    }

    pub fn playing_from(&self) -> Option<UnixSeconds> {
        if let Motion::Playing(Play { from, .. }) = self.motion { Some(from) } else { None }
    }

    pub fn is_moving_by_itself(&self) -> bool {
        matches!(self.motion, Motion::Gliding(_) | Motion::Playing(_))
    }

    pub fn goal(&self) -> Option<UnixSeconds> {
        if let Motion::Gliding(Glide { to, .. }) = self.motion { Some(to) } else { None }
    }

    pub fn stop(&mut self) {
        self.motion = Motion::Still;
    }

    fn rushes_through_days(&self) -> bool {
        const A_RUSH: f64 = 6.0 * HOUR as f64;
        matches!(&self.motion, Motion::Gliding(glide) if glide.seconds_of_weather_left.abs() > A_RUSH)
    }
}

impl Map {
    pub fn head(&self, now: UnixSeconds) -> UnixSeconds {
        let times = self.times();
        let [first, last] = times.first_and_last(now);
        self.time_unless_latest.map_or_else(|| times.closest_to_now(now), |time| time.clamp(first, last))
    }

    pub fn time_shown(&self, now: UnixSeconds) -> UnixSeconds {
        let head = self.head(now);
        let has_pictures_between_stops = self.tape.is_playing();
        if has_pictures_between_stops || self.time_unless_latest.is_none() {
            head
        } else {
            self.times().stop_near(head)
        }
    }

    fn roll_tape_to_its_time(&self, now: UnixSeconds) {
        let [first, _] = self.times().first_and_last(now);
        self.tape.shift.snap([0.0, -points_down_the_tape(first, self.head(now))]);
    }

    fn glide_to_the_stop_near(&mut self, time: UnixSeconds, rate: f64, now: UnixSeconds, clock: f64) {
        let to = self.times().stop_near(time);
        let seconds_of_weather_left = (to - self.head(now)) as f64;
        let stopwatch = Stopwatch::started_at(clock);
        self.tape.motion = Motion::Gliding(Glide { to, seconds_of_weather_left, rate, stopwatch });
    }

    pub(super) fn run_tape(&mut self, choice: Choice, clock: f64) {
        match self.tape.motion {
            Motion::Still | Motion::Held { .. } => {}
            Motion::Gliding(_) => self.glide(choice.now, clock),
            Motion::Playing(_) => self.play(choice, clock),
        }
    }

    fn glide(&mut self, now: UnixSeconds, clock: f64) {
        const LONGEST_STEP: f64 = 0.05;
        const A_TENTH_OF_A_POINT: f64 = HOUR as f64 / POINTS_FOR_AN_HOUR as f64 / 10.0;
        let Motion::Gliding(glide) = &mut self.tape.motion else { return };
        glide.seconds_of_weather_left *= left_after(glide.stopwatch.lap(clock, LONGEST_STEP), glide.rate);
        let (to, left) = (glide.to, glide.seconds_of_weather_left);
        self.time_unless_latest = Some(to - left as i64);
        if left.abs() < A_TENTH_OF_A_POINT {
            self.time_unless_latest = Some(to).filter(|&time| time != self.times().closest_to_now(now));
            self.tape.stop();
        }
        self.roll_tape_to_its_time(now);
    }

    fn play(&mut self, choice: Choice, clock: f64) {
        const LONGEST_STEP: f64 = 0.1;
        const SECONDS_TO_REST_AT_THE_END: f64 = 1.0;
        let head = self.head(choice.now);
        let is_at_the_end = self.times().after(head).next().is_none();
        let Motion::Playing(play) = &mut self.tape.motion else { return };
        let passed = play.stopwatch.lap(clock, LONGEST_STEP);
        if !is_at_the_end {
            self.time_unless_latest = Some(self.head_after(passed, head, choice));
            return;
        }
        play.seconds_at_the_end += passed;
        if play.seconds_at_the_end > SECONDS_TO_REST_AT_THE_END {
            play.seconds_at_the_end = 0.0;
            self.time_unless_latest = Some(play.from);
        }
    }

    fn head_after(&self, passed: f64, mut head: UnixSeconds, choice: Choice) -> UnixSeconds {
        let canvas = self.canvas_for_the_view();
        let is_here = |time: UnixSeconds| {
            let own = self.stock.count_if_covered(self.kind.made_of(), time, &canvas).is_some();
            let extras = self.extras(choice.layers, time);
            own && extras.iter().all(|&(extra, time)| self.stock.count_if_covered(&[extra], time, &canvas).is_some())
        };
        let mut seconds_left = passed;
        while let Some(next) = self.times().after(head).next().filter(|&next| is_here(next)) {
            let last = self.times().around(head).first().map_or(head, |(frame, _)| frame.time);
            let speed = seconds_of_weather_in_a_second(next - last);
            let seconds_to_next = (next - head) as f64 / speed;
            if seconds_to_next > seconds_left {
                return head + (seconds_left * speed) as i64;
            }
            (head, seconds_left) = (next, seconds_left - seconds_to_next);
        }
        head
    }
}

fn points_down_the_tape(first: UnixSeconds, time: UnixSeconds) -> f32 {
    (time - first) as f32 / HOUR as f32 * POINTS_FOR_AN_HOUR
}

fn seconds_of_weather_in_a_second(between_pictures: i64) -> f64 {
    const QUARTER: i64 = HOUR / 4;
    let hours = if between_pictures <= QUARTER {
        1.5
    } else if between_pictures <= HOUR {
        5.0
    } else {
        7.0
    };
    hours * HOUR as f64
}

impl State {
    fn slide_time(&mut self, drag: &Drag, tx: &mut Tx) {
        let (map, now) = (&mut self.map, self.now);
        let was = map.time_shown(now);
        match drag.phase {
            Phase::Down => {
                let was_playing = map.tape.is_playing();
                map.tape.motion = Motion::Held { time_when_taken: map.head(now) };
                if !was_playing {
                    return tx.live_only();
                }
            }
            Phase::Move => {
                let Motion::Held { time_when_taken } = map.tape.motion else { return tx.live_only() };
                let [first, last] = map.times().first_and_last(now);
                map.time_unless_latest = Some((time_when_taken - seconds(drag.dy)).clamp(first, last));
                map.roll_tape_to_its_time(now);
            }
            Phase::Up => {
                let head = map.head(now);
                let is_tap = drag.dy.abs() < POINTS_OF_A_TAP && !drag.cancelled();
                let [_, speed] = drag.velocity();
                let (time, rate) = if is_tap {
                    (head + seconds(drag.y - drag.h / 2.0), PULL_TO_A_PICKED_TIME)
                } else if speed.abs() > POINTS_A_SECOND_OF_A_FLICK {
                    (head - seconds(speed / DRAG_AFTER_A_FLICK as f32), DRAG_AFTER_A_FLICK)
                } else {
                    (head, PULL_TO_A_PICKED_TIME)
                };
                map.glide_to_the_stop_near(time, rate, now, tx.clock());
                map.failed = None;
                tx.wake_at(tx.clock());
            }
        }
        self.tick_as_hours_pass(was, tx);
        let is_new = self.map.time_shown(self.now) != was || drag.phase != Phase::Move;
        self.tend_map();
        if is_new {
            tx.retained_only(self.map.region.token());
        } else {
            tx.live_only();
        }
    }

    pub fn tick_as_hours_pass(&self, was: UnixSeconds, tx: &mut Tx) {
        let hour = |time: UnixSeconds| time.div_euclid(HOUR);
        if !self.map.tape.rushes_through_days() && hour(self.map.time_shown(self.now)) != hour(was) {
            tx.haptic(Haptic::Selection);
        }
    }

    pub fn glide_to(&mut self, time: UnixSeconds, tx: &mut Tx) {
        self.map.glide_to_the_stop_near(time, PULL_TO_A_PICKED_TIME, self.now, tx.clock());
        self.tend_map();
        tx.wake_at(tx.clock());
    }

    pub fn settle_the_tape(&mut self, tx: &mut Tx) {
        let goal = self.map.tape.goal();
        self.map.tape.stop();
        if let Some(time) = self.map.time_unless_latest {
            self.glide_to(goal.unwrap_or(time), tx);
        }
    }

    pub(super) fn toggle_play(&mut self, tx: &mut Tx) {
        if self.map.tape.is_playing() {
            return self.settle_the_tape(tx);
        }
        let (map, now) = (&mut self.map, self.now);
        let head = map.time_shown(now);
        let is_at_the_end = map.times().after(head).next().is_none();
        let from = if is_at_the_end { map.times().closest_to_now(now) } else { head };
        let stopwatch = Stopwatch::started_at(tx.clock());
        map.tape.motion = Motion::Playing(Play { from, seconds_at_the_end: 0.0, stopwatch });
        map.time_unless_latest = Some(from);
        map.failed = None;
        tx.wake_at(tx.clock());
        self.tend_map();
    }
}
