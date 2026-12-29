use super::Picture;
use crate::interpolation::lerp;
use crate::ui::design::noise::{grain, noise_with_smaller_waves};
use crate::ui::design::pixel::dots::{DARKEST, LIGHTEST, Tone};

const SNOW_IN_THE_LIGHT: Tone = 3.2;

const CABIN: [&str; 12] = [
    "......................##...",
    "......................##...",
    "....RRRRRRRRRRRRRRRRRRR....",
    "...WRRRRRRRRRRRRRRRRRRRR...",
    "..WWWRRRRRRRRRRRRRRRRRRRR..",
    ".WWWWWRRRRRRRRRRRRRRRRRRRR.",
    "WWWWWWWDDDDDDDDDDDDDDDDDDDD",
    ".WWoWWWWWWWWWWWWWWWWWWWWW..",
    ".WWoWWWooWWooWWDDWWWooWWW..",
    ".WWWWWWooWWooWWDDWWWooWWW..",
    ".WWWWWWWWWWWWWWDDWWWWWWWWW.",
    "DDDDDDDDDDDDDDDDDDDDDDDDDD.",
];

impl Picture<'_> {
    pub fn mountain(&mut self) {
        let (loch, is_dark) = (self.loch, self.light.is_dark);
        let (unit, shore) = (loch.unit, loch.shore as f32);
        let tops = &loch.tops_of_the_mountain;
        let summit = tops[(loch.peak as usize).min(tops.len() - 1)];
        let is_lit_from_the_left = self.light.is_morning || self.air.overcast > 0.0;
        let haze_at_the_foot = if is_dark { 1.0 } else { 1.75 };
        for x in 0..self.sheet.wide {
            let across = x as f32;
            for y in (tops[x as usize].floor() as i32).max(0)..loch.shore {
                let down = y as f32;
                let rock = noise_with_smaller_waves(across / 7.0 / unit, down / 9.0 / unit);
                let ridge = loch.peak + (noise_with_smaller_waves(down / 8.0 / unit, 5.0) - 0.5) * 16.0 * unit;
                let is_left_face = across < ridge + (down - shore * 0.45) * 0.12;
                let is_lit = is_left_face == is_lit_from_the_left;
                let below_the_summit = (down - summit) / unit;
                let snow_ends = if is_lit { 16.0 + rock * 34.0 } else { 3.0 + rock * 22.0 };
                let mut tone = match (is_lit, below_the_summit < snow_ends) {
                    (true, true) => SNOW_IN_THE_LIGHT,
                    (false, true) => 1.75,
                    (true, false) => 1.7 + (rock - 0.5) * 0.8,
                    (false, false) => 0.95 + (rock - 0.5) * 0.8,
                };
                if self.is_dim() {
                    tone *= 0.72;
                }
                if self.air.is_white_on_the_ground && !is_dark {
                    tone += 0.5;
                }
                let haze = ((down / shore - 0.7) * 2.2).clamp(0.0, 1.0) * 0.7;
                *self.sheet.at(x, y) = lerp(tone, haze_at_the_foot, haze);
            }
        }
    }

    pub fn hills(&mut self) {
        let (loch, is_dark, is_white) = (self.loch, self.light.is_dark, self.air.is_white_on_the_ground);
        let shore = loch.shore as f32;
        let far_ground = if is_dark { 0.62 } else { 1.12 } + if is_white { 0.8 } else { 0.0 };
        let near_ground = if is_dark { 0.3 } else { 0.62 } + if is_white { 1.25 } else { 0.0 };
        for x in 0..self.sheet.wide {
            for y in (loch.tops_of_the_far_hills[x as usize].floor() as i32).max(0)..=loch.shore {
                self.sheet.put(x, y, far_ground + (grain(x, y) - 0.5) * 0.35);
            }
            for y in (loch.tops_of_the_near_hill[x as usize].floor() as i32).max(0)..=loch.shore {
                let up = (shore - y as f32) / shore;
                self.sheet.put(x, y, near_ground + (grain(x + 9, y) - 0.5) * 0.5 + up * 0.8);
            }
        }
    }

    pub fn land_in_front_of_the_sky(&mut self, land: &[Tone]) {
        let tops = &self.loch.tops_of_the_land;
        let wide = tops.len();
        let rows = self.sheet.tones.chunks_exact_mut(wide).zip(land.chunks_exact(wide));
        for (y, (row, land)) in self.loch.rows_above_the_water().zip(rows) {
            for ((tone, &land), _) in row.iter_mut().zip(land).zip(tops).filter(|(_, top)| y >= **top) {
                *tone = land;
            }
        }
    }

    pub fn mast(&mut self, is_lamp_on: bool) {
        let loch = self.loch;
        let x = (self.sheet.wide as f32 * 0.85).round() as i32;
        let hill = &loch.tops_of_the_near_hill;
        let foot = hill[(x as usize).min(hill.len() - 1)].round() as i32 + 2;
        let top = (loch.shore as f32 * 0.3).round() as i32;
        self.lattice(x, top, foot);
        for up in [0.28, 0.4] {
            self.dish(x, lerp(top as f32, foot as f32, up).round() as i32);
        }
        if is_lamp_on {
            self.lamp(x, top);
        }
    }

    fn lattice(&mut self, x: i32, top: i32, foot: i32) {
        const ROWS_FROM_BAR_TO_BAR: i32 = 7;
        const SINGLE_POLE_DOWN_TO: f32 = 0.25;
        for y in top..foot {
            let down = (y - top) as f32 / (foot - top) as f32;
            let half = ((0.6 + 5.0 * down * down) * self.loch.unit).round() as i32;
            self.sheet.put(x - half, y, DARKEST);
            self.sheet.put(x + half, y, DARKEST);
            if down < SINGLE_POLE_DOWN_TO {
                self.sheet.put(x, y, DARKEST);
                continue;
            }
            let row = (y - top) % ROWS_FROM_BAR_TO_BAR;
            let diagonal = x - half + (2 * half * row + 3) / (ROWS_FROM_BAR_TO_BAR - 1);
            self.sheet.put(diagonal, y, DARKEST);
            if row == 0 {
                (-half..half).for_each(|i| self.sheet.put(x + i, y, DARKEST));
            }
        }
    }

    fn dish(&mut self, x: i32, y: i32) {
        for left in 2..(7.0 * self.loch.unit).ceil() as i32 {
            for row in 0..3 {
                let is_inside = row == 1 && left > 3;
                self.sheet.put(x - left, y + row, if is_inside { 3.4 } else { DARKEST });
            }
        }
    }

    fn lamp(&mut self, x: i32, y: i32) {
        const LAMP: [[i32; 2]; 4] = [[0, -2], [1, -2], [0, -1], [1, -1]];
        const GLOW_IN_THE_DARK: [[i32; 2]; 4] = [[-3, -1], [4, -1], [0, -5], [1, -5]];
        LAMP.into_iter().for_each(|[right, down]| self.sheet.put(x + right, y + down, LIGHTEST));
        if self.is_dim() {
            GLOW_IN_THE_DARK.into_iter().for_each(|[right, down]| self.sheet.put(x + right, y + down, 2.5));
        }
    }

    pub fn pines(&mut self) {
        const ROWS_OF_A_BRANCH: i32 = 4;
        let bend = if self.air.is_windy { 2.5 * (self.time * 0.5).sin() } else { 0.0 };
        for pine in &self.loch.pines {
            for y in 0..pine.tall {
                let down = y as f32 / pine.tall as f32;
                let branch = 0.55 + 0.45 * (y % ROWS_OF_A_BRANCH) as f32 / (ROWS_OF_A_BRANCH - 1) as f32;
                let half = (down * pine.tall as f32 * 0.27 * branch + 0.4).round() as i32;
                let lean = bend * (1.0 - down) * (1.0 - down);
                for i in -half..=half {
                    let has_snow = self.air.is_white_on_the_ground && y % ROWS_OF_A_BRANCH < 2 && i < 1;
                    let is_in_the_shade = i > 0;
                    let tone = if has_snow {
                        SNOW_IN_THE_LIGHT
                    } else if is_in_the_shade {
                        0.05
                    } else {
                        0.35
                    };
                    self.sheet.put_near(
                        (pine.middle + i) as f32 + lean,
                        (self.loch.shore - pine.tall + y) as f32,
                        tone,
                    );
                }
            }
        }
    }

    pub fn cabin(&mut self) {
        let Some(across) = self.loch.cabin else { return };
        let (light, air) = (&self.light, self.air);
        let left = (self.sheet.wide as f32 * across).round() as i32;
        let top = self.loch.shore - CABIN.len() as i32;
        let is_someone_reading = light.is_dark || air.overcast > 0.9 || light.from_noon_to_the_horizon > 0.8;
        let roof = if air.is_white_on_the_ground { SNOW_IN_THE_LIGHT } else { DARKEST };
        let wall = if light.is_dark { 1.3 } else { 2.9 };
        let window = if is_someone_reading { LIGHTEST } else { 0.2 };
        for (y, row) in (top..).zip(CABIN) {
            for (x, dot) in (left..).zip(row.bytes()) {
                let tone = match dot {
                    b'#' => 2.0,
                    b'R' => roof,
                    b'W' => wall,
                    b'o' => window,
                    b'D' => DARKEST,
                    b'.' => continue,
                    _ => panic!("the cabin has no {:?}", dot as char),
                };
                self.sheet.put(x, y, tone);
            }
        }
    }

    pub fn grass_and_reeds(&mut self, tone: Tone) {
        let (tall, unit) = (self.sheet.tall as f32, self.loch.unit);
        let (pace, reach) = if self.air.is_windy { (0.5, 2.0) } else { (0.09, 0.7) };
        for x in 0..self.sheet.wide {
            let lean = ((self.time * pace + x as f32 * 0.2).sin() * reach).round() as i32;
            for y in self.loch.tops_of_the_grass[x as usize].floor() as i32..self.sheet.tall {
                let is_tip = (y as f32) < tall * 0.92;
                self.sheet.put(x + if is_tip { lean } else { 0 }, y, tone);
            }
        }
        if self.loch.has_reeds {
            self.reeds(pace, tone);
        }
        for y in (tall - 7.0 * unit).floor() as i32..self.sheet.tall {
            (0..self.sheet.wide).for_each(|x| self.sheet.put(x, y, tone));
        }
    }

    fn reeds(&mut self, pace: f32, tone: Tone) {
        const ON_THE_LEFT: i32 = 6;
        const ALL: i32 = 9;
        let (wide, tall, unit) = (self.sheet.wide as f32, self.sheet.tall as f32, self.loch.unit);
        let reach = if self.air.is_windy { 3.0 } else { 1.0 };
        for i in 0..ALL {
            let own = i as f32;
            let across = if i < ON_THE_LEFT { 0.03 + own * 0.035 } else { 0.86 + (own - 6.0) * 0.05 };
            let height = (24.0 + grain(i, 70) * 22.0) * unit;
            let lean = (self.time * pace + own).sin() * reach;
            for y in 0..height.ceil() as i32 {
                let x = across * wide + lean * (1.0 - y as f32 / height);
                let down = tall - 14.0 * unit - height + y as f32;
                self.sheet.put_near(x, down, tone);
                let is_thick_head = y > 2 && (y as f32) < 9.0 * unit;
                if is_thick_head {
                    self.sheet.put_near(x + 1.0, down, tone);
                    self.sheet.put_near(x - 1.0, down, tone);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CABIN;

    #[test]
    fn the_cabin_has_no_ragged_rows() {
        assert!(CABIN.iter().all(|row| row.len() == CABIN[0].len()));
    }
}
