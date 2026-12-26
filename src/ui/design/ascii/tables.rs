use super::block::{Block, columns_of_large_degrees, count};
use super::paper::{Column, Inks, Paper};
use super::roll::Roll;
use super::skies;
use crate::report::{Detail, NextTwoHours, Report};
use crate::ui::design::row_that_opens_a_day;
use crate::ui::design::wrapping::{after_a_comma, wrap, wrap_evenly};
use crate::units::{Celsius, Extent};
use crate::weather::forecast::temperatures_of_days;

pub const BARRY: &str = "BARRY>";
const ROWS_OF_A_DAY: usize = 3;

pub fn title(roll: &mut Roll, paper: Paper, words: &str) {
    const RULE_AROUND_IT: usize = 5;
    let rows = wrap(words, paper.inside().saturating_sub(RULE_AROUND_IT).max(1));
    let mut block = Block::new(paper, 1 + rows.len());
    for (i, row) in rows.iter().enumerate() {
        if i + 1 == rows.len() {
            block.rule(1 + i, row);
        } else {
            block.say([paper.first + 3, 1 + i], row, paper.inks.black);
        }
    }
    roll.print(block);
}

pub fn comment(roll: &mut Roll, paper: Paper, words: &str) {
    let after_the_name = paper.first + count(BARRY) + 1;
    let has_room_beside_the_name = paper.inside() >= 34;
    let (left, top) = if has_room_beside_the_name { (after_the_name, 0) } else { (paper.first, 1) };
    let rows = wrap_evenly(words, paper.end - left);
    let mut block = Block::new(paper, top + rows.len());
    block.draw([paper.first, 0], BARRY, paper.inks.red);
    for (i, row) in rows.iter().enumerate() {
        block.say([left, top + i], row, paper.inks.black);
    }
    roll.print(block);
}

struct ColumnsOfAWeek {
    is_stacked: bool,
    sky: Column,
    rain_ends: Column,
    low_ends: Column,
    bar: [Column; 2],
    end: Column,
}

impl ColumnsOfAWeek {
    const NAME: usize = 10;
    const RAIN: usize = 4;

    fn new(paper: &Paper, low: usize, columns_of_the_high: usize) -> ColumnsOfAWeek {
        const NARROWEST_BAR: usize = 5;
        let sky = paper.first + Self::NAME + 1;
        let rain_ends = sky + skies::WIDE + 1 + Self::RAIN;
        let low_ends = rain_ends + 1 + low;
        let end_of_the_bar = paper.end.saturating_sub(columns_of_the_high + 1);
        let is_stacked = end_of_the_bar < low_ends + 1 + NARROWEST_BAR;
        ColumnsOfAWeek {
            is_stacked,
            sky,
            rain_ends,
            low_ends,
            bar: [low_ends + 1, end_of_the_bar.max(low_ends + 2)],
            end: paper.end,
        }
    }

    fn rows_of_a_day(&self) -> usize {
        if self.is_stacked { 4 } else { ROWS_OF_A_DAY }
    }
}

pub fn week(roll: &mut Roll, paper: Paper, report: &Report) {
    let units = report.units;
    let temps = temperatures_of_days(&report.days);
    let words: Vec<_> = report.days.iter().map(|day| [units.temp(day.low), units.temp(day.high)]).collect();
    let widest_low = words.iter().map(|[low, _]| count(low)).max().unwrap_or(0);
    let widest_high = words.iter().map(|[_, high]| columns_of_large_degrees(high)).max().unwrap_or(0);
    let columns = ColumnsOfAWeek::new(&paper, widest_low, widest_high);
    let Inks { black, blue, .. } = paper.inks;
    for (i, (day, [low, high])) in report.days.iter().zip(&words).enumerate() {
        let c = &columns;
        let mut block = Block::new(paper, c.rows_of_a_day());
        block.say_large([paper.first, 0], report.short_name(i), black);
        block.say_large_degrees_up_to([c.end, 0], high, black);
        let has_room_for_the_sky = c.sky + skies::WIDE + widest_high <= c.end;
        if has_room_for_the_sky {
            block.draw_sky([c.sky, 0], day.sky, false);
        }
        let rain = report.rain_on(day);
        let drops = "/".repeat((day.chance.unwrap_or(0.0) * 5.0).round() as usize);
        if c.is_stacked {
            block.say([paper.first, 2], format!("Low {low}"), black);
            block.say_up_to([c.end, 2], rain, blue);
        } else {
            block.say_up_to([c.rain_ends, 0], rain, blue);
            block.draw([c.rain_ends - ColumnsOfAWeek::RAIN, 1], &drops, blue);
            block.say_up_to([c.low_ends, 0], low, black);
            bar_from_to(&mut block, 0, c.bar, [day.low, day.high], temps);
        }
        roll.print_with(block, |view| row_that_opens_a_day(report, i).child(view));
    }
}

pub fn bar_from_to(block: &mut Block, row: usize, [from, to]: [Column; 2], [low, high]: [Celsius; 2], all: Extent) {
    let Inks { quiet, red, .. } = block.paper.inks;
    let last = to - from - 1;
    let column = |celsius: Celsius| {
        let part = (celsius - all.least) / all.length().max(1.0);
        from + ((part * last as f32).round() as usize).min(last)
    };
    let (low, high) = (column(low), column(high));
    block.dots(row, [from, to], quiet);
    block.draw([low, row], &"=".repeat(high - low + 1), red);
    block.draw([low, row], "[", red);
    block.draw([high, row], "]", red);
}

pub fn details(roll: &mut Roll, paper: Paper, details: &[Detail]) {
    const LEAST_DOTS: usize = 4;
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
    const LEAST_TO_FILL_THE_HEIGHT: f32 = 2.0;
    const QUARTERS_IN_HALF_AN_HOUR: usize = 2;
    let Inks { blue, quiet, .. } = paper.inks;
    let rates = &soon.millimetres_per_hour_by_quarter;
    let most = rates.iter().copied().fold(LEAST_TO_FILL_THE_HEIGHT, f32::max);
    let wide = paper.inside() / rates.len();
    let mut block = Block::new(paper, TALL + 1);
    for (i, rate) in rates.iter().enumerate() {
        let left = paper.first + i * wide;
        let tall = if *rate > 0.0 { (rate / most * TALL as f32).ceil() as usize } else { 0 };
        for row in 0..TALL {
            if row < tall {
                block.draw([left, TALL - 1 - row], &"/".repeat(wide.saturating_sub(1).max(1)), blue);
            }
        }
        if tall == 0 {
            block.dots(TALL - 1, [left, left + wide.saturating_sub(1).max(1)], quiet);
        }
    }
    let names = if wide * QUARTERS_IN_HALF_AN_HOUR > count("+30 min") {
        ["Now", "30 min", "1 hour", "90 min"]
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
