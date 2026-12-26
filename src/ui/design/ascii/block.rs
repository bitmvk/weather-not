use super::paper::{BASELINE_OF_WORDS, Column, Paper, Row, SizeOfWords};
use super::signs::{BASELINE, Sheet, Sign};
use super::vignettes::Vignette;
use crate::ui::design::album::Album;
use crate::ui::palette::Rgb;
use crate::units::ZeroToOne;
use rune::{El, el, row};

pub struct Block {
    pub paper: Paper,
    signs: Sheet,
    words: Vec<El>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignAt {
    pub column: usize,
    pub row: usize,
}

impl SignAt {
    pub fn right(self, signs: usize) -> SignAt {
        SignAt { column: self.column + signs, ..self }
    }

    pub fn down(self, signs: usize) -> SignAt {
        SignAt { row: self.row + signs, ..self }
    }
}

pub const SPACE_AND_MARK_AFTER_THE_WORDS: usize = 2;
pub const COLUMNS_OF_THE_STROKES: usize = 4;
const BEFORE_A_TITLE: usize = 3;
pub const COLUMNS_OF_THE_RULE_AROUND_A_TITLE: usize = BEFORE_A_TITLE + 2;

pub fn count(words: &str) -> usize {
    words.chars().count()
}

impl Block {
    pub fn new(paper: Paper, rows: usize) -> Block {
        let [columns, rows] = [paper.columns, rows].map(|letters| letters * paper.finer());
        Block { paper, signs: Sheet::blank(columns, rows), words: Vec::new() }
    }

    pub fn rows(&self) -> usize {
        self.signs.rows / self.paper.finer()
    }

    pub fn sign_at(&self, [column, row]: [usize; 2]) -> SignAt {
        SignAt { column: column * self.paper.finer(), row: row * self.paper.finer() }
    }

    pub fn say(&mut self, [column, row]: [usize; 2], words: impl Into<String>, ink: Rgb) {
        self.say_between_the_rows(column, row as f32, words, ink);
    }

    pub fn say_up_to(&mut self, [end, row]: [usize; 2], words: impl Into<String>, ink: Rgb) {
        let words = words.into();
        self.say([end.saturating_sub(count(&words)), row], words, ink);
    }

    pub fn say_between_the_rows(&mut self, column: Column, row: f32, words: impl Into<String>, ink: Rgb) {
        self.put_words(SizeOfWords::Reading, column, row, words.into(), ink);
    }

    pub fn say_in(&mut self, size: SizeOfWords, [column, row]: [usize; 2], words: impl Into<String>, ink: Rgb) {
        self.put_words(size, column, row as f32, words.into(), ink);
    }

    fn put_words(&mut self, size: SizeOfWords, column: Column, row: f32, words: String, ink: Rgb) {
        const SO_ROUNDING_CUTS_NO_LETTER: f32 = 1.0;
        let (paper, times) = (self.paper, size.times_the_reading_size());
        let columns = (times * count(&words)).min(paper.columns.saturating_sub(column));
        if columns > 0 {
            let tall = paper.tall(times) + paper.words_hang_below_their_row_by();
            let words = el()
                .absolute(paper.x(column), paper.tall(1) * row)
                .size(paper.wide(columns) + SO_ROUNDING_CUTS_NO_LETTER, tall)
                .child(paper.say_in(size, words, ink).truncate());
            self.words.push(words);
        }
    }

    pub fn say_in_the_middle(&mut self, borders: [SignAt; 2], row: f32, words: &str, ink: Rgb) {
        let paper = self.paper;
        let [left, right] = borders.map(|border| border.column as f32 * paper.letter_of_a_sign().points()[0]);
        let right_of_the_left_border = left + paper.letter_of_a_sign().points()[0];
        let spare = right - right_of_the_left_border - paper.wide(count(words));
        let x = paper.x(0) + right_of_the_left_border + spare / 2.0;
        self.words.push(el().absolute(x, paper.tall(1) * row).child(paper.say(words, ink)));
    }

    pub fn draw(&mut self, SignAt { column, row }: SignAt, signs: &str, ink: Rgb) {
        self.signs.write(column, row, signs, ink);
    }

    pub fn draw_vignette(&mut self, at: SignAt, vignette: &Vignette) {
        let inks = self.paper.inks;
        for ([right, down], letter, ink) in vignette.letters_for(self.paper.finer()) {
            let SignAt { column, row } = at.right(right).down(down);
            self.signs.put(column, row, Sign::of(letter), inks.rgb(ink));
        }
    }

    pub fn draw_mark_after_the_words(&mut self, at: SignAt) {
        let finer = self.paper.finer();
        for row in 0..finer {
            self.draw(at.down(row), &"#".repeat(finer), self.paper.inks.red);
        }
    }

