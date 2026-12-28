use super::block::{Block, COLUMNS_OF_THE_RULE_AROUND_A_TITLE, COLUMNS_OF_THE_STROKES, SignAt, count};
use super::paper::{Column, Inks, Paper, Row};
use super::roll::Roll;
use super::vignettes::{COLUMNS_OF_A_SKY, Vignette};
use crate::report::{Detail, NextTwoHours, Report};
use crate::ui::design::cells::{self, Cell, fit, side_by_side};
use crate::ui::design::row_that_opens_a_day;
use crate::ui::design::wrapping::{after_a_comma, wrap};
use crate::units::{Celsius, Extent};
use crate::weather::Day;
use crate::weather::forecast::temperatures_of_days;

pub const BARRY: &str = "BARRY>";
const ROWS_OF_A_DAY: usize = 3;

pub fn title(roll: &mut Roll, paper: Paper, words: &str) {
    let rows = wrap(words, paper.inside().saturating_sub(COLUMNS_OF_THE_RULE_AROUND_A_TITLE).max(1));
    let mut block = Block::new(paper, 1 + rows.len());
    block.title_in_a_rule(1, &rows);
    roll.print(block);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PartOfARow {
    Name,
    Sky,
    Fact,
    Low,
    Bar,
    High,
}

enum ColumnsOfAWeek {
    InALine { sky: Column, rain_ends: Column, low_ends: Column, bar: [Column; 2] },
    Stacked { sky: Column },
}

impl ColumnsOfAWeek {
    fn new(paper: &Paper, [name, rain, low, high]: [usize; 4]) -> ColumnsOfAWeek {
        const NARROWEST_BAR: usize = 5;
        const SPACE: usize = 1;
        let line = [
            (PartOfARow::Name, Cell::of(name)),
            (PartOfARow::Sky, Cell::of(COLUMNS_OF_A_SKY).after_a_gap(SPACE)),
            (PartOfARow::Fact, Cell::of(rain.max(COLUMNS_OF_THE_STROKES)).after_a_gap(SPACE)),
            (PartOfARow::Low, Cell::of(low).after_a_gap(SPACE)),
            (PartOfARow::Bar, Cell::of(NARROWEST_BAR).after_a_gap(SPACE).taking_the_room_left()),
            (PartOfARow::High, Cell::of(high).after_a_gap(SPACE)),
        ];
        let placed = side_by_side(&line, [paper.first, paper.end]);
        let across = |part| cells::across(&placed, part).expect("a place for every part of the row");
        let [sky, _] = across(PartOfARow::Sky);
        match fit(&line, paper.inside()) {
            true => ColumnsOfAWeek::InALine {
                sky,
                rain_ends: across(PartOfARow::Fact)[1],
                low_ends: across(PartOfARow::Low)[1],
                bar: across(PartOfARow::Bar),
            },
            false => ColumnsOfAWeek::Stacked { sky },
        }
    }

    fn rows_of_a_day(&self) -> usize {
        match self {
            ColumnsOfAWeek::InALine { .. } => ROWS_OF_A_DAY,
            ColumnsOfAWeek::Stacked { .. } => ROWS_OF_A_DAY + 1,
        }
    }
}

pub fn week(roll: &mut Roll, paper: Paper, report: &Report) {
    let units = report.units;
    let temps = temperatures_of_days(&report.days);
    let words = |(i, day): (usize, &Day)| {
        [report.short_name(i).to_owned(), report.rain_on(day), units.temp(day.low), units.temp(day.high)]
    };
    let words: Vec<_> = report.days.iter().enumerate().map(words).collect();
    let widest = [0, 1, 2, 3].map(|column| words.iter().map(|words| count(&words[column])).max().unwrap_or(0));
    let columns = ColumnsOfAWeek::new(&paper, widest);
    let Inks { black, blue, .. } = paper.inks;
    for (i, (day, [name, rain, low, high])) in report.days.iter().zip(&words).enumerate() {
        let mut block = Block::new(paper, columns.rows_of_a_day());
        block.say([paper.first, 0], name, black);
        block.say_up_to([paper.end, 0], high, black);
        let (ColumnsOfAWeek::InALine { sky, .. } | ColumnsOfAWeek::Stacked { sky }) = columns;
        block.draw_vignette(block.sign_at([sky, 0]), &Vignette::sky(day.sky, false, paper.inks));
        match columns {
            ColumnsOfAWeek::InALine { rain_ends, low_ends, bar, .. } => {
                block.say_up_to([rain_ends, 0], rain, blue);
                block.draw_strokes_of_rain([rain_ends - COLUMNS_OF_THE_STROKES, 1], day.chance.unwrap_or(0.0));
                block.say_up_to([low_ends, 0], low, black);
                bar_from_to(&mut block, 0, bar, [day.low, day.high], temps);
            }
            ColumnsOfAWeek::Stacked { .. } => {
                block.say([paper.first, 2], format!("Low {low}"), black);
                block.say_up_to([paper.end, 2], rain, blue);
            }
        }
        roll.print_with(block, |view| row_that_opens_a_day(report, i).child(view));
    }
}

pub fn bar_from_to(block: &mut Block, row: Row, across: [Column; 2], [low, high]: [Celsius; 2], all: Extent) {
    const SIGNS_OF_THE_NARROWEST: usize = 3;
    let red = block.paper.inks.red;
    let start = first_sign_of_the_lower_half(block, row, across);
    let signs = signs_across(block, across);
    let [low, high] = [low, high].map(|celsius| sign_of(celsius, all, signs - SIGNS_OF_THE_NARROWEST));
    let inside = "=".repeat(high - low + SIGNS_OF_THE_NARROWEST - 2);
    block.dots(row, across);
    block.draw(start.right(low), &format!(".{inside}."), red);
    block.draw(start.right(low).down(1), &format!("'{inside}'"), red);
}

pub fn dot_at(block: &mut Block, row: Row, across: [Column; 2], celsius: Celsius, all: Extent) {
    const DOT: [&str; 2] = ["..", "@@"];
    let start = first_sign_of_the_lower_half(block, row, across);
    let sign = sign_of(celsius, all, signs_across(block, across) - DOT[0].len());
    block.dots(row, across);
    for (i, signs) in DOT.into_iter().enumerate() {
        block.draw(start.right(sign).down(i), signs, block.paper.inks.red);
    }
}

fn first_sign_of_the_lower_half(block: &Block, row: Row, [from, _]: [Column; 2]) -> SignAt {
    const TALL: usize = 2;
    block.sign_at([from, row]).down(block.paper.finer() - TALL)
}

fn signs_across(block: &Block, [from, to]: [Column; 2]) -> usize {
    (to - from) * block.paper.finer()
}

fn sign_of(celsius: Celsius, all: Extent, last: usize) -> usize {
    let part = (celsius - all.least) / all.length().max(1.0);
    ((part * last as f32).round() as usize).min(last)
}

pub fn details(roll: &mut Roll, paper: Paper, name: &str, details: &[Detail]) {
    const LEAST_DOTS: usize = 4;
    if details.is_empty() {
        return;
    }
    title(roll, paper, name);
    for Detail { subject, value, note, .. } in details {
        let name = subject.name();
        let with_the_note = format!("{name}, {}", after_a_comma(note));
        let fits = count(&with_the_note) + LEAST_DOTS + count(value) <= paper.inside();
        let about = if note.is_empty() || !fits { name } else { &with_the_note };
        let mut block = Block::new(paper, 1);
        block.fact(0, [paper.first, paper.end], about, value);
        roll.print_with(block, |view| view.label(format!("{name}: {value}. {note}")));
    }
}

pub fn rain_soon(paper: Paper, soon: &NextTwoHours) -> Block {
    const TALL: usize = 4;
    const QUARTERS_IN_HALF_AN_HOUR: usize = 2;
    let Inks { blue, quiet, .. } = paper.inks;
    let rates = &soon.millimetres_per_hour_by_quarter;
    let most = soon.rate_that_fills_the_height();
    let wide = paper.inside() / rates.len();
    let mut block = Block::new(paper, TALL + 1);
    let signs = TALL * paper.finer();
    for (i, rate) in rates.iter().enumerate() {
        let left = paper.first + i * wide;
        if *rate > 0.0 {
            let strokes = "/".repeat((wide * paper.finer()).saturating_sub(1));
            let tall = ((rate / most * signs as f32).ceil() as usize).min(signs);
            for row in signs - tall..signs {
                block.draw(block.sign_at([left, 0]).down(row), &strokes, blue);
            }
        } else {
            block.dots(TALL - 1, [left, left + wide.saturating_sub(1).max(1)]);
        }
    }
    let names = if wide * QUARTERS_IN_HALF_AN_HOUR > count("+30 min") {
        NextTwoHours::HALF_HOURS
    } else {
        ["Now", "30", "60", "90"]
    };
    for (i, name) in names.into_iter().enumerate() {
        let left = paper.first + i * QUARTERS_IN_HALF_AN_HOUR * wide;
        if left + count(name) <= paper.end && i * QUARTERS_IN_HALF_AN_HOUR < rates.len() {
            block.say([left, TALL], name, quiet);
        }
    }
    block
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::design::ascii::paper::tests::paper;

    #[derive(Debug, PartialEq)]
    enum Pinned {
        InALine { sky: Column, rain_ends: Column, low_ends: Column, bar: [Column; 2] },
        Stacked { sky: Column },
    }

    fn pinned(width: f32, times: f32) -> Pinned {
        match ColumnsOfAWeek::new(&paper(width, times), [3, 4, 4, 4]) {
            ColumnsOfAWeek::InALine { sky, rain_ends, low_ends, bar } => {
                Pinned::InALine { sky, rain_ends, low_ends, bar }
            }
            ColumnsOfAWeek::Stacked { sky } => Pinned::Stacked { sky },
        }
    }

    #[test]
    fn the_columns_of_the_week_stay_where_they_are_at_every_width_and_size_of_the_letters() {
        assert_eq!(pinned(360.0, 1.0), Pinned::InALine { sky: 6, rain_ends: 16, low_ends: 21, bar: [22, 35] });
        assert_eq!(pinned(600.0, 1.0), Pinned::InALine { sky: 6, rain_ends: 16, low_ends: 21, bar: [22, 58] });
        assert_eq!(pinned(412.0, 1.3), Pinned::InALine { sky: 5, rain_ends: 15, low_ends: 20, bar: [21, 27] });
        assert_eq!(pinned(320.0, 2.0), Pinned::Stacked { sky: 6 });
    }
}
