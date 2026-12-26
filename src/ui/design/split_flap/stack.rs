use super::board::Board;
use super::pace::Pace;
use super::plate::{BETWEEN_PLATES, Ink, Letters, Plate, Row, Side, Tone, Words};
use crate::ui::app::State;
use crate::ui::design::wrapping::{wrap, wrap_evenly};
use rune::{Cx, El, el};

pub const FROM_THE_EDGE: f32 = 10.0;

#[derive(Clone, Copy, Debug)]
pub struct Sizes {
    pub times: f32,
    pub margin: f32,
    pub width: f32,
    pub pixels_per_point: f32,
}

impl Sizes {
    pub fn new(cx: &Cx<State>, most: f32) -> Sizes {
        const SMALLEST: f32 = 0.85;
        const MARGIN: f32 = 12.0;
        let times = cx.system_text_scale().clamp(SMALLEST, most);
        Sizes { times, margin: MARGIN, width: cx.window_size().0, pixels_per_point: cx.env().scale }
    }

    pub fn inner(&self) -> f32 {
        (self.width - 2.0 * self.margin).max(1.0)
    }

    pub fn letters(&self, size: f32, weight: f32) -> Letters {
        Letters::new(size * self.times, weight)
    }
}

pub struct Stack {
    pub sizes: Sizes,
    pub y: f32,
    pub rows: Vec<Row>,
    over: Vec<El>,
}

impl Stack {
    pub fn new(sizes: Sizes, y: f32) -> Stack {
        Stack { sizes, y, rows: Vec::new(), over: Vec::new() }
    }

    pub fn skip(&mut self, points: f32) {
        self.y += points;
    }

    pub fn row(&mut self, key: impl Into<String>, tall: f32, plates: Vec<Plate>) -> [f32; 2] {
        let y = self.y;
        self.rows.push(Row { key: key.into(), y, tall, plates });
        self.y += tall + BETWEEN_PLATES;
        [y, tall]
    }

    pub fn over(&mut self, view: El) {
        self.over.push(view);
    }

    pub fn press(&mut self, button: El, [x, wide]: [f32; 2], [y, tall]: [f32; 2]) {
        self.over.push(button.absolute(x, y).size(wide, tall));
    }

    pub fn read_aloud(&mut self, words: &str, place: [f32; 2]) {
        self.press(el().label(words.to_owned()), [self.sizes.margin, self.sizes.inner()], place);
    }

    pub fn across(&self, tone: Tone) -> Plate {
        Plate::new(self.sizes.margin, self.sizes.inner(), tone)
    }

    pub fn label(&mut self, words: &str, letters: Letters, x: f32, [y, tall]: [f32; 2]) {
        let place = Plate::new(x, letters.width_of(words), Tone::Nothing);
        self.over.push(Words::new(words, letters, Side::Left(0.0)).quiet().view(&place, [y, tall], Ink::White.color()));
    }

    pub fn sentence(
        &mut self,
        key: &str,
        words: &str,
        letters: Letters,
        tall: f32,
        look: impl Fn(Plate) -> Plate,
    ) -> [f32; 2] {
        let room = self.sizes.inner() - 2.0 * FROM_THE_EDGE;
        let from = self.y;
        for (i, row) in rows_that_fit(words, letters, room).into_iter().enumerate() {
            let plate = self.across(Tone::Dark).in_strips().saying(Words::new(row, letters, Side::Left(FROM_THE_EDGE)));
            self.row(format!("{key} {i}"), tall, vec![look(plate)]);
        }
        [from, self.y - BETWEEN_PLATES - from]
    }

    pub fn print(self, board: &mut Board, turning: Option<&'static Pace>) -> El {
        let size = [self.sizes.width, self.y];
        let flaps = board.show(self.rows, size, self.sizes.pixels_per_point, turning);
        el().size(size[0], size[1]).instant_changes().child(flaps).children(self.over)
    }
}

pub fn rows_that_fit(words: &str, letters: Letters, room: f32) -> Vec<String> {
    const MOST_COLUMNS: usize = 120;
    let fits = |columns: &usize| wrap(words, *columns).iter().all(|row| letters.width_of(row) <= room);
    let is_one_word_a_row = |columns: &usize| *columns == 1;
    let columns = (1..=words.chars().count().clamp(1, MOST_COLUMNS))
        .rev()
        .find(|columns| fits(columns) || is_one_word_a_row(columns))
        .unwrap_or(1);
    wrap_evenly(words, columns)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_sentence_is_cut_where_it_fits() {
        let letters = crate::ui::design::split_flap::plate::Letters::new(16.0, 500.0);
        for row in rows_that_fit("Piss off, no it isn't. It's blazing sun and you're in a coat.", letters, 250.0) {
            assert!(letters.width_of(&row) <= 250.0, "{row}");
        }
    }
}
