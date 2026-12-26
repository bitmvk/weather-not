use super::signs::{BASELINE, Letter, TALL_PER_WIDE, WIDTH_OF_A_LETTER_PER_SIZE};
use crate::ui::design::sight::{Sight, Weather};
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::{family, style};
use crate::ui::widget::Widget;
use rune::tok::TextStyle;
use rune::{El, Shape, canvas, el, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Black,
    Quiet,
    Red,
    Blue,
    Orange,
    Violet,
    Sun,
    Rays,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    pub paper: Rgb,
    pub stripe: Rgb,
    pub hole: Rgb,
    pub is_dark: bool,
    pub black: Rgb,
    pub quiet: Rgb,
    pub red: Rgb,
    pub blue: Rgb,
    pub orange: Rgb,
    pub violet: Rgb,
    pub sun: Rgb,
    pub rays: Rgb,
    pub on_black: Rgb,
}

const ON_LIGHT_PAPER: Inks = Inks {
    paper: rgb(0xFAF8EC),
    stripe: rgb(0xD9ECD2),
    hole: rgb(0x5A5E66),
    is_dark: false,
    black: rgb(0x1E1A2E),
    quiet: rgb(0x5B5870),
    red: rgb(0xBE2414),
    blue: rgb(0x1550A8),
    orange: rgb(0x9A4B00),
    violet: rgb(0x7A2E86),
    sun: rgb(0xD07300),
    rays: rgb(0xD8361C),
    on_black: rgb(0xFBFAF0),
};

const ON_CARBON_PAPER: Inks = Inks {
    paper: rgb(0x141938),
    stripe: rgb(0x1B2149),
    hole: rgb(0x05070F),
    is_dark: true,
    black: rgb(0xECEDFA),
    quiet: rgb(0xA9AED6),
    red: rgb(0xFF9A7F),
    blue: rgb(0x9CC4FF),
    orange: rgb(0xFFCF66),
    violet: rgb(0xD7A6F2),
    sun: rgb(0xFFCF66),
    rays: rgb(0xFF9A7F),
    on_black: rgb(0x14183A),
};

impl Inks {
    pub fn rgb(&self, ink: Ink) -> Rgb {
        match ink {
            Ink::Black => self.black,
            Ink::Quiet => self.quiet,
            Ink::Red => self.red,
            Ink::Blue => self.blue,
            Ink::Orange => self.orange,
            Ink::Violet => self.violet,
            Ink::Sun => self.sun,
            Ink::Rays => self.rays,
        }
    }

    pub fn ink_of_a_bolt(&self) -> Ink {
        if self.is_dark { Ink::Orange } else { Ink::Red }
    }

    pub fn of_a_widget(widget: &Widget, sight: &Sight) -> Inks {
        match widget.choice.see_through {
            true if widget.stands_on_a_light_wallpaper() => ON_LIGHT_PAPER,
            true => ON_CARBON_PAPER,
            false => Inks::under(sight, widget.phone.appearance.is_dark),
        }
    }

    pub fn inverted(self) -> Inks {
        let ink = self.on_black;
        Inks {
            paper: self.black,
            stripe: self.black,
            is_dark: !self.is_dark,
            black: ink,
            quiet: ink,
            red: ink,
            blue: ink,
            orange: ink,
            violet: ink,
            sun: ink,
            rays: ink,
            on_black: self.black,
            hole: self.hole,
        }
    }

    pub fn under(sight: &Sight, is_dark: bool) -> Inks {
        let on = |inks: Inks, [paper, stripe]: [u32; 2]| Inks { paper: rgb(paper), stripe: rgb(stripe), ..inks };
        let is_fair = matches!(sight.weather, Weather::Clear | Weather::Partly | Weather::Hot | Weather::Cold);
        match (is_dark, sight.weather) {
            (true, Weather::Storm) => ON_CARBON_PAPER,
            (true, _) if is_fair => ON_CARBON_PAPER,
            (true, _) => on(ON_CARBON_PAPER, [0x12222F, 0x182C3C]),
            (false, Weather::Storm) => on(ON_LIGHT_PAPER, [0xF8F5F6, 0xE4DBF0]),
            (false, _) if sight.is_dark => on(ON_LIGHT_PAPER, [0xF8F5F6, 0xE4DBF0]),
            (false, _) if is_fair => ON_LIGHT_PAPER,
            (false, _) => on(ON_LIGHT_PAPER, [0xF5F7F5, 0xD3E3EF]),
        }
    }
}

