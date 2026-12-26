use super::Picture;
use crate::interpolation::lerp;
use crate::ui::design::noise::noise;
use crate::ui::design::pixel::dots::{DARKEST, LIGHTEST, Tone};

impl Picture<'_> {
    pub fn waterline(&mut self) {
        (0..self.sheet.wide).for_each(|x| self.sheet.put(x, self.loch.shore, DARKEST));
    }

    pub fn water(&mut self) {
        const DEEPER_THAN_HIGH: f32 = 1.5;
        let (shore, unit, time) = (self.loch.shore, self.loch.unit, self.time);
        let (tall, is_dark) = (self.sheet.tall as f32, self.light.is_dark);
        let swell_of_the_wind = if self.air.is_windy { 1.8 } else { 1.0 };
        let deep: Tone = if is_dark { 0.75 } else { 1.45 };
        for y in shore + 1..self.sheet.tall {
            let (down, below) = (y as f32, (y - shore) as f32);
            let swell = (1.0 + below * 0.07) * swell_of_the_wind * 4.0;
            let mirrored = ((shore as f32 - below * DEEPER_THAN_HIGH).round() as i32).clamp(0, shore - 1);
            let clear = (0.25 + below / tall * 0.7).clamp(0.0, 1.0);
            let half_of_the_path = self.half_of_the_path_of_light(below, down);
            for x in 0..self.sheet.wide {
                let across = x as f32;
                let ripple = noise(across / 11.0 / unit, down / 1.6 / unit + time * 0.16) - 0.5;
                let from = ((across + ripple * swell).round() as i32).clamp(0, self.sheet.wide - 1);
                let mirror = lerp(*self.sheet.at(from, mirrored), deep, clear);
                let tone = (mirror + self.streak(across, down)).min(2.75);
                *self.sheet.at(x, y) = self.glint(across, down, half_of_the_path).unwrap_or(tone);
            }
        }
    }

    fn half_of_the_path_of_light(&self, below: f32, down: f32) -> f32 {
        let narrower_at_night = if self.light.is_dark { 0.55 } else { 1.0 };
        (5.0 + below * 0.26) * narrower_at_night * (0.6 + 0.8 * noise(down * 0.7, self.time * 0.12))
    }

    fn streak(&self, across: f32, down: f32) -> Tone {
        let unit = self.loch.unit;
        match noise(across / 24.0 / unit + self.time * 0.02, down / 2.3 / unit) {
            light if light > 0.68 => {
                if self.light.is_dark {
                    0.4
                } else {
                    0.75
                }
            }
            dark if dark < 0.27 => -0.45,
            _ => 0.0,
        }
    }

    fn glint(&self, across: f32, down: f32, half_of_the_path: f32) -> Option<Tone> {
        let [shine, _] = self.light.visible_sun.or(self.light.visible_moon)?;
        let away = (across - shine).abs();
        if away >= half_of_the_path {
            return None;
        }
        let wave = noise(across / 4.0 / self.loch.unit, down * 0.9 - self.time * 0.2);
        let is_glint = wave > 0.36 + away / half_of_the_path * 0.25;
        is_glint.then_some(if self.air.is_foggy { 2.8 } else { LIGHTEST })
    }

    pub fn boat(&mut self) {
        const LONG: i32 = 15;
        let left = (self.sheet.wide as f32 * 0.58).round() as i32;
        let y = self.loch.shore + (20.0 * self.loch.unit).round() as i32;
        for i in 0..LONG {
            let is_end = i == 0 || i == LONG - 1;
            self.sheet.put(left + i, y - i32::from(is_end), 2.9);
            if !is_end {
                self.sheet.put(left + i, y + 1, DARKEST);
            }
        }
    }
}
