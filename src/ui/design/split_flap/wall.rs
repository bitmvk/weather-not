use super::pace::Pace;
use super::picture::{FLAPS_DOWN, Picture, TALL_PER_WIDE, Tip};
use crate::ui::app::State;
use crate::ui::design::Seconds;
use crate::ui::design::noise::grain;
use crate::ui::design::sight::Weather;
use crate::ui::shader::{Parameters, Source};
use rune::{El, ImageFilter, Live, Pixels, Tx, el};
use std::time::Duration;

static WALL: Source = Source::new(include_str!("wall.wgsl"), &[]);

const SHARE_OF_A_RIPPLE_SPENT_FALLING_FLAT: f32 = 0.3;
const LATEST_IN_A_BEAT: f32 = 0.05;
const SWING_IN_A_BEAT: f32 = 0.16;
const LONG_AFTER_ANY_SWING: f32 = 10.0;

#[derive(Clone, Copy)]
pub enum Motion {
    Still,
    Moves,
    RipplesFirst(&'static Pace),
    RipplesOnly(&'static Pace),
}

#[derive(Clone, Copy, Default)]
enum Swing {
    #[default]
    Finished,
    AboutToStart,
    Since(Seconds),
}

#[derive(Default)]
pub struct Wall {
    picture: Option<Picture>,
    picture_before: Option<Picture>,
    flaps_across: usize,
    from: Vec<Tip>,
    to: Vec<Tip>,
    is_moving: bool,
    goes_on_moving: bool,
    ripple: Option<&'static Pace>,
    beat: i32,
    flaps: Pixels,
    now: Option<Live<f32>>,
    swing: Swing,
    next_beat_is_due: Seconds,
    pub beats: u32,
    changes: u32,
}

impl Wall {
    pub fn show(&mut self, picture: Picture, [wide, tall]: [f32; 2], motion: Motion) -> El {
        let flaps_across = (wide / (tall / FLAPS_DOWN as f32 / TALL_PER_WIDE)).round().max(1.0) as usize;
        let is_the_first = self.picture.is_none() || self.flaps_across != flaps_across;
        self.is_moving = !matches!(motion, Motion::Still);
        self.goes_on_moving = matches!(motion, Motion::Moves | Motion::RipplesFirst(_));
        if is_the_first {
            self.to = vec![Tip::default(); flaps_across * FLAPS_DOWN];
            self.flaps_across = flaps_across;
        }
        if is_the_first || self.picture != Some(picture) {
            self.picture_before = self.picture.replace(picture);
            self.beat = 0;
            let ripple = match motion {
                Motion::RipplesFirst(pace) | Motion::RipplesOnly(pace) => Some(pace),
                Motion::Still | Motion::Moves => None,
            };
            self.swing_to_the_next_tips(ripple);
            self.changes = self.changes.wrapping_add(1);
            if ripple.is_none() {
                self.finish_the_swing();
            }
        }
        if !self.is_moving {
            self.finish_the_swing();
        }
        let [latest, seconds] = self.latest_and_swing();
        let shader = Parameters::default()
            .with("FLAPS", &[flaps_across as f32, FLAPS_DOWN as f32])
            .with("LAMP", &lamp(picture))
            .with("LAMP_BEFORE", &lamp(self.picture_before.unwrap_or(picture)))
            .with("SECONDS", &[seconds])
            .with("LATEST", &[latest])
            .with("FALLS_FLAT_FIRST", &[if self.ripple.is_some() { SHARE_OF_A_RIPPLE_SPENT_FALLING_FLAT } else { 0.0 }])
            .with_live("NOW", self.now())
            .of(&WALL)
            .texture(&self.flaps);
        let wakes_up = self.is_moving.then(|| {
            el().key(format!("wall {}", self.changes)).size(0.0, 0.0).on_mount(|_: &mut State, tx: &mut Tx| {
                tx.live_only();
                tx.wake_after(Duration::ZERO);
            })
        });
        el().size(wide, tall)
            .child(el().absolute(0.0, 0.0).size(wide, tall).image_filter(ImageFilter::Nearest).shader(shader))
            .child(el().absolute(0.0, 0.0).children(wakes_up))
    }

    fn latest_and_swing(&self) -> [f32; 2] {
        self.ripple.map_or([LATEST_IN_A_BEAT, SWING_IN_A_BEAT], |pace| [pace.wall_waits, pace.wall_swings])
    }

    fn now(&mut self) -> &Live<f32> {
        self.now.get_or_insert_with(|| Live::new(LONG_AFTER_ANY_SWING))
    }

    fn finish_the_swing(&mut self) {
        self.swing = Swing::Finished;
        self.picture_before = self.picture;
        self.ripple = None;
        self.now().snap(LONG_AFTER_ANY_SWING);
    }

    fn swing_to_the_next_tips(&mut self, ripple: Option<&'static Pace>) {
        let Some(picture) = self.picture else { return };
        self.from = std::mem::replace(&mut self.to, picture.tips(self.flaps_across, self.beat));
        self.ripple = ripple;
        self.now().snap(0.0);
        self.swing = Swing::AboutToStart;
        let across = self.flaps_across;
        let rgba = self.from.iter().zip(&self.to).enumerate().flat_map(|(i, (from, to))| {
            let (column, row) = (i % across, i / across);
            let from_the_corner = (column as f32 / across as f32 + row as f32 / FLAPS_DOWN as f32) / 2.0;
            let uneven = grain(column as i32 * 5 + 1, row as i32 * 3 + 2);
            let waits = if ripple.is_some() { from_the_corner * 0.8 + uneven * 0.2 } else { uneven };
            let byte = |part: f32| (part * f32::from(u8::MAX)).round() as u8;
            let is_signal = to.is_signal || from.is_signal && ripple.is_some();
            [byte(from.up), byte(to.up), (waits * 127.0) as u8 * 2 + u8::from(is_signal), u8::MAX]
        });
        self.flaps.set(across as u32, FLAPS_DOWN as u32, rgba.collect());
    }

    pub fn step(&mut self, clock: Seconds, tx: &mut Tx) -> bool {
        if !self.is_moving {
            return false;
        }
        if let Swing::AboutToStart = self.swing {
            self.swing = Swing::Since(clock);
        }
        let has_rippled = self.ripple.is_some();
        if let Swing::Since(starts) = self.swing {
            let passed = (clock - starts) as f32;
            let [latest, swing] = self.latest_and_swing();
            if passed < latest + swing {
                self.now().snap(passed);
                tx.wake_after(Duration::ZERO);
                return false;
            }
            self.finish_the_swing();
        }
        let Some(picture) = self.picture.filter(|picture| self.goes_on_moving && picture.moves()) else {
            return has_rippled;
        };
        let beat = seconds_of_a_beat(picture.weather);
        if has_rippled {
            self.next_beat_is_due = clock + beat;
        }
        if clock >= self.next_beat_is_due {
            self.beat += 1;
            self.beats = self.beats.wrapping_add(1);
            self.swing_to_the_next_tips(None);
            self.next_beat_is_due = clock + beat;
            tx.wake_after(Duration::ZERO);
        } else {
            tx.wake_after(Duration::from_secs_f64(self.next_beat_is_due - clock));
        }
        has_rippled
    }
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

fn lamp(picture: Picture) -> [f32; 3] {
    match picture.weather {
        _ if picture.is_dark => [0.80, 0.85, 0.97],
        Weather::Clear | Weather::Hot | Weather::Partly => [1.0, 0.985, 0.95],
        _ => [0.90, 0.95, 1.0],
    }
}
