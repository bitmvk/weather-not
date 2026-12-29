use super::colours::{Bar, Look};
use super::face::{Face, Line, Side, blank, count_of_flaps, write};
use super::grid::Stack;
use crate::report::FactOnAWidget;
use crate::ui::design::cells::{Cell, Fitted, fit, lines, most_by_rank, side_by_side};
use std::ops::Range;

pub const RANK_OF_A_CHOSEN_FACT: usize = 2;
const FEWEST_BARS: usize = 5;
const FEWEST_FLAPS_UNDER_A_NAME: usize = 2;
const BETWEEN_COLUMNS: usize = 1;
const BETWEEN_COLUMNS_WITH_THEIR_NAME: usize = 2;

pub type PaintBars<'a> = Box<dyn Fn(usize, usize) -> Vec<Bar> + 'a>;

pub enum Cells<'a> {
    Words { words: Vec<String>, side: Side, is_quiet: bool },
    Bars(PaintBars<'a>),
}

pub struct Column<'a> {
    pub name: String,
    pub rank: usize,
    pub cells: Cells<'a>,
    with_their_name: Option<Vec<String>>,
    in_short: Option<Vec<String>>,
    is_needed: bool,
}

fn most_flaps(words: &[String]) -> usize {
    words.iter().map(|words| count_of_flaps(words)).max().unwrap_or(0)
}

impl<'a> Column<'a> {
    fn of(name: String, rank: usize, cells: Cells<'a>) -> Column<'a> {
        Column { name, rank, cells, with_their_name: None, in_short: None, is_needed: false }
    }

    pub fn of_words(name: impl Into<String>, rank: usize, words: Vec<String>) -> Column<'a> {
        Column::of(name.into(), rank, Cells::Words { words, side: Side::Right, is_quiet: false })
    }

    pub fn of_bars(name: impl Into<String>, rank: usize, paint: PaintBars<'a>) -> Column<'a> {
        Column::of(name.into(), rank, Cells::Bars(paint))
    }

    pub fn written_from_the_left(mut self) -> Column<'a> {
        if let Cells::Words { side, .. } = &mut self.cells {
            *side = Side::Left;
        }
        self
    }

