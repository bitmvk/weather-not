use super::block::{Block, SignAt};
use super::paper::{Column, Inks, Row};
use crate::interpolation::{curve_past_hours, value_on_a_curve};
use crate::ui::design::chart::LEAST_DEGREES_IN_THE_HOURS;
use crate::units::{Celsius, Extent};
use crate::weather::Hour;

const SIGNS_OF_THE_LINE: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Hour,
    HeldHour,
}

pub struct Range {
    temperatures: Vec<[f32; 2]>,
    margins: Vec<[f32; 2]>,
    has_margins: bool,
    coldest: Celsius,
    signs_of_a_degree: f32,
    first: usize,
    signs: usize,
    finer: usize,
}

impl Range {
    pub fn new(hours: &[(Row, &Hour)], rows_of_an_hour: usize, [from, to]: [Column; 2], finer: usize) -> Range {
        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let ends = hours.iter().flat_map(|(_, hour)| [hour.temp - margin(hour), hour.temp + margin(hour)]);
        let temps = Extent::of(ends);
        let curve_of = |value: &dyn Fn(&Hour) -> f32| {
            let points: Vec<_> = hours.iter().map(|(row, hour)| [*row as f32, value(hour)]).collect();
            curve_past_hours(&points, rows_of_an_hour as f32)
        };
        let signs = (to - from) * finer;
        Range {
            temperatures: curve_of(&|hour| hour.temp),
            margins: curve_of(&margin),
            has_margins: hours.iter().any(|(_, hour)| hour.margin.is_some()),
            coldest: temps.least,
            signs_of_a_degree: (signs - SIGNS_OF_THE_LINE) as f32 / temps.length().max(LEAST_DEGREES_IN_THE_HOURS),
            first: from * finer,
            signs,
            finer,
        }
    }

    fn signs_from_the_coldest(&self, row: f32) -> f32 {
        (value_on_a_curve(&self.temperatures, row) - self.coldest) * self.signs_of_a_degree
    }

    pub fn first_sign_of_the_line(&self, row: f32) -> usize {
        self.first + self.within(self.signs_from_the_coldest(row), SIGNS_OF_THE_LINE)
    }

    fn within(&self, sign: f32, long: usize) -> usize {
        (sign.round().max(0.0) as usize).min(self.signs.saturating_sub(long))
    }

    pub fn draw(&self, block: &mut Block, first_row: Row, rows: usize, mark: Mark) {
        const STANDS_UPRIGHT: f32 = 0.3;
        let Inks { orange, red, .. } = block.paper.inks;
        for sign_row in 0..rows * self.finer {
            let of_a_row = 1.0 / self.finer as f32;
            let row = first_row as f32 + sign_row as f32 * of_a_row;
            let at = |sign: usize| SignAt { column: self.first + sign, row: sign_row };
            let here = self.signs_from_the_coldest(row);
            if self.has_margins {
                let margin = value_on_a_curve(&self.margins, row) * self.signs_of_a_degree;
                let edges = [here - margin, here + margin + 1.0].map(|sign| self.within(sign, 1));
                block.draw(at(edges[0]), &".".repeat(edges[1] - edges[0]), orange);
                edges.into_iter().for_each(|edge| block.draw(at(edge), ":", orange));
            }
            let [above, below] = [-0.5, 0.5].map(|part| self.signs_from_the_coldest(row + part * of_a_row));
            let line = match below - above {
                slope if slope.abs() < STANDS_UPRIGHT => "||",
                slope if slope > 0.0 => r"\\",
                _ => "//",
            };
            let (signs, here) = match mark {
                _ if sign_row > 0 => (line, here),
                Mark::Hour => ("@@", here),
                Mark::HeldHour => ("(@@)", here - 1.0),
            };
            block.draw(at(self.within(here, signs.len())), signs, red);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::design::ascii::paper::tests::paper;

    #[test]
    fn the_line_stays_in_its_columns_and_goes_right_as_it_gets_warmer() {
        for finer in [2, 4] {
            for across in [[17, 18], [17, 23], [17, 60]] {
                let hours = [-12.0, -3.0, 4.0, 31.0].map(|temp| Hour { temp, margin: Some(3.0), ..Hour::default() });
                let hours: Vec<_> = hours.iter().enumerate().map(|(i, hour)| (2 + 2 * i, hour)).collect();
                let range = Range::new(&hours, 2, across, finer);
                let line: Vec<_> = (2..10).map(|row| range.first_sign_of_the_line(row as f32)).collect();
                assert!(line.is_sorted(), "{line:?}");
                assert!(line[0] >= across[0] * finer && line[7] + SIGNS_OF_THE_LINE <= across[1] * finer, "{line:?}");
                let paper = paper(360.0, if finer == 2 { 1.0 } else { 2.0 });
                range.draw(&mut Block::new(paper, 8), 2, 8, Mark::HeldHour);
            }
        }
    }
}
