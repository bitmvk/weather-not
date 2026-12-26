use super::board::{Board, FlapSize, Turning, wakes_up_once};
use super::face::{Face, Line, SIGNAL};
use super::pace::BEATING;
use super::picture::{Picture, Tip};
use super::signs::Signs;
use crate::ui::design::Seconds;
use crate::ui::design::sight::Weather;
use crate::ui::palette::Rgb;
use rune::{El, Tx, el};
use std::cell::RefCell;
use std::time::Duration;

const LEAVES_OF_A_FLAP: usize = 2;

#[derive(Clone, Copy, Default)]
pub struct Motion {
    pub turning: Turning,
    pub goes_on: bool,
}

#[derive(Default)]
pub struct Wall {
    pub board: Board,
    picture: Option<Picture>,
    size: [usize; 2],
    flap: FlapSize,
    goes_on_moving: bool,
    beat: i32,
    has_a_whole_beat_ahead: bool,
    next_beat_is_due: Seconds,
    pub beats: u32,
}

impl Wall {
    pub fn show(
        &mut self,
        signs: &RefCell<Signs>,
        picture: Picture,
        size: [usize; 2],
        flap: FlapSize,
        motion: Motion,
    ) -> El {
        self.goes_on_moving = motion.goes_on && picture.moves();
        if self.picture.replace(picture) != Some(picture) {
            (self.beat, self.has_a_whole_beat_ahead) = (0, true);
        }
        (self.size, self.flap) = (size, flap);
        let flaps = self.board.show(signs, &lines_of(picture, size, self.beat), flap, motion.turning);
        let wakes_up = self.goes_on_moving.then(|| wakes_up_once("moving".to_owned()));
        el().child(flaps).child(el().absolute(0.0, 0.0).children(wakes_up))
    }

    pub fn step(&mut self, signs: &RefCell<Signs>, clock: Seconds, tx: &mut Tx) {
        self.board.step(signs, clock, tx);
        let Some(picture) = self.picture.filter(|_| self.goes_on_moving) else { return };
        let has_just_come = std::mem::take(&mut self.has_a_whole_beat_ahead);
        let is_due = clock >= self.next_beat_is_due;
        if has_just_come || is_due {
            self.next_beat_is_due = clock + seconds_of_a_beat(picture.weather);
        }
        if is_due && !has_just_come {
            self.beat += 1;
            self.beats = self.beats.wrapping_add(1);
            self.board.turn_to(signs, &lines_of(picture, self.size, self.beat), self.flap, Some(&BEATING));
            self.board.step(signs, clock, tx);
        }
        tx.wake_after(Duration::from_secs_f64(self.next_beat_is_due - clock));
    }
}

fn lines_of(picture: Picture, [columns, lines]: [usize; 2], beat: i32) -> Vec<Line> {
    let tips = picture.tips([columns, lines * LEAVES_OF_A_FLAP], beat);
    let color = |tip: Tip| color_of(tip, picture.is_dark);
    let line = |line: usize| {
        let leaves = |leaf: usize| &tips[(line * LEAVES_OF_A_FLAP + leaf) * columns..][..columns];
        let flaps = leaves(0).iter().zip(leaves(1));
        flaps.map(|(&top, &foot)| Some(Face::in_two_colours([color(top), color(foot)]))).collect()
    };
    (0..lines).map(line).collect()
}

fn color_of(tip: Tip, is_dark: bool) -> Rgb {
    const STEPS: f32 = 9.0;
    const LEAST_THAT_IS_LIT: f32 = 0.07;
    const FACE_DOWN: f32 = 26.0 / 255.0;
    const DARKEST: f32 = 20.0 / 255.0;
    const BRIGHTEST: f32 = 244.0 / 255.0;
    const MOONLIGHT: [f32; 3] = [0.86, 0.90, 1.0];
    const DAYLIGHT: [f32; 3] = [1.0, 1.0, 0.985];
    if tip.is_signal {
        return SIGNAL;
    }
    let up = (tip.up * STEPS).round() / STEPS;
    let light = if up < LEAST_THAT_IS_LIT { FACE_DOWN } else { DARKEST + (BRIGHTEST - DARKEST) * up.powf(1.35) };
    Rgb(if is_dark { MOONLIGHT } else { DAYLIGHT }.map(|part| part * light))
}

fn seconds_of_a_beat(weather: Weather) -> Seconds {
    match weather {
        Weather::Rain | Weather::Storm | Weather::Ice => 0.22,
        Weather::Drizzle => 0.30,
        Weather::Wind => 0.25,
        Weather::Snow => 0.70,
        _ => 0.90,
    }
}