    pub fn quietly(mut self) -> Column<'a> {
        if let Cells::Words { is_quiet, .. } = &mut self.cells {
            *is_quiet = true;
        }
        self
    }

    pub fn that_can_stand_below(self, with_their_name: Vec<String>) -> Column<'a> {
        Column { with_their_name: Some(with_their_name), ..self }
    }

    pub fn or_in_short(self, words: Vec<String>) -> Column<'a> {
        Column { in_short: Some(words), ..self }
    }

    pub fn of_the_chosen_fact(facts: impl Iterator<Item = Option<FactOnAWidget>>) -> Column<'a> {
        let in_both_forms = |fact: Option<FactOnAWidget>| fact.map(|fact| (fact.in_full, fact.in_short));
        let (in_full, in_short) = facts.map(|fact| in_both_forms(fact).unwrap_or_default()).unzip();
        Column::of_words("", RANK_OF_A_CHOSEN_FACT, in_full).or_in_short(in_short).needed()
    }

    pub fn needed(self) -> Column<'a> {
        Column { is_needed: true, ..self }
    }

    fn shorten(&mut self) {
        if let (Cells::Words { words, .. }, Some(in_short)) = (&mut self.cells, self.in_short.take()) {
            *words = in_short;
        }
    }

    fn write_the_unit_against_the_number(&mut self) {
        if let Cells::Words { words, .. } = &mut self.cells {
            words.iter_mut().for_each(|words| words.retain(|letter| letter != ' '));
        }
    }

    fn leave_out_the_unit(&mut self) {
        if let Cells::Words { words, .. } = &mut self.cells {
            let is_of_the_number = |letter: char| letter.is_ascii_digit() || letter == '°';
            for words in words.iter_mut().filter(|words| words.contains(is_of_the_number)) {
                words.truncate(words.trim_end_matches(|letter| !is_of_the_number(letter)).len());
            }
        }
    }

    fn cell(&self) -> Cell {
        match self.cells {
            Cells::Words { .. } => Cell::of(self.fewest_flaps()).after_a_gap(BETWEEN_COLUMNS),
            Cells::Bars(_) => Cell::of(FEWEST_BARS).taking_the_room_left(),
        }
    }

    fn cell_with_its_name(&self) -> Option<Cell> {
        let flaps = most_flaps(self.with_their_name.as_deref()?);
        Some(Cell::of(flaps).after_a_gap(BETWEEN_COLUMNS_WITH_THEIR_NAME))
    }

    fn has_nothing_to_say(&self) -> bool {
        matches!(&self.cells, Cells::Words { words, .. } if words.iter().all(String::is_empty))
    }

    fn has_neither_a_name_nor_words(&self) -> bool {
        self.name.is_empty() && self.has_nothing_to_say()
    }

    fn has_bars(&self) -> bool {
        matches!(self.cells, Cells::Bars(_))
    }

    fn fewest_flaps(&self) -> usize {
        match &self.cells {
            Cells::Words { words, .. } => most_flaps(words).max(FEWEST_FLAPS_UNDER_A_NAME),
            Cells::Bars(_) => FEWEST_BARS,
        }
    }

    fn side_of_its_name(&self) -> Side {
        match self.cells {
            Cells::Words { side, .. } => side,
            Cells::Bars(_) => Side::Middle,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhatDoesNotFit {
    GoesBelow,
    IsLeftOut,
}

#[derive(Clone, Debug, PartialEq)]
struct Span {
    column: usize,
    flaps: Range<usize>,
    empty_before: usize,
}

impl Span {
    fn filled(&self) -> Range<usize> {
        self.flaps.start + self.empty_before..self.flaps.end
    }
}

fn line(columns: &[Column], some: &[usize]) -> Vec<(usize, Cell)> {
    some.iter().map(|&column| (column, columns[column].cell())).collect()
}

fn without_gaps(line: Vec<(usize, Cell)>) -> Vec<(usize, Cell)> {
    line.into_iter().map(|(column, cell)| (column, cell.after_a_gap(0))).collect()
}

fn spans(columns: &[Column], placed: Vec<(usize, [usize; 2])>) -> Vec<Span> {
    let mut end_of_the_one_before = 0;
    let span = |(column, [start, end]): (usize, [usize; 2])| {
        let from = std::mem::replace(&mut end_of_the_one_before, end);
        let more_than_the_fewest = (end - start).saturating_sub(columns[column].fewest_flaps());
        let gap_that_the_bars_take =
            if columns[column].has_bars() { BETWEEN_COLUMNS.min(more_than_the_fewest) } else { 0 };
        Span { column, flaps: from..end, empty_before: start - from + gap_that_the_bars_take }
    };
    placed.into_iter().map(span).collect()
}

fn line_cut_at_the_end(columns: &[Column], line: Vec<(usize, Cell)>, wide: usize) -> Vec<Span> {
    if fit(&line, wide) {
        return spans(columns, side_by_side(&line, [0, wide]));
    }
    let cut = |(column, across): (usize, [usize; 2])| (column, across.map(|flap| flap.min(wide)));
    spans(columns, side_by_side(&without_gaps(line), [0, wide]).into_iter().map(cut).collect())
}

struct LineOfARow {
    spans: Vec<Span>,
    says_the_names_itself: bool,
}

fn line_that_says_the_names_itself(columns: &[Column], some: &[usize], wide: usize) -> Option<LineOfARow> {
    let with_its_name = |&column: &usize| Some((column, columns[column].cell_with_its_name()?));
    let line: Vec<(usize, Cell)> = some.iter().map(with_its_name).collect::<Option<_>>()?;
    let spans = spans(columns, side_by_side(&line, [0, wide]));
    fit(&line, wide).then_some(LineOfARow { spans, says_the_names_itself: true })
}

fn lines_under_painted_names(columns: &[Column], some: &[usize], wide: usize) -> Vec<LineOfARow> {
    let with_the_free_flaps_shared = |line: Vec<usize>| {
        let needed: Vec<usize> = line.iter().map(|&column| columns[column].fewest_flaps()).collect();
        let free = wide.saturating_sub(needed.iter().sum());
        let count = line.len();
        let end = |i: usize| (needed[..i].iter().sum::<usize>() + free * i / count).min(wide);
        let span = |(i, column)| Span { column, flaps: end(i)..end(i + 1), empty_before: 0 };
        LineOfARow { spans: line.into_iter().enumerate().map(span).collect(), says_the_names_itself: false }
    };
    lines(&line(columns, some), wide, usize::MAX).into_iter().map(with_the_free_flaps_shared).collect()
}

fn lines_below(columns: &[Column], rest: &[usize], wide: usize) -> Vec<LineOfARow> {
    let some: Vec<usize> = rest.iter().copied().filter(|&column| !columns[column].has_nothing_to_say()).collect();
    if some.is_empty() {
        return Vec::new();
    }
    let one_line = line_that_says_the_names_itself(columns, &some, wide);
    one_line.map_or_else(|| lines_under_painted_names(columns, &some, wide), |line| vec![line])
}

pub struct Table<'a> {
    columns: Vec<Column<'a>>,
    lines: Vec<LineOfARow>,
    wide: usize,
}

impl<'a> Table<'a> {
    pub fn new(mut columns: Vec<Column<'a>>, wide: usize, what_does_not_fit: WhatDoesNotFit) -> Table<'a> {
        columns.retain(|column| !column.has_neither_a_name_nor_words());
        let mut by_rank: Vec<usize> = (0..columns.len()).collect();
        by_rank.sort_by_key(|&i| columns[i].rank);
        let needed: Vec<usize> = by_rank.iter().copied().filter(|&i| columns[i].is_needed).collect();
        let is_too_wide = |columns: &[Column]| !fit(&line(columns, &needed), wide);
        let shorten = |&column: &usize| (Column::shorten as fn(&mut Column<'a>), column);
        let write_tightly =
            |&column: &usize| (Column::write_the_unit_against_the_number as fn(&mut Column<'a>), column);
        let leave_out_the_unit = |&column: &usize| (Column::leave_out_the_unit as fn(&mut Column<'a>), column);
        let (name_of_the_row, values) = needed.split_at(needed.len().min(1));
        let ways = name_of_the_row.iter().map(shorten).chain(needed.iter().map(write_tightly));
        for (make_shorter, column) in
            ways.chain(values.iter().map(shorten)).chain(values.iter().map(leave_out_the_unit))
        {
            if is_too_wide(&columns) {
                make_shorter(&mut columns[column]);
            }
        }
        const COLUMNS_THAT_MAY_TOUCH: usize = 2;
        const FEWEST_COLUMNS_OF_A_ROW: usize = 1;
        let may_touch = &by_rank[..needed.len().min(COLUMNS_THAT_MAY_TOUCH)];
        let least = if fit(&without_gaps(line(&columns, may_touch)), wide) { may_touch.len() } else { 0 };
        let all = line(&columns, &(0..columns.len()).collect::<Vec<_>>());
        let at_least = least.max(FEWEST_COLUMNS_OF_A_ROW);
        let Fitted { shown, mut left_out } = most_by_rank(&all, |column| columns[column].rank, wide, at_least);
        let spans = line_cut_at_the_end(&columns, shown, wide);
        let mut lines = vec![LineOfARow { spans, says_the_names_itself: false }];
        if what_does_not_fit == WhatDoesNotFit::GoesBelow {
            left_out.sort_unstable();
            lines.extend(lines_below(&columns, &left_out, wide));
        }
        Table { columns, lines, wide }
    }

    pub fn lines_of_a_row(&self) -> usize {
        self.lines.len()
    }

    pub fn bars(&self) -> Option<Range<usize>> {
        let span = self.lines.iter().flat_map(|line| &line.spans).find(|span| self.columns[span.column].has_bars())?;
        Some(span.filled())
    }

    pub fn row(&self, row: usize, look: Look) -> Vec<Line> {
        let line = |LineOfARow { spans, says_the_names_itself }: &LineOfARow| {
            let mut line = blank(self.wide, look.ground);
            for span in spans {
                let cells = &mut line[span.filled()];
                let column = &self.columns[span.column];
                if let Some(words) = column.with_their_name.as_ref().filter(|_| *says_the_names_itself) {
                    write(cells, &words[row], Side::Left, look.quietly());
                    continue;
                }
                match &column.cells {
                    Cells::Words { words, side, is_quiet } => {
                        let look = if *is_quiet { look.quietly() } else { look };
                        write(cells, &words[row], *side, look);
                    }
                    Cells::Bars(paint) => {
                        let bars = paint(row, cells.len()).into_iter().map(|bar| Some(Face::blank(bar.paint(look))));
                        cells.iter_mut().zip(bars).for_each(|(place, bar)| *place = bar);
                    }
                }
            }
            line
        };
        self.lines.iter().map(line).collect()
    }

    pub fn paint_the_names(&self, stack: &mut Stack) {
        for names in self.lines.iter().filter(|line| !line.says_the_names_itself) {
            let line = stack.bare_lines(1).start;
            for span in &names.spans {
                let column = &self.columns[span.column];
                let flaps = if column.has_bars() { span.filled() } else { span.flaps.clone() };
                stack.paint(&column.name, flaps, line, column.side_of_its_name());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::face::words_on;
    use super::*;

    fn table(wide: usize, what_does_not_fit: WhatDoesNotFit) -> Table<'static> {
        let words = |words: [&str; 2]| words.map(str::to_owned).to_vec();
        let columns = vec![
            Column::of_words("Time", 0, words(["Now", "15:00"])).written_from_the_left(),
            Column::of_words("Temp", 1, words(["10°", "9°"])),
            Column::of_words("Feels", 3, words(["6°", "5°"]))
                .that_can_stand_below(words(["Feels 6°", "Feels 5°"]))
                .quietly(),
            Column::of_bars("Likely range", 2, Box::new(|_, wide| vec![Bar::Likely; wide])),
            Column::of_words("Rain", 4, words(["90%", "5%"])).that_can_stand_below(words(["Rain 90%", "Rain 5%"])),
            Column::of_words("km/h", 5, words(["20", "9"]))
                .that_can_stand_below(words(["20 km/h", "9 km/h"]))
                .quietly(),
        ];
        Table::new(columns, wide, what_does_not_fit)
    }

    fn words(table: &Table) -> Vec<String> {
        table.row(1, Look::BLACK_FLAPS).iter().map(|line| words_on(line)).collect()
    }

    #[test]
    fn a_row_has_one_line_and_the_bars_take_what_is_free() {
        let table = table(28, WhatDoesNotFit::GoesBelow);
        assert_eq!(words(&table), ["15:00  9° 5°           5%  9"]);
        assert_eq!(table.bars(), Some(13..21));
    }

    #[test]
    fn what_does_not_fit_beside_the_bars_goes_below_or_is_left_out() {
        assert_eq!(words(&table(14, WhatDoesNotFit::GoesBelow)), ["15:00  9°", "  5°   5%    9"]);
        assert_eq!(words(&table(14, WhatDoesNotFit::IsLeftOut)), ["15:00  9°"]);
        assert_eq!(words(&table(12, WhatDoesNotFit::IsLeftOut)), ["15:00     9°"]);
        assert_eq!(words(&table(3, WhatDoesNotFit::IsLeftOut)), ["15…"]);
    }

    #[test]
    fn a_column_without_a_value_keeps_room_for_its_name() {
        let columns = vec![
            Column::of_words("Time", 0, vec!["15:00".to_owned()]).written_from_the_left(),
            Column::of_bars("Likely range", 1, Box::new(|_, wide| vec![Bar::Likely; wide])),
            Column::of_words("Rain", 2, vec![String::new()]),
        ];
        assert_eq!(Table::new(columns, 20, WhatDoesNotFit::GoesBelow).bars(), Some(6..17));
    }

    #[test]
    fn a_column_without_a_name_or_a_word_takes_no_room() {
        let columns = vec![
            Column::of_words("Day", 0, vec!["Wed".to_owned()]).written_from_the_left().needed(),
            Column::of_words("", 1, vec![String::new()]).needed(),
            Column::of_words("High", 2, vec!["11°".to_owned()]),
        ];
        assert_eq!(
            words_on(&Table::new(columns, 7, WhatDoesNotFit::IsLeftOut).row(0, Look::BLACK_FLAPS)[0]),
            "WED 11°"
        );
    }

    #[test]
    fn a_needed_value_loses_its_unit_before_it_goes() {
        let words = |words: &str| vec![words.to_owned()];
        let table = |wide| {
            let columns = vec![
                Column::of_words("Day", 0, words("Wed")).written_from_the_left().needed(),
                Column::of_words("", 2, words("2.7 cm")).or_in_short(words("2.7 cm")).needed(),
                Column::of_words("High", 1, words("−7°")).needed(),
            ];
            words_on(&Table::new(columns, wide, WhatDoesNotFit::IsLeftOut).row(0, Look::BLACK_FLAPS)[0])
        };
        assert_eq!([14, 13, 12].map(table), ["WED 2.7 CM −7°", "WED 2.7CM −7°", "WED 2.7  −7°"]);
    }

    #[test]
    fn a_single_fact_below_says_its_name_itself() {
        assert_eq!(words(&table(21, WhatDoesNotFit::GoesBelow)), ["15:00  9° 5°       5%", "9 KM/H"]);
    }

    #[test]
    fn no_value_below_is_cut_when_one_is_wider_than_the_others() {
        let fact = |rank, value: &str| {
            let below = format!("{value} and more");
            Column::of_words("Fact", rank, vec![value.to_owned()]).that_can_stand_below(vec![below])
        };
        let table = |facts: [&str; 4]| {
            let facts = facts.iter().enumerate().map(|(i, value)| fact(i + 1, value));
            let time = Column::of_words("Time", 0, vec!["15:00 and later".to_owned()]);
            Table::new([time].into_iter().chain(facts).collect(), 14, WhatDoesNotFit::GoesBelow)
        };
        let said = words_on(&table(["6°", "28", "1013", "44"]).row(0, Look::BLACK_FLAPS)[1]);
        assert_eq!(said, " 6° 28 1013 44");
    }

    #[test]
    fn names_grow_short_and_the_gap_goes_before_a_temperature_does() {
        let names = |names: [&str; 2]| names.map(str::to_owned).to_vec();
        let table = |wide| {
            let temperatures = Column::of_words("Temp", 1, names(["10°", "−12°"])).needed();
            let times = Column::of_words("Time", 0, names(["Now", "15:00"])).written_from_the_left();
            Table::new(
                vec![times.or_in_short(names(["Now", "15"])).needed(), temperatures],
                wide,
                WhatDoesNotFit::IsLeftOut,
            )
        };
        let words = |wide| [0, 1].map(|row| words_on(&table(wide).row(row, Look::BLACK_FLAPS)[0]));
        assert_eq!(words(12), ["NOW      10°", "15:00   −12°"]);
        assert_eq!(words(7), ["NOW 10°", "15 −12°"]);
        assert_eq!(words(6), ["NOW", "15"]);
    }

    #[test]
    fn a_fact_that_says_nothing_all_day_takes_no_line_below() {
        let columns = vec![
            Column::of_words("Time", 0, vec!["15:00".to_owned()]).written_from_the_left(),
            Column::of_words("Rain", 1, vec![String::new()]).that_can_stand_below(vec![String::new()]),
        ];
        assert_eq!(Table::new(columns, 5, WhatDoesNotFit::GoesBelow).lines_of_a_row(), 1);
    }

    #[test]
    fn a_picked_row_is_light_from_end_to_end() {
        let row = table(28, WhatDoesNotFit::GoesBelow).row(0, Look::WHITE_FLAPS);
        let beside_the_bars =
            row[0].iter().flatten().filter(|face| face.top == Look::WHITE_FLAPS.ground.bytes()).count();
        assert_eq!(beside_the_bars, 28 - 8);
    }
}
