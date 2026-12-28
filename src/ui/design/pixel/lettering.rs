use crate::ui::design::typist::typed_in_rows;
use crate::ui::design::wrapping::wrap_within;
use crate::ui::palette::Rgb;
use crate::ui::parts::{family, style};
use rune::text::measure;
use rune::tok::TextStyle;
use rune::{El, col, text};

const SMALLEST_ANYONE_CAN_READ: f32 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Letters {
    Dots { pixels_per_point: f32 },
    Print { weight: f32 },
}

impl Letters {
    fn step_between_sharp_sizes(self) -> f32 {
        const DOTS_IN_THE_SIZE: f32 = 56.0 / 3.0;
        match self {
            Letters::Dots { pixels_per_point } => DOTS_IN_THE_SIZE / pixels_per_point,
            Letters::Print { .. } => 0.5,
        }
    }

    fn sharp_size_up_to(self, size: f32) -> f32 {
        const ROUNDING: f32 = 0.01;
        let step = self.step_between_sharp_sizes();
        (size / step + ROUNDING).floor().max(1.0) * step
    }

    fn style(self, size: f32) -> TextStyle {
        match self {
            Letters::Dots { .. } => TextStyle { line_height: size * 0.8, ..style(family::PIXEL, size, 400.0) },
            Letters::Print { weight } => TextStyle { line_height: size * 1.25, ..style(family::PRINT, size, weight) },
        }
    }

    fn height_of_a_row(self, size: f32) -> f32 {
        self.style(size).line_height
    }

    fn width_per_size(self, words: &str) -> f32 {
        const SIZE: f32 = 100.0;
        measure(words, &[], self.style(SIZE), None).0 / SIZE
    }

    pub fn write(self, words: impl Into<String>, size: f32, ink: Rgb) -> El {
        const SIGN_THAT_NO_DOTS_WERE_DRAWN_FOR: char = '±';
        let mut words = words.into();
        if matches!(self, Letters::Dots { .. }) {
            words = words.replace(SIGN_THAT_NO_DOTS_WERE_DRAWN_FOR, "within ");
        }
        text(words).font(self.style(self.sharp_size_up_to(size))).color(ink.into())
    }
}

pub fn print(words: impl Into<String>, size: f32, weight: f32, ink: Rgb) -> El {
    Letters::Print { weight }.write(words, size, ink)
}

pub fn print_width(words: &str, size: f32, weight: f32) -> f32 {
    Letters::Print { weight }.width_per_size(words) * size
}

pub struct Setting {
    rows: Vec<String>,
    pub size: f32,
    letters: Letters,
}

impl Setting {
    pub fn keeping_the_rows_if_large_enough(rows: &[String], room: [f32; 2], most: f32, letters: Letters) -> Setting {
        const LEAST_PART_OF_THE_LARGEST: f32 = 0.7;
        let filling = Setting::filling(&rows.join(" "), room, most, letters);
        let widest = rows.iter().map(|row| letters.width_per_size(row)).fold(0.01, f32::max);
        let high = letters.height_of_a_row(1.0) * rows.len() as f32;
        let fits = letters.sharp_size_up_to((room[0] / widest).min(room[1] / high));
        let size = fits.min(letters.sharp_size_up_to(most));
        if size >= filling.size * LEAST_PART_OF_THE_LARGEST {
            Setting { rows: rows.to_vec(), size, letters }
        } else {
            filling
        }
    }

    pub fn filling(words: &str, [width, height]: [f32; 2], most: f32, letters: Letters) -> Setting {
        let space = letters.width_per_size("n n") - letters.width_per_size("nn");
        let words: Vec<Word> = words
            .split_whitespace()
            .map(|letters_of_it| Word { letters: letters_of_it, width_per_size: letters.width_per_size(letters_of_it) })
            .collect();
        let mut size = letters.sharp_size_up_to(most);
        loop {
            let rows =
                wrap_within(words.iter().map(|word| (word.letters, word.width_per_size * size)), space * size, width);
            let has_a_word_too_long = words.iter().any(|word| word.width_per_size * size > width);
            let fits = !has_a_word_too_long && rows.len() as f32 * letters.height_of_a_row(size) <= height;
            let smaller = size - letters.step_between_sharp_sizes();
            if fits || smaller < SMALLEST_ANYONE_CAN_READ {
                return Setting { rows, size, letters };
            }
            size = smaller;
        }
    }

    pub fn height(&self) -> f32 {
        self.rows.len() as f32 * self.letters.height_of_a_row(self.size)
    }

    pub fn draw(&self, ink: Rgb) -> El {
        self.draw_the_first(usize::MAX, ink)
    }

    pub fn draw_the_first(&self, letters: usize, ink: Rgb) -> El {
        let height_even_when_nothing_is_typed = self.letters.height_of_a_row(self.size);
        let rows = typed_in_rows(&self.rows, letters)
            .map(|typed| self.letters.write(typed, self.size, ink).h(height_even_when_nothing_is_typed));
        col().children(rows.collect::<Vec<_>>())
    }
}

struct Word<'a> {
    letters: &'a str,
    width_per_size: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dot_of_a_letter_is_a_whole_number_of_pixels() {
        for pixels_per_point in [1.0, 2.0, 2.625, 3.5] {
            let letters = Letters::Dots { pixels_per_point };
            for size in [20.0, 28.0, 56.0, 75.0] {
                let sharp = letters.sharp_size_up_to(size);
                let pixels = sharp * pixels_per_point * 3.0 / 56.0;
                assert!((pixels - pixels.round()).abs() < 1e-3 && pixels >= 0.99, "{pixels} at {size}");
            }
        }
    }

    #[test]
    fn the_given_rows_are_kept_unless_filling_the_room_makes_the_letters_much_larger() {
        const MOST: f32 = 40.0;
        let kept = |given: &[&str], room| {
            let given: Vec<String> = given.iter().map(|row| row.to_string()).collect();
            Setting::keeping_the_rows_if_large_enough(&given, room, MOST, Letters::Print { weight: 700.0 }).rows
        };
        assert_eq!(kept(&["NO", "RAIN TODAY"], [300.0, 120.0]), ["NO", "RAIN TODAY"]);
        assert_eq!(kept(&["NO", "RAIN", "TODAY"], [300.0, 60.0]), ["NO RAIN TODAY"]);
    }
}