    pub fn draw_strokes_of_rain(&mut self, at: [usize; 2], wetness: ZeroToOne) {
        let finer = self.paper.finer();
        let strokes = "/".repeat((wetness * (COLUMNS_OF_THE_STROKES * finer) as f32).round() as usize);
        for row in 0..finer {
            self.draw(self.sign_at(at).right(finer - 1 - row).down(row), &strokes, self.paper.inks.blue);
        }
    }

    pub fn title_in_a_rule(&mut self, first_row: Row, title: &[String]) {
        const HALF_OF_A_CAPITAL: f32 = 0.275;
        const DASH_OVER_ITS_BASELINE: f32 = 0.23;
        let Paper { inks, first, end, .. } = self.paper;
        let finer = self.paper.finer() as f32;
        let middle_of_the_rule = (self.row_of_signs_for_a_rule() as f32 + BASELINE - DASH_OVER_ITS_BASELINE) / finer;
        let above_the_row = BASELINE_OF_WORDS - HALF_OF_A_CAPITAL - middle_of_the_rule;
        for (i, words) in title.iter().enumerate() {
            let row = (first_row + i) as f32 - above_the_row;
            self.say_between_the_rows(first + BEFORE_A_TITLE, row, words, inks.black);
        }
        let last_row = first_row + title.len() - 1;
        let title_ends = first + BEFORE_A_TITLE + title.last().map_or(0, |words| count(words)) + 1;
        self.rule(last_row, [first, first + BEFORE_A_TITLE - 1], inks.quiet);
        self.rule(last_row, [title_ends, end], inks.quiet);
    }

    fn row_of_signs_for_a_rule(&self) -> usize {
        self.paper.finer() / 2 - 1
    }

    pub fn rule(&mut self, row: Row, [from, to]: [Column; 2], ink: Rgb) {
        let at = self.sign_at([from, row]).down(self.row_of_signs_for_a_rule());
        self.draw(at, &"-".repeat(to.saturating_sub(from) * self.paper.finer()), ink);
    }

    pub fn dots(&mut self, row: Row, [from, to]: [Column; 2]) {
        let finer = self.paper.finer();
        let on_the_baseline = self.sign_at([from, row]).down(finer - 1);
        self.draw(on_the_baseline, &".".repeat(to.saturating_sub(from) * finer), self.paper.inks.quiet);
    }

    pub fn fact(&mut self, row: Row, [from, to]: [Column; 2], name: &str, value: &str) {
        let Paper { inks, .. } = self.paper;
        self.say([from, row], name, inks.black);
        self.dots(row, [from + count(name) + 1, to.saturating_sub(count(value) + 1)]);
        self.say_up_to([to, row], value, inks.black);
    }

    pub fn boxed(&mut self, [from, to]: [Column; 2], [top, end]: [Row; 2], ink: Rgb) {
        let [first, past_the_last] = [self.sign_at([from, top]), self.sign_at([to, end])];
        self.boxed_from_sign_to_sign(
            first,
            SignAt { column: past_the_last.column - 1, row: past_the_last.row - 1 },
            ink,
        );
    }

    pub fn boxed_from_sign_to_sign(&mut self, first: SignAt, last: SignAt, ink: Rgb) {
        self.frame(first, last, ["+", "+"], ink);
    }

    pub fn bubble(&mut self, first: SignAt, last: SignAt, ink: Rgb) {
        self.frame(first, last, [".", "'"], ink);
    }

    fn frame(&mut self, first: SignAt, last: SignAt, [corners_above, corners_below]: [&str; 2], ink: Rgb) {
        let across = "-".repeat((last.column - first.column).saturating_sub(1));
        self.draw(first, &format!("{corners_above}{across}{corners_above}"), ink);
        self.draw(SignAt { row: last.row, ..first }, &format!("{corners_below}{across}{corners_below}"), ink);
        for row in first.row + 1..last.row {
            for column in [first.column, last.column] {
                self.draw(SignAt { column, row }, "|", ink);
            }
        }
    }

    pub fn take_the_signs_of(&mut self, first_row: Row, other: Block) -> Vec<El> {
        self.signs.put_sheet(first_row * self.paper.finer(), &other.signs);
        other.words
    }

    pub fn print(self, album: &Album, name: &str) -> El {
        let height = self.paper.tall(self.rows());
        let Block { paper, signs, words } = self;
        let signs =
            (!signs.is_blank()).then(|| signs.print(album, name, paper.letter_of_a_sign()).absolute(paper.x(0), 0.0));
        el().size(paper.width, height).child(always_there(signs)).children(words)
    }
}

fn always_there(signs: Option<El>) -> El {
    row().absolute(0.0, 0.0).children(signs)
}
