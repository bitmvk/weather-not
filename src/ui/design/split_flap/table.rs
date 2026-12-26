use super::face::{Bar, Face, Line, Look, Side, blank, count_of_flaps, write};
use super::grid::Stack;
use std::ops::Range;

const FEWEST_BARS: usize = 5;
const FEWEST_FLAPS_UNDER_A_NAME: usize = 2;
const BETWEEN_COLUMNS: usize = 1;

pub type PaintBars<'a> = Box<dyn Fn(usize, usize) -> Vec<Bar> + 'a>;

pub enum Cells<'a> {
    Words { words: Vec<String>, side: Side, is_quiet: bool },
    Bars(PaintBars<'a>),
}

pub struct Column<'a> {
    pub name: String,
    pub rank: usize,
    pub cells: Cells<'a>,
}

impl<'a> Column<'a> {
    pub fn of_words(name: impl Into<String>, rank: usize, words: Vec<String>) -> Column<'a> {
        Column { name: name.into(), rank, cells: Cells::Words { words, side: Side::Right, is_quiet: false } }
    }

    pub fn of_bars(name: impl Into<String>, rank: usize, paint: PaintBars<'a>) -> Column<'a> {
        Column { name: name.into(), rank, cells: Cells::Bars(paint) }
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

    fn has_bars(&self) -> bool {
        matches!(self.cells, Cells::Bars(_))
    }

    fn fewest_flaps(&self) -> usize {
        match &self.cells {
            Cells::Words { words, .. } => {
                words.iter().map(|words| count_of_flaps(words)).max().unwrap_or(0).max(FEWEST_FLAPS_UNDER_A_NAME)
            }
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

fn fewest_flaps_of_a_line(columns: &[Column], some: &[usize]) -> usize {
    let has_a_gap_before_it = |&&i: &&usize| !columns[i].has_bars();
    let gaps = some.iter().filter(has_a_gap_before_it).count().saturating_sub(1) * BETWEEN_COLUMNS;
    some.iter().map(|&i| columns[i].fewest_flaps()).sum::<usize>() + gaps
}

fn line_with_the_widest_bars(columns: &[Column], some: &[usize], wide: usize) -> Vec<Span> {
    let free = wide.saturating_sub(fewest_flaps_of_a_line(columns, some));
    let takes_what_is_free = some.iter().copied().find(|&i| columns[i].has_bars()).or(some.last().copied());
    let mut from = 0;
    let span = |&column: &usize| {
        let more = if takes_what_is_free == Some(column) { free } else { 0 };
        let (empty_before, wanted) = match columns[column].has_bars() {
            _ if from == 0 => (0, more),
            true => (BETWEEN_COLUMNS.min(more), more),
            false => (BETWEEN_COLUMNS, BETWEEN_COLUMNS + more),
        };
        let to = (from + columns[column].fewest_flaps() + wanted).min(wide);
        let flaps = from.min(to)..to;
        from = to;
        Span { column, empty_before: empty_before.min(flaps.len()), flaps }
    };
    some.iter().map(span).collect()
}

fn lines_below(columns: &[Column], rest: &[usize], wide: usize) -> Vec<Vec<Span>> {
    let mut lines: Vec<Vec<usize>> = Vec::new();
    for &column in rest {
        match lines.last_mut() {
            Some(line) if fewest_flaps_of_a_line(columns, &[&line[..], &[column]].concat()) <= wide => {
                line.push(column)
            }
            _ => lines.push(vec![column]),
        }
    }
    let shared_equally = |line: Vec<usize>| {
        let count = line.len();
        let span = |(i, column)| Span { column, flaps: wide * i / count..wide * (i + 1) / count, empty_before: 0 };
        line.into_iter().enumerate().map(span).collect()
    };
    lines.into_iter().map(shared_equally).collect()
}

pub struct Table<'a> {
    columns: Vec<Column<'a>>,
    lines: Vec<Vec<Span>>,
    wide: usize,
}

impl<'a> Table<'a> {
    pub fn new(columns: Vec<Column<'a>>, wide: usize, what_does_not_fit: WhatDoesNotFit) -> Table<'a> {
        let mut by_rank: Vec<usize> = (0..columns.len()).collect();
        by_rank.sort_by_key(|&i| columns[i].rank);
        let fits = |count: &usize| fewest_flaps_of_a_line(&columns, &by_rank[..*count]) <= wide;
        let count = (1..=columns.len()).take_while(fits).last().unwrap_or(1);
        let (first, rest) = by_rank.split_at(count.min(columns.len()));
        let in_order = |some: &[usize]| {
            let mut some = some.to_vec();
            some.sort_unstable();
            some
        };
        let mut lines = vec![line_with_the_widest_bars(&columns, &in_order(first), wide)];
        if what_does_not_fit == WhatDoesNotFit::GoesBelow {
            lines.extend(lines_below(&columns, &in_order(rest), wide));
        }
        Table { columns, lines, wide }
    }

    pub fn lines_of_a_row(&self) -> usize {
        self.lines.len()
    }

    pub fn bars(&self) -> Option<Range<usize>> {
        let span = self.lines.iter().flatten().find(|span| self.columns[span.column].has_bars())?;
        Some(span.filled())
    }

    pub fn row(&self, row: usize, look: Look) -> Vec<Line> {
        let line = |spans: &Vec<Span>| {
            let mut line = blank(self.wide, look.ground);
            for span in spans {
                let cells = &mut line[span.filled()];
                match &self.columns[span.column].cells {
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
        for spans in &self.lines {
            let line = stack.bare_lines(1).start;
            for span in spans {
                let column = &self.columns[span.column];
                let flaps = if column.has_bars() { span.filled() } else { span.flaps.clone() };
                stack.paint(&column.name, flaps, line, column.side_of_its_name());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::face::{LIGHT, words_on};
    use super::*;

    fn table(wide: usize, what_does_not_fit: WhatDoesNotFit) -> Table<'static> {
        let words = |words: [&str; 2]| words.map(str::to_owned).to_vec();
        let columns = vec![
            Column::of_words("Time", 0, words(["Now", "15:00"])).written_from_the_left(),
            Column::of_words("Temp", 1, words(["10°", "9°"])),
            Column::of_words("Feels", 5, words(["6°", "5°"])).quietly(),
            Column::of_bars("Likely range", 2, Box::new(|_, wide| vec![Bar::Likely; wide])),
            Column::of_words("Rain", 3, words(["90%", "5%"])),
            Column::of_words("km/h", 4, words(["20", "9"])).quietly(),
        ];
        Table::new(columns, wide, what_does_not_fit)
    }

    fn words(table: &Table) -> Vec<String> {
        table.row(1, Look::USUAL).iter().map(|line| words_on(line)).collect()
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
    fn a_picked_row_is_light_from_end_to_end() {
        let row = table(28, WhatDoesNotFit::GoesBelow).row(0, Look::PICKED);
        let beside_the_bars = row[0].iter().flatten().filter(|face| face.top == LIGHT.bytes()).count();
        assert_eq!(beside_the_bars, 28 - 8);
    }
}
