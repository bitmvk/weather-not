use super::paper::Inks;
use super::signs::{ACROSS, DOWN, Sheet, Sign, signs_that_look_like};
use crate::interpolation::{lerp, smoothstep};
use crate::ui::design::letterpress::{Typeface, ink_of};
use crate::ui::design::noise::{grain, noise_with_smaller_waves};
use crate::ui::design::sight::Weather;
use crate::ui::palette::Rgb;
use crate::units::ZeroToOne;
use std::f32::consts::TAU;

const WIDTH_THAT_ALL_PLACES_ARE_FOR: f32 = 360.0;
const HEIGHT_THAT_ALL_SIZES_ARE_FOR: f32 = 368.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    Black,
    Quiet,
    Red,
    Blue,
    Orange,
    Violet,
    Sun,
    Rays,
}

impl Ink {
    fn on(self, inks: &Inks) -> Rgb {
        match self {
            Ink::Black => inks.black,
            Ink::Quiet => inks.quiet,
            Ink::Red => inks.red,
            Ink::Blue => inks.blue,
            Ink::Orange => inks.orange,
            Ink::Violet => inks.violet,
            Ink::Sun => inks.sun,
            Ink::Rays => inks.rays,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub weather: Weather,
    pub is_night: bool,
    pub inks: Inks,
    pub temperature: String,
    pub size: [usize; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    First,
    Second,
}

struct Area {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

struct Number {
    left_top: [f32; 2],
    size: f32,
    most_wide: f32,
    paper_around_it: usize,
}

struct Drawing<'a> {
    scene: &'a Scene,
    wide: usize,
    tall: usize,
    times: f32,
    density: Vec<f32>,
    ink: Vec<Ink>,
}

fn round_light([x, y]: [f32; 2], [from_left, from_top, from_the_front]: [f32; 3]) -> ZeroToOne {
    let towards_us = (1.0 - x * x - y * y).max(0.0).sqrt();
    (from_left * x + from_top * y + from_the_front * towards_us).clamp(0.0, 1.0)
}

impl Drawing<'_> {
    fn width(&self) -> f32 {
        self.wide as f32
    }

    fn height(&self) -> f32 {
        self.tall as f32
    }

    fn x(&self, at: f32) -> f32 {
        at / WIDTH_THAT_ALL_PLACES_ARE_FOR * self.width()
    }

    fn whole(&self) -> Area {
        Area { left: 0.0, top: 0.0, right: self.width(), bottom: self.height() }
    }

    fn shade(&mut self, area: Area, shade: impl Fn([f32; 2], f32) -> Option<(f32, Ink)>) {
        let within = |v: f32, most: usize| v.clamp(0.0, most as f32) as usize;
        for y in within(area.top, self.tall)..within(area.bottom.ceil(), self.tall) {
            for x in within(area.left, self.wide)..within(area.right.ceil(), self.wide) {
                let at = y * self.wide + x;
                if let Some((density, ink)) = shade([x as f32 + 0.5, y as f32 + 0.5], self.density[at]) {
                    (self.density[at], self.ink[at]) = (density, ink);
                }
            }
        }
    }

    fn around([x, y]: [f32; 2], reach: f32) -> Area {
        Area { left: x - reach, top: y - reach, right: x + reach, bottom: y + reach }
    }

    fn sun(&mut self, middle: [f32; 2], radius: f32, rays: [f32; 2], pose: Pose) {
        const COUNT_OF_RAYS: f32 = 16.0;
        const BEFORE_THE_RAYS: f32 = 9.0;
        let is_on_dark_paper = self.scene.inks.is_dark;
        let long = rays[0].max(rays[1]);
        self.shade(Drawing::around(middle, radius + BEFORE_THE_RAYS + long), |[x, y], _| {
            let (across, down) = (x - middle[0], y - middle[1]);
            let from_the_middle = across.hypot(down);
            if from_the_middle < radius {
                let light = round_light([across / radius, down / radius], [-0.5, -0.55, 0.66]);
                let grain = 0.1 * (noise_with_smaller_waves(x / 40.0, y / 30.0) - 0.5);
                let shade = if is_on_dark_paper { 0.18 + 0.72 * light } else { 0.2 + 0.62 * (1.0 - light).powf(1.1) };
                return Some((shade + grain, Ink::Sun));
            }
            let turn = down.atan2(across) / TAU * COUNT_OF_RAYS + 0.5;
            let is_even = turn.floor().rem_euclid(2.0) == 0.0;
            let ray = rays[usize::from(is_even == (pose == Pose::Second))];
            let along = (from_the_middle - radius - BEFORE_THE_RAYS) / ray;
            let from_the_middle_of_the_ray = (turn.rem_euclid(1.0) - 0.5).abs() * 2.0;
            let is_in = (0.0..1.0).contains(&along) && from_the_middle_of_the_ray < 0.62 * (1.0 - along) + 0.05;
            is_in.then_some((0.8, Ink::Rays))
        });
    }

    fn moon(&mut self, middle: [f32; 2], radius: f32) {
        const CRATERS: [[f32; 3]; 6] = [
            [-0.35, -0.3, 0.2],
            [0.05, 0.12, 0.15],
            [-0.45, 0.3, 0.15],
            [-0.02, -0.58, 0.12],
            [-0.1, 0.62, 0.13],
            [-0.68, -0.02, 0.1],
        ];
        let is_on_dark_paper = self.scene.inks.is_dark;
        self.shade(Drawing::around(middle, radius), |[x, y], _| {
            let (across, down) = ((x - middle[0]) / radius, (y - middle[1]) / radius);
            if across.hypot(down) >= 1.0 {
                return None;
            }
            let light = round_light([across, down], [-0.72, -0.35, 0.5]);
            let mut shade =
                if is_on_dark_paper { 0.12 + 0.95 * light.powf(0.75) } else { 0.12 + 0.8 * (1.0 - light).powf(1.2) };
            for [left, top, size] in CRATERS {
                let from_its_middle = (across - left).hypot(down - top) / size;
                shade *= match from_its_middle {
                    d if d < 1.0 && is_on_dark_paper => 0.45 + 0.2 * d,
                    d if d < 1.0 => 1.7 - 0.3 * d,
                    d if d < 1.3 => 1.15,
                    _ => 1.0,
                };
            }
            Some((shade, Ink::Orange))
        });
    }

    fn cloud(&mut self, middle: [f32; 2], size: f32, ink: Ink) {
        const PUFFS: [[f32; 3]; 7] = [
            [-78.0, 14.0, 30.0],
            [-46.0, -10.0, 40.0],
            [0.0, -26.0, 52.0],
            [48.0, -8.0, 42.0],
            [82.0, 14.0, 30.0],
            [20.0, 10.0, 46.0],
            [-20.0, 12.0, 46.0],
        ];
        const REACH: f32 = 112.0;
        const FLAT_FOOT: f32 = 34.0;
        const OUTLINE: f32 = 0.93;
        let is_on_dark_paper = self.scene.inks.is_dark;
        let area = Area { bottom: middle[1] + FLAT_FOOT * size, ..Drawing::around(middle, REACH * size) };
        self.shade(area, |[x, y], _| {
            let (mut nearest, mut light) = (f32::MAX, 0.0_f32);
            for [left, top, radius] in PUFFS {
                let across = (x - middle[0] - left * size) / (radius * size);
                let down = (y - middle[1] - top * size) / (radius * size);
                let from_its_middle = across.hypot(down);
                nearest = nearest.min(from_its_middle);
                if from_its_middle < 1.0 {
                    light = light.max(round_light([across, down], [-0.45, -0.7, 0.55]));
                }
            }
            if nearest >= 1.0 {
                return None;
            }
            let shade = if is_on_dark_paper {
                0.12 + 0.9 * light
            } else if nearest > OUTLINE {
                1.0
            } else {
                let grain = 0.2 * (noise_with_smaller_waves(x / 60.0 + size, y / 30.0) - 0.5);
                0.16 + 0.95 * (1.0 - light).powf(1.15) + grain
            };
            Some((shade.clamp(0.0, 1.0), ink))
        });
    }

    fn sea(&mut self, middle_of_the_glitter: f32, pose: Pose) {
        const DEEP: f32 = 44.0;
        const WAVE: f32 = DEEP / 3.0;
        const HALF_OF_THE_GLITTER: f32 = 60.0;
        let shore = self.height() - DEEP;
        let drift = if pose == Pose::First { 1.0 } else { 2.2 };
        self.shade(Area { top: shore, ..self.whole() }, |[x, y], _| {
            let from_the_shore = y - shore;
            let is_crest = (x * 0.075 + (from_the_shore / WAVE).floor() * 2.1 + drift).sin() > 0.1
                && from_the_shore % WAVE < WAVE / 2.0;
            let glitters = (x - middle_of_the_glitter).abs() < HALF_OF_THE_GLITTER - from_the_shore * 0.4;
            Some((if is_crest { 1.0 } else { 0.25 } * if glitters { 0.25 } else { 1.0 }, Ink::Blue))
        });
    }

    fn town(&mut self, shade: f32, ink: Ink, times: f32, has_snow_on_the_roofs: bool) {
        const HOUSES: [[f32; 3]; 9] = [
            [0.0, 40.0, 44.0],
            [40.0, 70.0, 64.0],
            [70.0, 112.0, 38.0],
            [112.0, 150.0, 76.0],
            [150.0, 196.0, 48.0],
            [196.0, 232.0, 60.0],
            [232.0, 290.0, 34.0],
            [290.0, 326.0, 66.0],
            [326.0, 362.0, 46.0],
        ];
        const STREET: f32 = 362.0;
        const WINDOW: [f32; 2] = [8.0, 12.0];
        const WINDOWS_APART: f32 = 16.0;
        const SHARE_THAT_IS_LIT: ZeroToOne = 0.45;
        let ground = self.height();
        let streets = (self.width() / STREET).ceil() as usize;
        let houses = (0..streets).flat_map(|street| {
            HOUSES.map(|[left, right, high]| {
                [left + street as f32 * STREET, right + street as f32 * STREET, high * times]
            })
        });
        for [left, right, high] in houses {
            let roof = ground - high;
            self.shade(Area { left, top: roof, right, bottom: ground }, |[x, y], _| {
                let is_under_snow = has_snow_on_the_roofs && y - roof < 7.0;
                let is_edge = x - left < 2.2 || y - roof < 3.0 || is_under_snow;
                Some((if is_edge { 1.0 } else { shade }, if is_under_snow { Ink::Blue } else { ink }))
            });
            let rows = ((high - WINDOWS_APART - 6.0) / WINDOWS_APART).ceil().max(0.0) as i32;
            let columns = ((right - left - 16.0) / WINDOWS_APART).ceil().max(0.0) as i32;
            for (row, column) in (0..rows).flat_map(|row| (0..columns).map(move |column| (row, column))) {
                let is_lit = grain(left as i32 + column * 7, row * 13 + 5) < SHARE_THAT_IS_LIT;
                if is_lit {
                    let x = left + 8.0 + column as f32 * WINDOWS_APART;
                    let y = roof + (row + 1) as f32 * WINDOWS_APART;
                    let window = Area { left: x, top: y, right: x + WINDOW[0], bottom: y + WINDOW[1] };
                    self.shade(window, |_, _| Some((1.0, Ink::Orange)));
                }
            }
        }
    }

    fn bolt(&mut self) {
        const CORNERS: [[f32; 2]; 7] =
            [[22.0, -10.0], [-30.0, 64.0], [-2.0, 64.0], [-26.0, 134.0], [46.0, 46.0], [14.0, 46.0], [44.0, -10.0]];
        const PAPER_AROUND_IT: usize = 5;
        let (left, top, size) = (self.x(214.0), self.height() * 0.42, self.times);
        let mut path = tiny_skia::PathBuilder::new();
        for (i, [x, y]) in CORNERS.into_iter().enumerate() {
            let [x, y] = [left + x * size, top + y * size];
            if i == 0 { path.move_to(x, y) } else { path.line_to(x, y) }
        }
        path.close();
        let ink = if self.scene.inks.is_dark { Ink::Orange } else { Ink::Red };
        self.stamp(&ink_of(path.finish().as_ref(), [self.wide, self.tall]), PAPER_AROUND_IT, 1.0, ink);
    }

    fn stamp(&mut self, shape: &[u8], paper_around_it: usize, density: f32, ink: Ink) {
        let around = widened(shape, [self.wide, self.tall], paper_around_it);
        for (i, (shape, around)) in shape.iter().zip(around).enumerate() {
            if around > 0 {
                let [shape, around] = [*shape, around].map(|v| f32::from(v) / f32::from(u8::MAX));
                self.density[i] = self.density[i] * (1.0 - around) + shape * density;
                self.ink[i] = ink;
            }
        }
    }

    fn sky(&mut self, ink: Ink, shade: impl Fn([f32; 2], f32) -> f32) {
        const NOTHING: f32 = 0.03;
        self.shade(self.whole(), |[x, y], drawn| {
            let cloudy = noise_with_smaller_waves(x / 120.0 + 9.0, y / 50.0);
            let wash = shade([x, y], cloudy);
            (drawn < NOTHING && wash > 0.0).then_some((wash, ink))
        });
    }

    fn fog(&mut self) {
        const BAND: f32 = 32.0;
        let (top, is_on_dark_paper) = (self.height() * 0.3, self.scene.inks.is_dark);
        self.shade(Area { top, ..self.whole() }, |[x, y], drawn| {
            let row = ((y - top) / BAND).floor();
            let inside = ((y - top) / BAND).fract();
            let long = noise_with_smaller_waves(x / 150.0 + row * 3.7, row * 5.3);
            let is_bank = long > 0.42 && inside < 0.55;
            let bank = if is_on_dark_paper { 0.55 } else { 0.42 };
            Some(if is_bank {
                (bank * smoothstep(((long - 0.42) * 6.0).min(1.0)), Ink::Quiet)
            } else {
                (drawn * 0.32, Ink::Quiet)
            })
        });
    }

    fn gusts(&mut self, pose: Pose) {
        const LINES: [[f32; 4]; 4] = [
            [20.0, 0.50, 232.0, 26.0],
            [70.0, 0.60, 214.0, -24.0],
            [10.0, 0.70, 150.0, 20.0],
            [150.0, 0.76, 130.0, -18.0],
        ];
        const HALF_A_LINE: f32 = 4.4;
        const TURNS_BACK_FOR: f32 = 4.3;
        let shift = if pose == Pose::First { 0.0 } else { 12.0 };
        for [left, down, long, curl] in LINES {
            let (from, y, end) = (self.x(left) + shift, self.height() * down, self.x(left + long) + shift);
            let (radius, middle) = (curl.abs(), y - curl);
            let area = Area {
                left: from,
                top: y - 2.2 * radius - 9.0,
                right: end + radius + 9.0,
                bottom: y + 2.2 * radius + 9.0,
            };
            self.shade(area, |[at_x, at_y], _| {
                let is_on_the_line = (from..end).contains(&at_x) && (at_y - y).abs() < HALF_A_LINE;
                let (across, up) = (at_x - end, (at_y - middle) * curl.signum());
                let turned = across.atan2(up).rem_euclid(TAU);
                let is_on_the_curl = (across.hypot(up) - radius).abs() < HALF_A_LINE && turned < TURNS_BACK_FOR;
                (is_on_the_line || is_on_the_curl).then_some((0.85, Ink::Blue))
            });
        }
    }

    fn number(&mut self, number: Number) {
        const TWICE_AS_DARK_AS_ANYTHING: f32 = 2.0;
        if self.scene.temperature.is_empty() {
            return;
        }
        let Number { left_top: [left, top], size, most_wide, paper_around_it } = number;
        let typeface = Typeface::heaviest_archivo();
        let (_, width_per_size) = typeface.write(&self.scene.temperature, 1.0, [0.0, 0.0]);
        let size = size.min(most_wide / width_per_size);
        let baseline = top + typeface.ascent_per_size * size;
        let (path, _) = typeface.write(&self.scene.temperature, size, [left, baseline]);
        let shape = ink_of(path.as_ref(), [self.wide, self.tall]);
        self.stamp(&shape, paper_around_it, TWICE_AS_DARK_AS_ANYTHING, Ink::Black);
    }

    fn number_over_the_picture(&self) -> Number {
        const LEFT: f32 = 20.0;
        const SIZE: f32 = 128.0;
        const MOST_OF_THE_WIDTH: ZeroToOne = 0.62;
        const PAPER_AROUND_IT: f32 = 13.0;
        Number {
            left_top: [self.x(LEFT).min(LEFT * self.times), self.height() * 0.05],
            size: SIZE * self.times,
            most_wide: self.width() * MOST_OF_THE_WIDTH,
            paper_around_it: (PAPER_AROUND_IT * self.times).ceil() as usize,
        }
    }

    fn draw(&mut self, pose: Pose) {
        let (width, height, times) = (self.width(), self.height(), self.times);
        let is_dark = self.scene.inks.is_dark;
        let grey_sky = |s: &mut Self| {
            let [most, share_of_the_height] = if s.scene.is_night { [0.44, 0.62] } else { [0.34, 0.6] };
            s.sky(Ink::Quiet, |[_, y], cloudy| {
                if y > share_of_the_height * height {
                    return 0.0;
                }
                (most - 0.4 * y / height).clamp(0.0, 1.0) * (0.5 + cloudy)
            });
        };
        let clouds = |s: &mut Self, ink: Ink, [first, second]: [[f32; 3]; 2]| {
            for [x, y, size] in [first, second] {
                s.cloud([s.x(x), height * y], size * times, ink);
            }
        };
        let over_the_town = [[78.0, 0.30, 1.0], [270.0, 0.27, 1.28]];
        match self.scene.weather {
            weather @ (Weather::Clear | Weather::Hot | Weather::Cold | Weather::Partly) if self.scene.is_night => {
                let middle = [self.x(258.0), height * if weather == Weather::Partly { 0.40 } else { 0.47 }];
                self.moon(middle, 78.0 * times);
                if weather == Weather::Partly {
                    self.cloud([self.x(236.0), height * 0.64], 1.0 * times, Ink::Black);
                }
                let shade = if is_dark { 0.5 } else { 0.42 };
                self.town(shade, Ink::Blue, times, weather == Weather::Cold);
                self.sky(Ink::Quiet, |[_, y], cloudy| 0.34 * y / height * (0.4 + cloudy) * 0.8);
            }
            weather @ (Weather::Clear | Weather::Hot | Weather::Cold | Weather::Partly) => {
                let middle = [self.x(262.0), height * if weather == Weather::Partly { 0.40 } else { 0.5 }];
                let (radius, rays) = match weather {
                    Weather::Hot => (78.0, [58.0, 48.0]),
                    Weather::Cold => (56.0, [34.0, 22.0]),
                    _ => (70.0, [56.0, 36.0]),
                };
                self.sun(middle, radius * times, rays.map(|ray| ray * times), pose);
                if weather == Weather::Partly {
                    self.cloud([self.x(240.0), height * 0.66], 1.05 * times, Ink::Black);
                }
                self.sea(middle[0], pose);
                let ink = if weather == Weather::Hot { Ink::Orange } else { Ink::Blue };
                self.sky(ink, |[x, y], cloudy| {
                    let from_the_sun = (x - middle[0]).hypot(y - middle[1]) / times;
                    let clear_of_the_sun = smoothstep(((from_the_sun - 118.0) / 72.0).clamp(0.0, 1.0));
                    0.30 * (1.0 - y / (height * 0.8)).max(0.0) * (0.6 + 0.8 * cloudy) * clear_of_the_sun
                });
            }
            Weather::Storm => {
                clouds(self, Ink::Violet, [[96.0, 0.27, 1.2], [276.0, 0.33, 1.15]]);
                self.town(0.42, Ink::Black, 0.9 * times, false);
                if pose == Pose::First {
                    self.bolt();
                }
                grey_sky(self);
            }
            Weather::Fog => {
                self.town(0.42, Ink::Black, 1.2 * times, false);
                grey_sky(self);
                self.fog();
            }
            Weather::Wind => {
                clouds(self, Ink::Black, [[70.0, 0.27, 0.9], [276.0, 0.22, 1.05]]);
                self.town(0.42, Ink::Black, 0.8 * times, false);
                self.gusts(pose);
                grey_sky(self);
            }
            Weather::Cloudy => {
                self.cloud([self.x(200.0), height * 0.30], 1.1 * times, Ink::Quiet);
                clouds(self, Ink::Black, [[100.0, 0.56, 1.05], [272.0, 0.50, 1.25]]);
                self.town(0.42, Ink::Black, 0.9 * times, false);
                grey_sky(self);
            }
            weather @ (Weather::Drizzle | Weather::Rain | Weather::Snow | Weather::Ice) => {
                clouds(self, Ink::Black, over_the_town);
                self.town(0.42, Ink::Black, 0.9 * times, weather == Weather::Snow);
                grey_sky(self);
            }
        }
        let a_little_darker = 1.2;
        self.density.iter_mut().for_each(|v| *v *= a_little_darker);
        self.number(self.number_over_the_picture());
        self.leave_the_edges_to_the_holes(width);
    }

    fn leave_the_edges_to_the_holes(&mut self, width: f32) {
        const EDGE: f32 = 15.0;
        let edge = (EDGE * self.times) as usize;
        let last = width as usize - edge.min(width as usize);
        for row in self.density.chunks_exact_mut(self.wide) {
            row[..edge.min(width as usize)].fill(0.0);
            row[last..].fill(0.0);
        }
    }

    fn ink_near(&self, column: usize, row: usize) -> Ink {
        let (x, y) = (column * ACROSS + ACROSS / 2, row * DOWN + DOWN / 2);
        let near = (y - DOWN / 2..y + DOWN / 2).flat_map(|y| (x - ACROSS / 2..x + ACROSS / 2).map(move |x| [x, y]));
        let darkest = near.map(|[x, y]| y * self.wide + x).max_by(|&a, &b| self.density[a].total_cmp(&self.density[b]));
        darkest.map_or(Ink::Black, |at| self.ink[at])
    }
}

fn widened(shape: &[u8], [wide, tall]: [usize; 2], by: usize) -> Vec<u8> {
    let widest = |line: &[u8], out: &mut [u8]| {
        for (i, out) in out.iter_mut().enumerate() {
            *out = line[i.saturating_sub(by)..(i + by + 1).min(line.len())].iter().copied().max().unwrap_or(0);
        }
    };
    let mut across = vec![0; shape.len()];
    for (row, out) in shape.chunks_exact(wide).zip(across.chunks_exact_mut(wide)) {
        widest(row, out);
    }
    let mut out = vec![0; shape.len()];
    let mut widened_column = vec![0; tall];
    for x in 0..wide {
        let column: Vec<u8> = (0..tall).map(|y| across[y * wide + x]).collect();
        widest(&column, &mut widened_column);
        widened_column.iter().enumerate().for_each(|(y, v)| out[y * wide + x] = *v);
    }
    out
}

pub fn print_field([columns, rows]: [usize; 2], shade: impl Fn([f32; 2]) -> (f32, Rgb)) -> Sheet {
    let (wide, tall) = (columns * ACROSS, rows * DOWN);
    let at = |i: usize| [(i % wide) as f32 + 0.5, (i / wide) as f32 + 0.5];
    let density = (0..wide * tall).map(|i| shade(at(i)).0).collect();
    let mut sheet = Sheet::blank(columns, rows);
    for (i, sign) in signs_that_look_like(density, [wide, tall]).into_iter().enumerate() {
        let (column, row) = (i % columns, i / columns);
        let [x, y] = [(column * ACROSS) as f32 + 0.5, (row * DOWN) as f32 + 0.5];
        let down = (0..DOWN).map(|k| shade([x + ACROSS as f32 / 2.0, y + k as f32]));
        let (_, ink) = down.max_by(|a, b| a.0.total_cmp(&b.0)).expect("a sign has some height");
        sheet.put(column, row, sign, ink);
    }
    sheet
}

impl Scene {
    pub fn draw(&self, pose: Pose) -> Sheet {
        self.printed(|drawing| drawing.draw(pose))
    }

    pub fn draw_only_the_number(&self) -> Sheet {
        const OF_THE_HEIGHT: ZeroToOne = 1.18;
        const ABOVE_THE_DIGITS: f32 = 0.17;
        self.printed(|drawing| {
            let size = drawing.height() * OF_THE_HEIGHT;
            let left_top = [0.0, -size * ABOVE_THE_DIGITS];
            drawing.number(Number { left_top, size, most_wide: drawing.width(), paper_around_it: 0 });
        })
    }

    fn printed(&self, draw: impl FnOnce(&mut Drawing)) -> Sheet {
        let [columns, rows] = self.size;
        let (wide, tall) = (columns * ACROSS, rows * DOWN);
        let times = (tall as f32 / HEIGHT_THAT_ALL_SIZES_ARE_FOR)
            .min(lerp(1.0, wide as f32 / WIDTH_THAT_ALL_PLACES_ARE_FOR, 0.5))
            .max(0.1);
        let nothing = vec![0.0; wide * tall];
        let mut drawing =
            Drawing { scene: self, wide, tall, times, density: nothing, ink: vec![Ink::Black; wide * tall] };
        draw(&mut drawing);
        let signs = signs_that_look_like(drawing.density.clone(), [wide, tall]);
        let mut sheet = Sheet::blank(columns, rows);
        for (i, sign) in signs.into_iter().enumerate().filter(|(_, sign)| *sign != Sign::BLANK) {
            let (column, row) = (i % columns, i / columns);
            sheet.put(column, row, sign, drawing.ink_near(column, row).on(&self.inks));
        }
        sheet
    }

    pub fn has_stars(&self) -> bool {
        self.is_night && matches!(self.weather, Weather::Clear | Weather::Hot | Weather::Cold | Weather::Partly)
    }

    pub fn has_two_poses(&self) -> bool {
        let is_fair = matches!(self.weather, Weather::Clear | Weather::Hot | Weather::Cold | Weather::Partly);
        (is_fair && !self.is_night) || matches!(self.weather, Weather::Storm | Weather::Wind)
    }
}
