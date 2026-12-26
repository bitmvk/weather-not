use super::paper::{Column, Paper, Row};
use super::signs::Sheet;
use super::skies;
use crate::ui::design::album::Album;
use crate::ui::palette::Rgb;
use crate::weather::Sky;
use rune::{El, el, row};

pub struct Block {
    pub paper: Paper,
    pub signs: Sheet,
    pub words: Vec<El>,
}

pub fn count(words: &str) -> usize {
    words.chars().count()
}

impl Block {
    pub fn new(paper: Paper, rows: usize) -> Block {
        Block { paper, signs: Sheet::blank(paper.columns, rows), words: Vec::new() }
    }

    pub fn rows(&self) -> usize {
        self.signs.rows
    }

    fn put(&mut self, [column, row]: [usize; 2], [columns, rows]: [usize; 2], words: El) {
        const SO_ROUNDING_CUTS_NO_LETTER: f32 = 1.0;
        let words = el()
            .absolute(self.paper.x(column), self.paper.tall(row))
            .size(self.paper.wide(columns) + SO_ROUNDING_CUTS_NO_LETTER, self.paper.tall(rows))
            .child(words.truncate());
        self.words.push(words);
    }

    pub fn say(&mut self, at: [usize; 2], words: impl Into<String>, ink: Rgb) {
        self.say_in_letters_of(at, words, 1, ink);
    }

    pub fn say_up_to(&mut self, [end, row]: [usize; 2], words: impl Into<String>, ink: Rgb) {
        let words = words.into();
        self.say([end.saturating_sub(count(&words)), row], words, ink);
    }

    pub fn say_large(&mut self, at: [usize; 2], words: impl Into<String>, ink: Rgb) {
        const LARGE: usize = 2;
        self.say_in_letters_of(at, words, LARGE, ink);
    }

    pub fn say_in_letters_of(&mut self, at: [usize; 2], words: impl Into<String>, times: usize, ink: Rgb) {
        let words = words.into();
        let columns = (times * count(&words)).min(self.paper.columns.saturating_sub(at[0]));
        if columns > 0 {
            let words = self.paper.say_in_letters_of(words, times, ink);
            self.put(at, [columns, times], words);
        }
    }

    pub fn say_large_degrees_from(&mut self, [first, row]: [usize; 2], temperature: &str, ink: Rgb) {
        self.say_large_degrees_up_to([first + columns_of_large_degrees(temperature), row], temperature, ink);
    }

    pub fn say_large_degrees_up_to(&mut self, [end, row]: [usize; 2], temperature: &str, ink: Rgb) {
        let degrees = temperature.trim_end_matches('°');
        self.say_large([end.saturating_sub(columns_of_large_degrees(temperature)), row], degrees, ink);
        self.say([end - 1, row], "°", ink);
    }

    pub fn draw(&mut self, [column, row]: [usize; 2], letters: &str, ink: Rgb) {
        self.signs.write(column, row, letters, ink);
    }

    pub fn draw_sky(&mut self, at: [usize; 2], sky: Sky, is_dark: bool) {
        skies::draw(&mut self.signs, at, sky, is_dark, self.paper.inks);
    }

    pub fn rule(&mut self, row: Row, title: &str) {
        const BEFORE_THE_TITLE: usize = 3;
        let Paper { inks, first, end, .. } = self.paper;
        let title_ends = first + BEFORE_THE_TITLE + count(title) + 1;
        self.draw([first, row], "--", inks.quiet);
        self.draw([title_ends, row], &"-".repeat(end.saturating_sub(title_ends)), inks.quiet);
        self.say([first + BEFORE_THE_TITLE, row], title, inks.black);
    }

    pub fn rule_without_a_title(&mut self, row: Row, [from, to]: [Column; 2], ink: Rgb) {
        self.draw([from, row], &"-".repeat(to.saturating_sub(from)), ink);
    }

    pub fn dots(&mut self, row: Row, [from, to]: [Column; 2], ink: Rgb) {
        self.draw([from, row], &".".repeat(to.saturating_sub(from)), ink);
    }

    pub fn fact(&mut self, row: Row, [from, to]: [Column; 2], name: &str, value: &str) {
        let Paper { inks, .. } = self.paper;
        self.say([from, row], name, inks.black);
        self.dots(row, [from + count(name) + 1, to.saturating_sub(count(value) + 1)], inks.quiet);
        self.say_up_to([to, row], value, inks.black);
    }

    pub fn boxed(&mut self, [from, to]: [Column; 2], [top, bottom]: [Row; 2], ink: Rgb) {
        let border = format!("+{}+", "-".repeat((to - from).saturating_sub(2)));
        for row in [top, bottom] {
            self.draw([from, row], &border, ink);
        }
        for row in top + 1..bottom {
            self.draw([from, row], "|", ink);
            self.draw([to - 1, row], "|", ink);
        }
    }

    pub fn print(self, album: &Album, name: &str) -> El {
        let Block { paper, signs, words } = self;
        let height = paper.tall(signs.rows);
        let signs = (!signs.is_blank()).then(|| signs.print(album, name, paper.letter).absolute(paper.x(0), 0.0));
        el().size(paper.width, height).child(always_there(signs)).children(words)
    }
}

fn always_there(signs: Option<El>) -> El {
    row().absolute(0.0, 0.0).children(signs)
}

pub fn columns_of_large_degrees(temperature: &str) -> usize {
    2 * count(temperature.trim_end_matches('°')) + 1
}
