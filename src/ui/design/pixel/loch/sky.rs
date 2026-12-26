use super::{Picture, WIDTH_THAT_ALL_COUNTS_ARE_FOR};
use crate::interpolation::lerp;
use crate::ui::design::noise::{grain, noise, noise_with_smaller_waves};
use crate::ui::design::pixel::dots::{LIGHTEST, Tone};
use std::f32::consts::TAU;

struct Cloud {
    across: f32,
    down: f32,
    wide: f32,
    tall: f32,
}

const FAIR_WEATHER_CLOUDS: &[Cloud] = &[
    Cloud { across: 0.08, down: 0.64, wide: 24.0, tall: 10.0 },
    Cloud { across: 0.8, down: 0.6, wide: 28.0, tall: 12.0 },
];
const HEAPS: &[Cloud] = &[
    Cloud { across: 0.12, down: 0.6, wide: 30.0, tall: 15.0 },
    Cloud { across: 0.72, down: 0.52, wide: 34.0, tall: 17.0 },
    Cloud { across: 0.45, down: 0.68, wide: 24.0, tall: 10.0 },
    Cloud { across: 1.02, down: 0.66, wide: 26.0, tall: 12.0 },
];

impl Picture<'_> {
    pub fn sky(&mut self) {
        let shore = self.loch.shore as f32;
        let (at_the_top, at_the_horizon) = if self.light.is_dark {
            (0.45, 1.35)
        } else if self.air.overcast > 0.0 {
            (1.0, 2.15)
        } else {
            (lerp(1.02, 1.1, self.light.from_noon_to_the_horizon), 2.15)
        };
        for y in self.loch.rows_above_the_water() {
            let bare = lerp(at_the_top, at_the_horizon, (y as f32 / shore).powf(1.25));
            for x in 0..self.sheet.wide {
                let dot = [x as f32, y as f32];
                let mut tone = bare;
                if let Some(sun) = self.light.visible_sun {
                    tone = self.with_the_sun(sun, dot, tone);
                }
                if let Some(moon) = self.light.visible_moon {
                    tone = self.with_the_crescent(moon, dot, tone);
                }
                *self.sheet.at(x, y) = tone;
            }
        }
    }

    fn with_the_sun(&self, sun: [f32; 2], dot: [f32; 2], sky: Tone) -> Tone {
        const BRIGHTEST_SKY_AROUND_IT: Tone = 2.7;
        let unit = self.loch.unit;
        let radius = if self.air.is_hot { 19.0 } else { 12.0 } * unit;
        let away = distance(dot, sun);
        if away < radius {
            return LIGHTEST;
        }
        let glow = 1.15 * (-(away - radius).max(0.0) / (17.0 * unit)).exp();
        let tone = (sky + glow).min(BRIGHTEST_SKY_AROUND_IT);
        if self.air.is_foggy { lerp(tone, 1.9, 0.35) } else { tone }
    }

    fn with_the_crescent(&self, moon: [f32; 2], dot: [f32; 2], sky: Tone) -> Tone {
        let unit = self.loch.unit;
        let radius = 9.0 * unit;
        let away = distance(dot, moon);
        let shadow = [moon[0] - 4.0 * unit, moon[1] - 2.0 * unit];
        if away < radius && distance(dot, shadow) > radius * 0.85 {
            return LIGHTEST;
        }
        sky + 0.7 * (-away / (20.0 * unit)).exp()
    }

    pub fn stars_and_overcast(&mut self, is_flash: bool) {
        const BRIGHTER_IN_A_FLASH: Tone = 0.8;
        let (overcast, has_stars) = (self.air.overcast, self.light.visible_moon.is_some());
        if overcast == 0.0 && !has_stars {
            return;
        }
        let drift = self.time * 0.012 * (1.0 + overcast);
        for y in self.loch.rows_above_the_water() {
            let down = y as f32 / self.loch.shore as f32;
            for x in (0..self.sheet.wide).filter(|&x| y < self.loch.tops_of_the_land[x as usize]) {
                let is_star = has_stars && self.is_a_star_that_shines(x, y, down);
                let tone = self.sheet.at(x, y);
                if is_star {
                    *tone = LIGHTEST;
                }
                if overcast > 0.0 {
                    let unit = self.loch.unit;
                    let cloud = noise_with_smaller_waves(x as f32 / 34.0 / unit + drift, y as f32 / 13.0 / unit);
                    let cloud = (0.25 + (cloud - 0.28) * 3.3 + down * 0.6).clamp(0.15, 2.7);
                    *tone = lerp(*tone, cloud, overcast * (1.25 - down * 0.75).clamp(0.0, 1.0));
                }
                if is_flash {
                    *tone += BRIGHTER_IN_A_FLASH;
                }
            }
        }
    }

    fn is_a_star_that_shines(&self, x: i32, y: i32, down: f32) -> bool {
        const BEATS_FROM_TWINKLE_TO_TWINKLE: i32 = 30;
        let is_star = down < 0.75 && grain(x * 7 + y, y * 3 + x) > 0.9945;
        let is_gone_for_a_moment = || grain(x, y) <= 0.3 && (self.time as i32 + x) % BEATS_FROM_TWINKLE_TO_TWINKLE <= 4;
        is_star && !is_gone_for_a_moment()
    }

    pub fn clouds(&mut self) {
        const FARTHEST_PAST_AN_EDGE: f32 = 45.0;
        let (air, light, unit) = (self.air, &self.light, self.loch.unit);
        let has_a_fair_sky = air.overcast == 0.0 && !air.is_foggy && !air.is_hot && !light.is_dark;
        let clouds = if air.has_clouds_with_gaps {
            HEAPS
        } else if has_a_fair_sky {
            FAIR_WEATHER_CLOUDS
        } else {
            return;
        };
        let round_trip = self.sheet.wide as f32 + 2.0 * FARTHEST_PAST_AN_EDGE * unit;
        let speed = if air.is_windy { 0.9 } else { 0.18 };
        for (own, cloud) in (0..).map(|i| i as f32).zip(clouds) {
            let travelled = self.time * speed * (1.0 + own * 0.2);
            let along = cloud.across * self.sheet.wide as f32 + travelled + FARTHEST_PAST_AN_EDGE * unit;
            self.cloud(cloud, own, along % round_trip - FARTHEST_PAST_AN_EDGE * unit);
        }
    }

    fn cloud(&mut self, cloud: &Cloud, own: f32, middle: f32) {
        const LIT_FROM: f32 = 0.38;
        const DARKER_AT_NIGHT: f32 = 0.45;
        let unit = self.loch.unit;
        let (wide, tall) = (cloud.wide * unit, cloud.tall * unit);
        let foot = (self.loch.shore as f32 * cloud.down).round();
        for x in (middle - wide).ceil() as i32..(middle + wide).ceil() as i32 {
            let away = x as f32 - middle;
            let round = (1.0 - (away / wide).powi(2)).max(0.0).sqrt();
            let height = tall * round * (0.45 + 0.75 * noise(away / 6.0 / unit + own * 9.0, own));
            for up in (0..height.ceil() as i32).map(|up| up as f32) {
                let part = up / tall;
                let is_lit = part > LIT_FROM || up > height - 2.0;
                let tone = if is_lit { 3.4 } else { 2.0 + part * 2.6 };
                let tone = if self.light.is_dark { tone * DARKER_AT_NIGHT } else { tone };
                self.sheet.put_near(x as f32, foot - up, tone);
            }
        }
    }

    pub fn fog(&mut self) {
        if !self.air.is_foggy {
            return;
        }
        let unit = self.loch.unit;
        for y in self.loch.rows_above_the_water() {
            let band = (1.5 - (y as f32 / self.loch.shore as f32 - 0.8).abs() * 2.6).clamp(0.0, 1.0);
            for x in 0..self.sheet.wide {
                let bank = noise_with_smaller_waves(x as f32 / 40.0 / unit + self.time * 0.01, y as f32 / 10.0 / unit);
                let tone = self.sheet.at(x, y);
                *tone = lerp(*tone, 2.25, (band * (0.45 + 0.75 * bank)).clamp(0.0, 1.0));
            }
        }
    }

    pub fn rain(&mut self) {
        const LEFT_FOR_EACH_DOT_DOWN: f32 = 0.4;
        if self.air.drops == 0.0 {
            return;
        }
        self.rings_on_the_water();
        let (wide, tall) = (self.sheet.wide as f32, self.sheet.tall as f32);
        for i in 0..self.count_for_this_size(self.air.drops) {
            let speed = 9.0 + grain(i, 33) * 5.0;
            let y = (grain(i, 32) * tall + self.time * speed) % (tall + 20.0) - 10.0;
            let x = grain(i, 34) * (wide + tall * LEFT_FOR_EACH_DOT_DOWN) - y * LEFT_FOR_EACH_DOT_DOWN;
            let tone = if grain(i, 35) > 0.4 { 3.3 } else { 2.3 };
            let long = (4.0 + grain(i, 31) * 5.0) as i32;
            for k in (0..long).map(|k| k as f32) {
                self.sheet.put_near(x - k * LEFT_FOR_EACH_DOT_DOWN, y + k, tone);
            }
        }
    }

    fn rings_on_the_water(&mut self) {
        const DOTS_OF_A_RING: i32 = 20;
        const AS_FLAT_AS_THE_WATER: f32 = 0.35;
        const BEATS_FROM_DROP_TO_DROP: f32 = 18.0;
        const BEATS_IT_LASTS: f32 = 14.0;
        let (wide, below) = (self.sheet.wide as f32, self.sheet.tall as f32 - self.loch.shore as f32);
        for i in 0..(14.0 * wide / WIDTH_THAT_ALL_COUNTS_ARE_FOR) as i32 {
            let since_the_first = self.time + (i * 5) as f32;
            let drop = (since_the_first / BEATS_FROM_DROP_TO_DROP) as i32;
            let age = since_the_first % BEATS_FROM_DROP_TO_DROP;
            if age >= BEATS_IT_LASTS {
                continue;
            }
            let x = grain(i, drop) * wide;
            let y = self.loch.shore as f32 + 8.0 + grain(i + 40, drop) * below * 0.65;
            for k in 0..DOTS_OF_A_RING {
                let (sin, cos) = (k as f32 / DOTS_OF_A_RING as f32 * TAU).sin_cos();
                self.sheet.put_near(x + cos * age * 0.55, y + sin * age * 0.55 * AS_FLAT_AS_THE_WATER, 2.8);
            }
        }
    }

    pub fn snow(&mut self) {
        let (wide, tall) = (self.sheet.wide as f32, self.sheet.tall as f32);
        for i in 0..self.count_for_this_size(self.air.flakes) {
            let y = (grain(i, 42) * tall + self.time * (1.0 + grain(i, 43) * 1.4)) % tall;
            let sway = (self.time * 0.12 + i as f32).sin() * 4.0;
            let x = (grain(i, 44) * wide + sway).rem_euclid(wide);
            let side = if grain(i, 45) > 0.55 { 2 } else { 1 };
            for (right, down) in (0..side).flat_map(|down| (0..side).map(move |right| (right, down))) {
                self.sheet.put_near(x + right as f32, y + down as f32, LIGHTEST);
            }
        }
    }

    pub fn wind(&mut self) {
        const STREAKS: i32 = 9;
        const LIFTED_AT_THE_END: f32 = 5.0;
        if !self.air.is_windy {
            return;
        }
        let wide = self.sheet.wide as f32;
        for i in 0..STREAKS {
            let long = 16.0 + grain(i, 60) * 26.0;
            let x = (grain(i, 61) * wide * 2.0 + self.time * 6.0) % (wide + 70.0) - 50.0;
            let y = self.loch.shore as f32 * (0.25 + grain(i, 62) * 0.65);
            let is_gap = |k: i32| (k + i) % 9 == 0;
            for k in (0..long as i32).filter(|&k| !is_gap(k)).map(|k| k as f32) {
                let lift = if k > long - LIFTED_AT_THE_END { 1.0 } else { 0.0 };
                self.sheet.put_near(x + k, y - lift, 3.3);
            }
        }
    }

    pub fn bolt(&mut self, number: u32) {
        const RIGHT_OF_THE_TEMPERATURE: f32 = 0.72;
        const THICK: i32 = 3;
        let mut x = self.sheet.wide as f32 * RIGHT_OF_THE_TEMPERATURE;
        for y in 0..(self.loch.shore as f32 * 0.82) as i32 {
            let bend = (y as f32 / (9.0 * self.loch.unit)) as i32;
            x += if grain(bend, 50 + number as i32 * 2) > 0.42 { -0.95 } else { 1.1 };
            (0..THICK).for_each(|i| self.sheet.put_near(x + i as f32, y as f32, LIGHTEST));
        }
    }
}

fn distance([x, y]: [f32; 2], [to_x, to_y]: [f32; 2]) -> f32 {
    (x - to_x).hypot(y - to_y)
}