pub type Column = usize;
pub type Row = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeOfWords {
    Reading,
    TitleOfASevereWarning,
}

impl SizeOfWords {
    pub fn times_the_reading_size(self) -> usize {
        match self {
            SizeOfWords::Reading => 1,
            SizeOfWords::TitleOfASevereWarning => 2,
        }
    }
}

const COLUMNS_OF_A_PHONE: f32 = 45.0;
const BASELINE_OF_TEXT: f32 = 0.722;
pub const BASELINE_OF_WORDS: f32 = (1.0 + BASELINE) / 2.0;
const LEAST_COLUMNS: usize = 20;
const LEAST_BESIDE_THE_WORDS: f32 = 15.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub inks: Inks,
    pub width: f32,
    pub columns: usize,
    pub first: Column,
    pub end: Column,
    pub letter: Letter,
    pub times: f32,
    left: f32,
}

impl Paper {
    pub fn with_inks(self, inks: Inks) -> Paper {
        Paper { inks, ..self }
    }

    pub fn new(inks: Inks, width: f32, times: f32, pixels_per_point: f32) -> Paper {
        const NARROWEST: f32 = 7.75;
        const WIDEST: f32 = 9.5;
        let wide = (width / COLUMNS_OF_A_PHONE).clamp(NARROWEST, WIDEST) * times;
        Paper::with_letters(inks, width, times, wide, LEAST_COLUMNS, pixels_per_point)
    }

    pub fn of_a_widget(inks: Inks, width: f32, pixels_per_point: f32) -> Paper {
        const LETTER: f32 = 8.0;
        const COLUMNS_OF_THE_NARROWEST: f32 = 16.0;
        const NARROWEST: f32 = 6.5;
        const ONE_BETWEEN_THE_HOLES: usize = 7;
        let as_drawn = 1.0;
        let wide = (width / COLUMNS_OF_THE_NARROWEST).clamp(NARROWEST, LETTER);
        Paper::with_letters(inks, width, as_drawn, wide, ONE_BETWEEN_THE_HOLES, pixels_per_point)
    }

    fn with_letters(inks: Inks, width: f32, times: f32, letter: f32, least: usize, pixels_per_point: f32) -> Paper {
        let halves = 2 * Paper::signs_per_letter(times) / 2;
        let wide = ((letter * pixels_per_point / halves as f32).round() as usize).max(1) * halves;
        let letter = Letter { pixels: [wide, wide * TALL_PER_WIDE], pixels_per_point };
        let [wide, _] = letter.points();
        let columns = ((width / wide) as usize).max(least);
        let left = ((width - columns as f32 * wide) / 2.0).max(0.0);
        let left = (left * pixels_per_point).floor() / pixels_per_point;
        let first = ((LEAST_BESIDE_THE_WORDS - left) / wide).ceil().max(1.0) as usize;
        Paper { inks, width, columns, first, end: columns - first, letter, times, left }
    }

    fn signs_per_letter(times: f32) -> usize {
        const LARGE: f32 = 1.5;
        if times < LARGE { 2 } else { 4 }
    }

    pub fn finer(&self) -> usize {
        Paper::signs_per_letter(self.times)
    }

    pub fn letter_of_a_sign(&self) -> Letter {
        self.letter.smaller(self.finer())
    }

    pub fn inside(&self) -> usize {
        self.end - self.first
    }

    pub fn x(&self, column: Column) -> f32 {
        self.left + self.wide(column)
    }

    pub fn wide(&self, columns: usize) -> f32 {
        columns as f32 * self.letter.points()[0]
    }

    pub fn tall(&self, rows: usize) -> f32 {
        rows as f32 * self.letter.points()[1]
    }

    pub fn rows_to_cover(&self, points: f32) -> usize {
        const ROUNDING: f32 = 0.01;
        (points / self.tall(1) - ROUNDING).ceil().max(0.0) as usize
    }

    fn font(&self, times: f32) -> TextStyle {
        let [wide, tall] = self.letter.points();
        TextStyle {
            line_height: tall * times,
            ..style(family::LINE_PRINTER, wide * times / WIDTH_OF_A_LETTER_PER_SIZE, 700.0)
        }
    }

