use super::block::{Block, count};
use crate::ui::design::wrapping::{wrap, wrap_evenly};

pub struct Lines {
    pub times: usize,
    rows: Vec<String>,
}

impl Lines {
    pub fn as_large_as_fit(rows: &[String], [columns, rows_on_paper]: [usize; 2], most_times: usize) -> Option<Lines> {
        let whole = rows.join(" ");
        (1..=most_times).rev().find_map(|times| {
            let rows = wrap_evenly(&whole, columns / times);
            let fits = rows.iter().all(|row| count(row) <= columns / times) && rows.len() * times <= rows_on_paper;
            fits.then_some(Lines { times, rows })
        })
    }

    pub fn on_a_page(rows: &[String], columns: usize) -> Lines {
        const LARGEST: usize = 2;
        Lines::as_large_as_fit(rows, [columns, usize::MAX], LARGEST)
            .unwrap_or_else(|| Lines { times: 1, rows: wrap(&rows.join(" "), columns) })
    }

    pub fn rows(&self) -> usize {
        self.rows.len() * self.times
    }

    pub fn say(&self, block: &mut Block, at: [usize; 2]) {
        self.say_the_first(usize::MAX, block, at);
    }

    pub fn say_the_first(&self, letters: usize, block: &mut Block, [left, top]: [usize; 2]) {
        let ink = block.paper.inks.black;
        let mut letters_left = letters;
        for (i, line) in self.rows.iter().enumerate() {
            let typed: String = line.chars().take(letters_left).collect();
            letters_left = letters_left.saturating_sub(count(line));
            block.say_in_letters_of([left, top + i * self.times], typed, self.times, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_as_large_as_the_paper_lets_them_be() {
        let head = ["Wet, grey".to_owned(), "and naff.".to_owned()];
        let times_and_rows = |room| Lines::as_large_as_fit(&head, room, 4).map(|lines| (lines.times, lines.rows()));
        assert_eq!(times_and_rows([80, 9]), Some((4, 4)));
        assert_eq!(times_and_rows([36, 9]), Some((4, 8)));
        assert_eq!(times_and_rows([36, 4]), Some((2, 4)));
        assert_eq!(times_and_rows([19, 1]), Some((1, 1)));
        assert_eq!(times_and_rows([3, 9]), None);
        let split_in_a_bad_place = ["Wet,".to_owned(), "grey and naff.".to_owned()];
        assert_eq!(Lines::on_a_page(&split_in_a_bad_place, 34).rows, head);
    }
}
