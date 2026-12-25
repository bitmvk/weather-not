use super::Grid;
use crate::ui::palette::Rgb;
use rune::{El, col};

const NARROWEST_LETTER_ANYONE_CAN_READ: f32 = 4.6;

pub struct Setting {
    rows: Vec<String>,
    letter: f32,
    is_tall: bool,
}

impl Setting {
    pub fn keeping_the_rows_if_they_come_out_large_enough(rows: &[String], room: [f32; 2]) -> Setting {
        const LEAST_PART_OF_THE_LARGEST: f32 = 0.65;
        let kept = Setting::largest(room, |_| rows.to_vec());
        let filling = Setting::filling(&rows.join(" "), room);
        kept.filter(|kept| kept.letter >= filling.letter * LEAST_PART_OF_THE_LARGEST).unwrap_or(filling)
    }

    pub fn filling(words: &str, room: [f32; 2]) -> Setting {
        let letter = NARROWEST_LETTER_ANYONE_CAN_READ;
        let longer_than_its_room =
            || Setting { rows: wrap(words, (room[0] / letter) as usize), letter, is_tall: false };
        Setting::largest(room, |columns| wrap(words, columns)).unwrap_or_else(longer_than_its_room)
    }

    fn largest([width, height]: [f32; 2], rows_of: impl Fn(usize) -> Vec<String>) -> Option<Setting> {
        const WIDEST_LETTER: f32 = 34.0;
        const STEP: f32 = 0.4;
        let letters = (0..).map(|step| WIDEST_LETTER - step as f32 * STEP);
        letters.take_while(|&letter| letter >= NARROWEST_LETTER_ANYONE_CAN_READ).find_map(|letter| {
            let columns = (width / letter) as usize;
            let rows = rows_of(columns);
            let g = Grid { letter };
            let fits_with = |height_of_a_row: f32| rows.len() as f32 * height_of_a_row <= height;
            let is_tall = fits_with(g.height_of_tall_letters());
            let fits = (is_tall || fits_with(g.height_of_big_letters(1.0)))
                && rows.iter().all(|row| row.chars().count() <= columns);
            fits.then_some(Setting { rows, letter, is_tall })
        })
    }

    pub fn draw(self, ink_of_row: impl Fn(usize) -> Rgb) -> El {
        let g = Grid { letter: self.letter };
        let row = |(i, row)| if self.is_tall { g.tall(row, ink_of_row(i)) } else { g.big(row, 1.0, ink_of_row(i)) };
        col().children(self.rows.into_iter().enumerate().map(row))
    }
}

pub fn wrap(words: &str, columns: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for word in words.split_whitespace() {
        match rows.last_mut() {
            Some(row) if row.chars().count() + 1 + word.chars().count() <= columns => {
                row.push(' ');
                row.push_str(word);
            }
            _ => rows.push(word.to_owned()),
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_longer_than_a_row_gets_one_to_itself() {
        assert_eq!(wrap("a thunderstorm by  tea", 8), ["a", "thunderstorm", "by tea"]);
    }
}