    pub fn say(&self, words: impl Into<String>, ink: Rgb) -> El {
        self.say_in(SizeOfWords::Reading, words, ink)
    }

    pub fn say_in(&self, size: SizeOfWords, words: impl Into<String>, ink: Rgb) -> El {
        let times = size.times_the_reading_size() as f32;
        el().pt(self.words_hang_below_their_row_by()).child(text(words.into()).font(self.font(times)).color(ink.into()))
    }

    pub fn words_hang_below_their_row_by(&self) -> f32 {
        (BASELINE_OF_WORDS - BASELINE_OF_TEXT) * self.tall(1)
    }

    pub fn stripes_and_holes(&self, rows: usize, first_row: usize) -> El {
        const ROWS_OF_A_STRIPE: usize = 3;
        const HOLE: f32 = 9.0;
        const FROM_THE_EDGE: f32 = 2.0;
        const HOLES_APART: f32 = 24.0;
        let height = self.tall(rows);
        let stripes = (first_row..rows).step_by(2 * ROWS_OF_A_STRIPE).map(|row| {
            let tall = self.tall(ROWS_OF_A_STRIPE.min(rows - row));
            el().absolute(0.0, self.tall(row)).size(self.width, tall).fill(self.inks.stripe.into())
        });
        let holes = (0..(height / HOLES_APART) as usize).fold(Shape::new(), |shape, i| {
            let y = i as f32 * HOLES_APART + 6.0;
            [FROM_THE_EDGE, self.width - FROM_THE_EDGE - HOLE]
                .into_iter()
                .fold(shape, |shape, x| shape.rounded_rect([x, y, HOLE, HOLE], HOLE / 2.0, self.inks.hole.into()))
        });
        el().absolute(0.0, 0.0)
            .size(self.width, height)
            .children(stripes)
            .child(canvas(holes).absolute(0.0, 0.0).size(self.width, height))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn paper(width: f32, times: f32) -> Paper {
        const PIXELS_PER_POINT: f32 = 2.625;
        Paper::new(ON_LIGHT_PAPER, width, times, PIXELS_PER_POINT)
    }

    #[test]
    fn every_ink_can_be_read_on_every_stripe() {
        use Weather::*;
        for weather in [Clear, Partly, Cloudy, Drizzle, Rain, Storm, Snow, Ice, Fog, Wind, Hot, Cold] {
            for (is_night, is_dark) in [(false, false), (false, true), (true, false), (true, true)] {
                let sight =
                    Sight { weather, from_sunrise_to_sunset: 0.4, from_sunset_to_sunrise: 0.4, is_dark: is_night };
                let i = Inks::under(&sight, is_dark);
                for ink in [i.black, i.quiet, i.red, i.blue, i.orange] {
                    let least = ink.contrast(i.paper).min(ink.contrast(i.stripe));
                    assert!(least >= 4.5, "{weather:?} {is_night} {is_dark}: {ink:?} {least}");
                }
                let marks = [i.rays, i.rgb(i.ink_of_a_bolt())];
                assert!(marks.iter().all(|ink| ink.contrast(i.paper).min(ink.contrast(i.stripe)) >= 3.0));
                assert!([i.black, i.red].into_iter().all(|ground| i.on_black.contrast(ground) >= 4.5));
            }
        }
    }

    #[test]
    fn letters_are_whole_pixels_and_words_stay_off_the_holes() {
        for width in [320.0, 360.0, 384.0, 411.0, 480.0, 800.0] {
            for (times, pixels_per_point) in [(0.85, 2.0), (1.0, 1.0), (1.0, 2.625), (1.3, 3.0), (2.0, 3.5)] {
                let paper = Paper::new(ON_LIGHT_PAPER, width, times, pixels_per_point);
                assert_eq!(paper.letter.pixels[0] % paper.finer(), 0);
                assert!(paper.x(paper.first) >= 15.5, "{width} {times}: {}", paper.x(paper.first));
                assert!(paper.x(paper.end) <= width - 15.5, "{width} {times}: {}", paper.x(paper.end));
                assert!(paper.inside() >= 18, "{width} {times}: {} columns", paper.inside());
            }
        }
    }
}
