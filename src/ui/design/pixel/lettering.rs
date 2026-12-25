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
            let Wrapped { rows, has_a_word_too_long } = wrap(&words, space * size, size, width);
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
        let mut left = letters;
        let rows = self.rows.iter().map(|row| {
            let typed: String = row.chars().take(left).collect();
            left = left.saturating_sub(row.chars().count());
            let height_even_when_nothing_is_typed = self.letters.height_of_a_row(self.size);
            self.letters.write(typed, self.size, ink).h(height_even_when_nothing_is_typed)
        });
        col().children(rows.collect::<Vec<_>>())
    }
}

struct Word<'a> {
    letters: &'a str,
    width_per_size: f32,
}

struct Wrapped {
    rows: Vec<String>,
    has_a_word_too_long: bool,
}

fn wrap(words: &[Word], space: f32, size: f32, width: f32) -> Wrapped {
    let mut wrapped = Wrapped { rows: Vec::new(), has_a_word_too_long: false };
    let mut used = 0.0;
    for word in words {
        let long = word.width_per_size * size;
        match wrapped.rows.last_mut() {
            Some(row) if used + space + long <= width => {
                row.push(' ');
                row.push_str(word.letters);
                used += space + long;
            }
            _ => {
                wrapped.rows.push(word.letters.to_owned());
                wrapped.has_a_word_too_long |= long > width;
                used = long;
            }
        }
    }
    wrapped
}

#[derive(Default)]
pub struct Typist {
    words: String,
    typed: usize,
}

impl Typist {
    pub fn types_on(&mut self) -> bool {
        const LETTERS_IN_A_BEAT: usize = 2;
        let is_typing = self.typed < self.words.chars().count();
        self.typed = self.typed.saturating_add(LETTERS_IN_A_BEAT);
        is_typing
    }

    pub fn letters_typed_of(&mut self, words: String, is_typing: bool) -> usize {
        if words != self.words {
            (self.words, self.typed) = (words, 0);
        }
        if !is_typing {
            self.typed = usize::MAX;
        }
        self.typed
    }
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
    fn a_word_longer_than_a_row_gets_one_to_itself() {
        let word = |letters: &'static str| Word { letters, width_per_size: letters.len() as f32 };
        let Wrapped { rows, has_a_word_too_long } = wrap(&["a", "thunderstorm", "by", "tea"].map(word), 1.0, 1.0, 8.0);
        assert_eq!((rows.join("|").as_str(), has_a_word_too_long), ("a|thunderstorm|by tea", true));
    }

    #[test]
    fn words_that_stand_still_are_all_there() {
        let mut typist = Typist::default();
        assert_eq!(typist.letters_typed_of("Rain".into(), true), 0);
        assert!(typist.types_on() && typist.types_on() && !typist.types_on());
        assert_eq!(typist.letters_typed_of("Rain".into(), false), usize::MAX);
        assert!(!typist.types_on());
    }
}
