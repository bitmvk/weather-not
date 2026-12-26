use crate::ui::design::wrapping::wrap_evenly;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::Icon;

pub const WHITE: Rgb = rgb(0xF4F4F2);
pub const QUIET: Rgb = rgb(0xB9B9B6);
pub const SIGNAL: Rgb = rgb(0xFF6A3D);
pub const BLACK: Rgb = rgb(0x101011);
const QUIET_ON_LIGHT: Rgb = rgb(0x4A4A4A);

pub const DARK: Rgb = rgb(0x232325);
pub const DETAIL: Rgb = rgb(0x333337);
pub const LIGHT: Rgb = rgb(0xF4F4F2);
const LIKELY: Rgb = rgb(0x808083);
const LIKELY_ON_LIGHT: Rgb = rgb(0x6A6A6D);
const UNLIT: Rgb = rgb(0x1E1E20);
const UNLIT_ON_LIGHT: Rgb = rgb(0xD9D9D6);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Figure {
    Digit(char),
    Degree,
    Letter(char),
    Icon(Icon),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Drawing {
    pub figure: Figure,
    pub flaps_across: u8,
    pub flaps_down: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sign {
    #[default]
    Blank,
    Letter(char),
    Piece {
        drawing: Drawing,
        column: u8,
        row: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub top: [u8; 3],
    pub foot: [u8; 3],
    pub ink: [u8; 3],
    pub sign: Sign,
}

fn as_seen_on_the_lower_leaf(ground: Rgb) -> Rgb {
    const SHADE_UNDER_THE_HINGE: f32 = 0.097;
    Rgb(ground.0.map(|v| v - SHADE_UNDER_THE_HINGE * (0.5 + 0.5 * v)))
}

impl Face {
    pub fn blank(ground: Rgb) -> Face {
        Face::with_a_sign(Sign::Blank, WHITE, ground)
    }

    pub fn with_a_sign(sign: Sign, ink: Rgb, ground: Rgb) -> Face {
        let foot = as_seen_on_the_lower_leaf(ground).bytes();
        Face { top: ground.bytes(), foot, ink: ink.bytes(), sign }
    }

    pub fn in_two_colours([top, foot]: [Rgb; 2]) -> Face {
        Face { top: top.bytes(), foot: foot.bytes(), ink: WHITE.bytes(), sign: Sign::Blank }
    }

    pub fn is_a_letter(&self) -> bool {
        matches!(self.sign, Sign::Letter(_))
    }

    pub fn is_a_number(&self) -> bool {
        matches!(self.sign, Sign::Letter(letter) if letter.is_ascii_digit() || "°%−".contains(letter))
    }
}

pub type Line = Vec<Option<Face>>;

pub fn bare(columns: usize) -> Line {
    vec![None; columns]
}

pub fn blank(columns: usize, ground: Rgb) -> Line {
    vec![Some(Face::blank(ground)); columns]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

impl Side {
    pub fn space_before(self, free: usize) -> usize {
        match self {
            Side::Left => 0,
            Side::Middle => free / 2,
            Side::Right => free,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub ink: Rgb,
    pub quiet: Rgb,
    pub ground: Rgb,
    likely: Rgb,
    unlit: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    Unlit,
    Likely,
    Lit,
    Signal,
}

impl Bar {
    pub fn paint(self, look: Look) -> Rgb {
        match self {
            Bar::Unlit => look.unlit,
            Bar::Likely => look.likely,
            Bar::Lit => LIGHT,
            Bar::Signal => SIGNAL,
        }
    }
}

impl Look {
    pub const USUAL: Look = Look { ink: WHITE, quiet: QUIET, ground: DARK, likely: LIKELY, unlit: UNLIT };
    pub const PICKED: Look =
        Look { ink: BLACK, quiet: QUIET_ON_LIGHT, ground: LIGHT, likely: LIKELY_ON_LIGHT, unlit: UNLIT_ON_LIGHT };
    pub const OF_A_DETAIL: Look = Look { ground: DETAIL, ..Look::USUAL };
    pub const ALARM: Look = Look { ink: BLACK, quiet: BLACK, ground: SIGNAL, ..Look::USUAL };
    pub const ADVICE: Look = Look { ink: SIGNAL, ..Look::USUAL };

    pub fn on(self, ground: Rgb) -> Look {
        Look { ground, ..self }
    }

    pub fn quietly(self) -> Look {
        Look { ink: self.quiet, ..self }
    }
}

pub fn in_capitals(words: &str) -> String {
    words.to_uppercase()
}

pub fn count_of_flaps(words: &str) -> usize {
    in_capitals(words).chars().count()
}

fn cut_with_a_mark(words: &str, columns: usize) -> String {
    const MORE_FOLLOWS: char = '…';
    let words = in_capitals(words);
    if words.chars().count() <= columns {
        return words;
    }
    let kept: String = words.chars().take(columns.saturating_sub(1)).collect();
    kept.trim_end().chars().chain([MORE_FOLLOWS]).take(columns).collect()
}

pub fn write(line: &mut [Option<Face>], words: &str, side: Side, look: Look) {
    let words = cut_with_a_mark(words, line.len());
    let before = side.space_before(line.len() - words.chars().count());
    for (place, letter) in line[before..].iter_mut().zip(words.chars()) {
        let sign = if letter.is_whitespace() { Sign::Blank } else { Sign::Letter(letter) };
        *place = Some(Face::with_a_sign(sign, look.ink, look.ground));
    }
}

pub fn line_saying(words: &str, columns: usize, side: Side, look: Look) -> Line {
    let mut line = blank(columns, look.ground);
    write(&mut line, words, side, look);
    line
}

pub fn fit_on_a_line(words: &str, more: &str, columns: usize) -> bool {
    count_of_flaps(words) + 1 + count_of_flaps(more) <= columns
}

pub fn line_with_both(words: &str, more: &str, columns: usize, look: Look) -> Line {
    let mut line = line_with_a_value("", more, columns, look);
    write(&mut line[..columns.saturating_sub(count_of_flaps(more))], words, Side::Left, look);
    line
}

pub fn line_with_a_value(name: &str, value: &str, columns: usize, look: Look) -> Line {
    let mut line = blank(columns, look.ground);
    let wide = count_of_flaps(value).min(columns);
    let for_the_name = columns.saturating_sub(wide + 1);
    write(&mut line[..for_the_name], name, Side::Left, look.quietly());
    write(&mut line[columns - wide..], value, Side::Right, look);
    line
}

pub fn sentence(words: &str, columns: usize) -> Vec<String> {
    let cut_when_longer_than_a_line = |word: &str| {
        let letters: Vec<char> = word.chars().collect();
        letters.chunks(columns.max(1)).map(String::from_iter).collect::<Vec<_>>().join(" ")
    };
    let words = in_capitals(words);
    let words = words.split_whitespace().map(cut_when_longer_than_a_line).collect::<Vec<_>>().join(" ");
    wrap_evenly(&words, columns)
}

pub fn lines_saying(words: &str, columns: usize, look: Look) -> Vec<Line> {
    sentence(words, columns).iter().map(|row| line_saying(row, columns, Side::Left, look)).collect()
}

impl Drawing {
    pub fn lines(self, look: Look) -> Vec<Line> {
        let piece = |column, row| Face::with_a_sign(Sign::Piece { drawing: self, column, row }, look.ink, look.ground);
        (0..self.flaps_down)
            .map(|row| (0..self.flaps_across).map(|column| Some(piece(column, row))).collect())
            .collect()
    }
}

pub fn side_by_side(parts: impl IntoIterator<Item = Vec<Line>>) -> Vec<Line> {
    let mut all: Vec<Line> = Vec::new();
    for lines in parts {
        all.resize_with(all.len().max(lines.len()), Vec::new);
        for (whole, part) in all.iter_mut().zip(lines) {
            whole.extend(part);
        }
    }
    all
}

pub fn large_number(temperature: &str, columns: usize, flaps_down: usize) -> Vec<Line> {
    if flaps_down < 2 {
        let words = in_capitals(temperature);
        return vec![line_saying(&words, words.chars().count().min(columns), Side::Left, Look::USUAL)];
    }
    let digits: Vec<char> = temperature.trim_end_matches('°').chars().collect();
    let width_of_a_degree = if flaps_down > 2 { 2 } else { 1 };
    let width_of = |digit: char, usual: usize| if digit == '−' { usual - 1 } else { usual };
    let fits = |usual: &usize| {
        digits.iter().map(|&digit| width_of(digit, *usual)).sum::<usize>() + width_of_a_degree <= columns
    };
    let usual = (2..=flaps_down + 1).rev().find(fits).unwrap_or(2);
    let part = |figure, across: usize| {
        let drawing = Drawing { figure, flaps_across: across as u8, flaps_down: flaps_down as u8 };
        drawing.lines(Look::USUAL)
    };
    let parts = digits.iter().map(|&digit| part(Figure::Digit(digit), width_of(digit, usual)));
    side_by_side(parts.chain([part(Figure::Degree, width_of_a_degree)]))
}

#[cfg(test)]
pub fn words_on(line: &[Option<Face>]) -> String {
    let letter = |face: &Option<Face>| match face.map(|face| face.sign) {
        Some(Sign::Letter(letter)) => letter,
        _ => ' ',
    };
    line.iter().map(letter).collect::<String>().trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_of_a_sentence_has_a_flap_and_no_line_is_too_long() {
        let said = "Piss off, no it isn't. It's blazing sun and you're in a coat.";
        let lines = lines_saying(said, 28, Look::USUAL);
        assert!(lines.iter().all(|line| line.len() == 28));
        assert_eq!(lines.iter().map(|line| words_on(line)).collect::<Vec<_>>().join(" "), said.to_uppercase());
    }

    #[test]
    fn a_word_longer_than_a_line_goes_on_in_the_next() {
        assert_eq!(sentence("Llanfairpwllgwyngyll", 14), ["LLANFAIRPWLLGW", "YNGYLL"]);
    }

    #[test]
    fn a_name_with_a_value_keeps_the_value_whole() {
        let line = line_with_a_value("Strongest wind", "22 km/h", 14, Look::USUAL);
        assert_eq!(words_on(&line), "STRON… 22 KM/H");
    }

    #[test]
    fn a_large_number_gets_narrower_digits_where_the_board_is_narrow() {
        let wide = |temperature, columns| large_number(temperature, columns, 4)[0].len();
        assert_eq!([wide("10°", 28), wide("−12°", 28), wide("100°", 28)], [12, 16, 17]);
        assert_eq!([wide("10°", 14), wide("−12°", 14), wide("100°", 14)], [12, 13, 14]);
    }
}
