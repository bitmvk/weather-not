use super::colors::{Colors, Mode, Palette};
use super::dots::{Dots, Raster, Tone, color_of_a_tone, show, threshold};
use super::loch::{Loch, Moment};
use super::number::{Number, Turn};
use crate::ui::design::Seconds;
use crate::ui::design::rhythm::Rhythm;
use crate::ui::design::sight::Sight;
use crate::units::ZeroToOne;
use rune::{El, Pixels, Tx, el};

const BEAT: Seconds = 1.0 / 12.0;
const CHANGE_IN_A_BEAT: ZeroToOne = 0.13;

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub sight: Sight,
    pub temperature: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub mode: Mode,
    pub wide: usize,
    pub tall_landscape: usize,
    pub tall_with_the_bare_ground: usize,
    pub number: Option<Number>,
}

#[derive(Default)]
pub struct Stage {
    set: Option<Set>,
    pub rhythm: Rhythm,
}

struct Set {
    frame: Frame,
    loch: Loch,
    view: View,
    change: Option<Change>,
    pixels: Pixels,
}

struct Change {
    from: View,
    done: ZeroToOne,
}

impl Stage {
    pub fn show(&mut self, frame: Frame, view: View, is_moving: bool, raster: Raster) -> El {
        self.rhythm.is_moving = is_moving;
        let moment = Moment::after(self.rhythm.beats, !is_moving);
        let is_other_frame = self.set.as_ref().is_none_or(|set| set.frame != frame);
        if is_other_frame {
            self.set = None;
        }
        let set = self.set.get_or_insert_with(|| Set::new(frame, view.clone()));
        if set.change_to(view, is_moving) || is_other_frame {
            set.paint(moment);
        }
        let size = [frame.wide as i32, frame.tall_with_the_bare_ground as i32];
        el().absolute(0.0, 0.0).child(show(&set.pixels, size, raster)).children(self.rhythm.first_wake_up())
    }

    pub fn has_a_new_picture(&mut self, clock: Seconds, tx: &mut Tx) -> bool {
        let Some(set) = &mut self.set else { return false };
        let is_due = self.rhythm.has_a_new_beat(BEAT, clock, tx);
        if is_due {
            set.go_on_changing();
            set.paint(Moment::after(self.rhythm.beats, false));
        }
        is_due
    }
}

impl Set {
    fn new(frame: Frame, view: View) -> Set {
        let loch = Loch::whole([frame.wide, frame.tall_landscape]);
        Set { frame, loch, view, change: None, pixels: Pixels::new() }
    }

    fn change_to(&mut self, view: View, is_moving: bool) -> bool {
        const STILL_LOOKS_LIKE_THE_ONE_BEFORE: ZeroToOne = 0.4;
        if self.view == view {
            let is_cut_short = !is_moving && self.change.take().is_some();
            return is_cut_short;
        }
        let last = std::mem::replace(&mut self.view, view);
        let barely_left = self.change.take().filter(|change| change.done < STILL_LOOKS_LIKE_THE_ONE_BEFORE);
        let from = barely_left.map_or(last, |change| change.from);
        self.change = is_moving.then_some(Change { from, done: 0.0 });
        true
    }

    fn go_on_changing(&mut self) {
        if let Some(change) = &mut self.change {
            change.done += CHANGE_IN_A_BEAT;
        }
        self.change.take_if(|change| change.done >= 1.0);
    }

    fn paint(&mut self, moment: Moment) {
        let Frame { mode, wide, tall_landscape, tall_with_the_bare_ground, number } = self.frame;
        let tall = tall_with_the_bare_ground.max(tall_landscape);
        let new = Layer::new(&mut self.loch, &self.view, mode, moment);
        let old =
            self.change.as_ref().map(|change| (Layer::new(&mut self.loch, &change.from, mode, moment), change.done));
        let mut dots = Dots::paint(wide, tall, |x, y| {
            let dot = y as usize * wide + x as usize;
            let layer = match &old {
                Some((old, done)) if has_yet_to_change(x, y, tall, *done) => old,
                _ => &new,
            };
            Some(color_of_a_tone(layer.tones.get(dot).copied().unwrap_or(mode.tone_of_the_page()), x, y, layer.colors))
        });
        if let Some((number, temperature)) = number.zip(self.view.temperature.as_deref()) {
            let turn = self.change.as_ref().map_or(Turn::standing_still(temperature), |change| Turn {
                from: change.from.temperature.as_deref().unwrap_or_default(),
                to: temperature,
                done: (change.done * 1.2).min(1.0),
            });
            stamp(&mut dots, number, &turn, new.colors);
        }
        dots.put_on(&self.pixels);
    }
}

