use super::block::{Block, count};
use super::paper::SizeOfWords;
use crate::ui::design::wrapping::{wrap, wrap_evenly};

pub struct SevereTitle {
    size: SizeOfWords,
    rows: Vec<String>,
}

impl SevereTitle {
    pub fn as_large_as_fits(title: &str, [columns, rows_on_paper]: [usize; 2]) -> Option<SevereTitle> {
        [SizeOfWords::TitleOfASevereWarning, SizeOfWords::Reading].into_iter().find_map(|size| {
            let columns = columns / size.times_the_reading_size();
            let title = SevereTitle { size, rows: wrap_evenly(title, columns) };
            let fits = title.rows.iter().all(|row| count(row) <= columns) && title.rows() <= rows_on_paper;
            fits.then_some(title)
        })
    }

    pub fn on_a_page(title: &str, columns: usize) -> SevereTitle {
        SevereTitle::as_large_as_fits(title, [columns, usize::MAX])
            .unwrap_or_else(|| SevereTitle { size: SizeOfWords::Reading, rows: wrap(title, columns) })
    }

    pub fn rows(&self) -> usize {
        self.rows.len() * self.size.times_the_reading_size()
    }

    pub fn say(self, block: &mut Block, [left, top]: [usize; 2]) {
        let ink = block.paper.inks.black;
        for (i, row) in self.rows.into_iter().enumerate() {
            block.say_in(self.size, [left, top + i * self.size.times_the_reading_size()], row, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_severe_title_is_large_unless_the_paper_is_too_small() {
        let times_and_rows = |room| {
            let title = SevereTitle::as_large_as_fits("Winter storm warning", room)?;
            Some((title.size.times_the_reading_size(), title.rows()))
        };
        assert_eq!(times_and_rows([80, 9]), Some((2, 2)));
        assert_eq!(times_and_rows([36, 9]), Some((2, 4)));
        assert_eq!(times_and_rows([36, 3]), Some((1, 1)));
        assert_eq!(times_and_rows([3, 9]), None);
    }
}
