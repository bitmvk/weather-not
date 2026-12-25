use super::sight::Colors;
use crate::ui::palette::Rgb;
use rune::{El, ImageFilter, Pixels, el};
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub struct Raster {
    pub pixels_per_point: f32,
    pub dot: f32,
}

impl Raster {
    pub fn new(pixels_per_point: f32) -> Raster {
        const POINTS_ABOUT: f32 = 2.0;
        let whole_pixels = (POINTS_ABOUT * pixels_per_point).round().max(1.0);
        Raster { pixels_per_point, dot: whole_pixels / pixels_per_point }
    }

    pub fn smaller(self, times: f32) -> Raster {
        Raster { dot: self.dot * times, ..self }
    }

    pub fn dots_to_cover(self, points: f32) -> usize {
        (points / self.dot).ceil().max(1.0) as usize
    }

    pub fn points(self, dots: i32) -> f32 {
        dots as f32 * self.dot
    }

    pub fn whole_pixels(self, points: f32) -> f32 {
        (points * self.pixels_per_point).round() / self.pixels_per_point
    }
}

pub type Tone = f32;
pub const DARKEST: Tone = 0.0;
pub const LIGHTEST: Tone = 3.5;

pub fn color_of_a_tone(tone: Tone, x: i32, y: i32, colors: Colors) -> Rgb {
    colors.0[(tone + threshold(x, y)).floor().clamp(0.0, 3.0) as usize]
}

const SIDE_OF_THE_PATTERN: usize = 8;

const BAYER_THRESHOLDS: [[f32; SIDE_OF_THE_PATTERN]; SIDE_OF_THE_PATTERN] = {
    const ORDER_IN_A_SQUARE_OF_FOUR: [[usize; 2]; 2] = [[0, 2], [3, 1]];
    const DOTS: usize = SIDE_OF_THE_PATTERN * SIDE_OF_THE_PATTERN;
    let mut thresholds = [[0.0; SIDE_OF_THE_PATTERN]; SIDE_OF_THE_PATTERN];
    let mut dot = 0;
    while dot < DOTS {
        let (x, y) = (dot % SIDE_OF_THE_PATTERN, dot / SIDE_OF_THE_PATTERN);
        let (mut order, mut bit) = (0, 0);
        while 1 << bit < SIDE_OF_THE_PATTERN {
            order = order * 4 + ORDER_IN_A_SQUARE_OF_FOUR[(y >> bit) & 1][(x >> bit) & 1];
            bit += 1;
        }
        thresholds[y][x] = (order as f32 + 0.5) / DOTS as f32;
        dot += 1;
    }
    thresholds
};

pub fn threshold(x: i32, y: i32) -> f32 {
    const WRAP: i32 = SIDE_OF_THE_PATTERN as i32 - 1;
    BAYER_THRESHOLDS[(y & WRAP) as usize][(x & WRAP) as usize]
}

pub fn is_on_the_chequerboard(x: i32, y: i32) -> bool {
    (x + y) & 1 == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    Solid,
    Dotted,
}

impl Fill {
    pub fn dotted_if(is_wet: bool) -> Fill {
        if is_wet { Fill::Dotted } else { Fill::Solid }
    }

    pub fn has(self, x: i32, y: i32) -> bool {
        self == Fill::Solid || is_on_the_chequerboard(x, y)
    }
}

pub struct Dots {
    pub wide: i32,
    pub tall: i32,
    rgba: Vec<u8>,
}

impl Dots {
    pub fn see_through(wide: usize, tall: usize) -> Dots {
        let (wide, tall) = (wide.max(1), tall.max(1));
        Dots { wide: wide as i32, tall: tall as i32, rgba: vec![0; wide * tall * 4] }
    }

    pub fn paint(wide: usize, tall: usize, color: impl Fn(i32, i32) -> Option<Rgb>) -> Dots {
        let mut dots = Dots::see_through(wide, tall);
        let mut pixels = dots.rgba.as_chunks_mut::<4>().0.iter_mut();
        for y in 0..dots.tall {
            for (x, pixel) in (0..dots.wide).zip(&mut pixels) {
                if let Some(color) = color(x, y) {
                    *pixel = opaque(color);
                }
            }
        }
        dots
    }

    pub fn set(&mut self, x: i32, y: i32, color: Rgb) {
        if (0..self.wide).contains(&x) && (0..self.tall).contains(&y) {
            self.rgba.as_chunks_mut::<4>().0[(y * self.wide + x) as usize] = opaque(color);
        }
    }

    pub fn block(&mut self, [left, top]: [i32; 2], [wide, tall]: [i32; 2], color: Rgb, fill: Fill) {
        for y in top..top + tall {
            (left..left + wide).filter(|&x| fill.has(x, y)).for_each(|x| self.set(x, y, color));
        }
    }

    pub fn draw(self, raster: Raster) -> El {
        let size = [self.wide, self.tall];
        show(&Pixels::from_rgba(self.wide as u32, self.tall as u32, self.rgba), size, raster)
    }

    pub fn put_on(self, pixels: &Pixels) {
        pixels.set(self.wide as u32, self.tall as u32, self.rgba);
    }
}

fn opaque(color: Rgb) -> [u8; 4] {
    let [r, g, b] = color.bytes();
    [r, g, b, u8::MAX]
}

pub fn show(pixels: &Pixels, [wide, tall]: [i32; 2], raster: Raster) -> El {
    el().size(raster.points(wide), raster.points(tall)).pixels(pixels).image_filter(ImageFilter::Nearest)
}

struct Shown {
    rgba: Vec<u8>,
    pixels: Pixels,
}

#[derive(Default)]
pub struct Album(RefCell<HashMap<String, Shown>>);

impl Album {
    pub fn upload_if_changed(&self, name: &str, dots: Dots) -> Pixels {
        let mut album = self.0.borrow_mut();
        let nothing_yet = || Shown { rgba: Vec::new(), pixels: Pixels::new() };
        let shown = album.entry(name.to_owned()).or_insert_with(nothing_yet);
        if shown.rgba != dots.rgba {
            shown.rgba.clone_from(&dots.rgba);
            dots.put_on(&shown.pixels);
        }
        shown.pixels.clone()
    }

    pub fn draw(&self, name: &str, dots: Dots, raster: Raster) -> El {
        let size = [dots.wide, dots.tall];
        show(&self.upload_if_changed(name, dots), size, raster)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_threshold_of_the_pattern_is_there_once() {
        let mut thresholds: Vec<f32> = (0..64).map(|i| threshold(i % 8, i / 8)).collect();
        thresholds.sort_by(f32::total_cmp);
        assert!(thresholds.windows(2).all(|two| two[1] - two[0] > 0.01), "{thresholds:?}");
        assert_eq!(threshold(3, 5), threshold(11, -3));
    }

    #[test]
    fn the_lightest_and_the_darkest_tone_have_no_shades() {
        let colors = super::super::sight::NIGHT;
        for (x, y) in (0..64).map(|i| (i % 8, i / 8)) {
            assert_eq!(color_of_a_tone(DARKEST, x, y, colors), colors.ground());
            assert_eq!(color_of_a_tone(LIGHTEST, x, y, colors), colors.ink());
        }
    }

    #[test]
    fn a_dot_is_whole_pixels() {
        for pixels_per_point in [1.0, 1.5, 2.0, 2.625, 3.0, 3.5] {
            let dot = Raster::new(pixels_per_point).dot;
            let pixels = dot * pixels_per_point;
            assert!((pixels - pixels.round()).abs() < 1e-4 && (1.6..2.4).contains(&dot), "{pixels_per_point}");
        }
    }
}