struct Layer {
    tones: Vec<Tone>,
    colors: Colors,
}

impl Layer {
    fn new(loch: &mut Loch, view: &View, mode: Mode, moment: Moment) -> Layer {
        Layer {
            tones: loch.paint(&view.sight, moment, mode.tone_of_the_page()),
            colors: Palette::under(&view.sight).landscape,
        }
    }
}

fn has_yet_to_change(x: i32, y: i32, tall: usize, done: ZeroToOne) -> bool {
    let above_the_foot = 1.0 - y as f32 / tall as f32;
    threshold(x, y) * 0.4 + above_the_foot * 0.6 > done
}

fn stamp(dots: &mut Dots, number: Number, turn: &Turn, colors: Colors) {
    let (shadow, ink) = (colors.ground(), colors.ink());
    for (right, down, color) in [(2, 1, shadow), (1, 1, shadow), (0, 0, ink)] {
        number.each_dot(turn, |x, y| dots.set(x + right, y + down, color));
    }
}

pub struct Cutout {
    pub mode: Mode,
    pub size: [usize; 2],
    pub tall_landscape: usize,
    pub left_out_at_the_top: usize,
    pub number: Option<Number>,
    pub cabin: Option<f32>,
}

impl Cutout {
    pub fn draw(&self, view: &View, raster: Raster, share_there: impl Fn(ZeroToOne, ZeroToOne) -> f32) -> El {
        let [wide, tall] = self.size;
        let mut loch = Loch::small([wide, self.tall_landscape], self.cabin);
        let Layer { tones, colors } = Layer::new(&mut loch, view, self.mode, Moment::STILL);
        let mut dots = Dots::paint(wide, tall, |x, y| {
            let (across, down) = (x as f32 / wide as f32, y as f32 / tall as f32);
            let tone = tones.get((y as usize + self.left_out_at_the_top) * wide + x as usize)?;
            let lets_the_ground_through = share_there(across, down) <= threshold(x, y);
            (!lets_the_ground_through).then(|| color_of_a_tone(*tone, x, y, colors))
        });
        if let Some((number, temperature)) = self.number.zip(view.temperature.as_deref()) {
            stamp(&mut dots, number, &Turn::standing_still(temperature), colors);
        }
        dots.draw(raster)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::design::sight::Weather;
    use std::time::{Duration, Instant};

    #[test]
    #[ignore = "prints how long things take: cargo test --release time_loch -- --ignored --nocapture"]
    fn time_loch() {
        const PICTURES: u32 = 400;
        let raster = Raster::new(2.625);
        let [wide, tall_landscape, tall_with_the_bare_ground] =
            [411.0, 411.0 * 1.5, 900.0].map(|points| raster.dots_to_cover(points));
        let number = Some(Number::fitting([12, 20], 34.0, wide as f32 * 0.6, 4));
        let frame = Frame { mode: Mode::Dark, wide, tall_landscape, tall_with_the_bare_ground, number };
        for (name, weather) in [("rain", Weather::Rain), ("partly cloudy", Weather::Partly)] {
            let sight = Sight { weather, from_sunrise_to_sunset: 0.4, from_sunset_to_sunrise: 0.3, is_dark: false };
            let mut set = Set::new(frame, View { sight, temperature: Some("12°".into()) });
            set.paint(Moment::STILL);
            let time = |beat| {
                let started = Instant::now();
                set.paint(Moment::after(beat, false));
                started.elapsed()
            };
            let mut taken: Vec<Duration> = (1..=PICTURES).map(time).collect();
            taken.sort();
            println!("{name}: {:?} for one picture, {:?} at best", taken[taken.len() / 2], taken[0]);
        }
    }
}
