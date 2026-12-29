use super::colours::{Bar, Look};
use super::face::{Face, Line, Side, fit_on_a_line, line_with_a_value};
use super::grid::Stack;
use super::hours::flap_of;
use super::table::{Column, RANK_OF_A_CHOSEN_FACT, Table, WhatDoesNotFit};
use crate::report::{Detail, NextTwoHours, Report, name_of_what_falls_on};
use crate::ui::design::row_that_opens_a_day;
use crate::ui::design::wrapping::after_a_comma;
use crate::weather::Day;
use crate::weather::forecast::temperatures_of_days;

pub fn title(stack: &mut Stack, words: &str) {
    stack.blank_line();
    stack.say_aloud_too(words, stack.colours.usual);
}

pub fn table_of_the_week<'a>(
    report: &'a Report,
    chosen_fact: Option<Column<'a>>,
    wide: usize,
    what_does_not_fit: WhatDoesNotFit,
) -> Table<'a> {
    let (units, days) = (report.units, &report.days);
    let words = |say: &dyn Fn(&Day) -> String| days.iter().map(say).collect::<Vec<_>>();
    let temperatures = temperatures_of_days(days);
    let bars = move |row: usize, wide: usize| {
        let [low, high] = [days[row].low, days[row].high].map(|temp| flap_of(temp, temperatures, wide));
        let lit = if row == 0 { Bar::Signal } else { Bar::Lit };
        (0..wide).map(|flap| if (low..=high).contains(&flap) { lit } else { Bar::Unlit }).collect()
    };
    const LETTERS_IN_SHORT: usize = 3;
    let names: Vec<String> = (0..days.len()).map(|i| report.short_name(i).to_owned()).collect();
    let in_short = names.iter().map(|name| name.chars().take(LETTERS_IN_SHORT).collect()).collect();
    let rain =
        || Column::of_words(name_of_what_falls_on(days), RANK_OF_A_CHOSEN_FACT + 3, words(&|day| report.rain_on(day)));
    let columns = vec![
        Column::of_words("Day", 0, names).or_in_short(in_short).written_from_the_left().needed(),
        chosen_fact.unwrap_or_else(rain).quietly(),
        Column::of_words("Low", RANK_OF_A_CHOSEN_FACT + 1, words(&|day| units.temp(day.low))).quietly(),
        Column::of_bars("", RANK_OF_A_CHOSEN_FACT + 2, Box::new(bars)),
        Column::of_words("High", 1, words(&|day| units.temp(day.high))).needed(),
    ];
    Table::new(columns, wide, what_does_not_fit)
}

pub fn week(stack: &mut Stack, report: &Report) {
    let table = table_of_the_week(report, None, stack.grid.columns, WhatDoesNotFit::GoesBelow);
    table.paint_the_names(stack);
    for i in 0..report.days.len() {
        let from = stack.lines(table.row(i, stack.colours.usual)).start;
        stack.blank_line();
        stack.press(row_that_opens_a_day(report, i), from..stack.next());
    }
}

pub fn details(stack: &mut Stack, title: &str, details: &[Detail]) {
    let (columns, look) = (stack.grid.columns, stack.colours.usual);
    if !details.is_empty() {
        stack.say_aloud_too(title, look);
    }
    for detail in details {
        let subject = detail.subject.name();
        let with_the_note = format!("{subject}, {}", after_a_comma(&detail.note));
        let value_with_unit = detail.value_with_unit();
        let place = if !detail.note.is_empty() && fit_on_a_line(&with_the_note, &detail.value, columns) {
            stack.lines([line_with_a_value(&with_the_note, &detail.value, columns, look)])
        } else if fit_on_a_line(subject, &value_with_unit, columns) {
            stack.lines([line_with_a_value(subject, &value_with_unit, columns, look)])
        } else {
            let from = stack.say(subject, look.quietly()).start;
            from..stack.lines([line_with_a_value("", &value_with_unit, columns, look)]).end
        };
        stack.read_aloud(&format!("{subject}: {}. {}", detail.value, detail.note), place);
    }
}

pub fn lit_from_below(height: usize, line: usize, lines: usize, look: Look) -> Face {
    let leaves_from_below = 2 * (lines - line);
    let leaf = |up: usize| if up <= height { Bar::Lit } else { Bar::Unlit };
    Face::in_two_colours([leaf(leaves_from_below), leaf(leaves_from_below - 1)].map(|leaf| leaf.paint(look)))
}

pub fn rain_soon(stack: &mut Stack, soon: &NextTwoHours) {
    const LINES: usize = 2;
    let (columns, look) = (stack.grid.columns, stack.colours.usual);
    let rates = &soon.millimetres_per_hour_by_quarter;
    let most = soon.rate_that_fills_the_height();
    let height = |flap: usize| {
        let rate = rates[flap * rates.len() / columns];
        if rate > 0.0 { (rate / most * (2 * LINES) as f32).ceil() as usize } else { 0 }
    };
    let line =
        |line| -> Line { (0..columns).map(|flap| Some(lit_from_below(height(flap), line, LINES, look))).collect() };
    stack.lines((0..LINES).map(line));
    let names = stack.bare_lines(1).start;
    let count = NextTwoHours::HALF_HOURS.len();
    for (i, name) in NextTwoHours::HALF_HOURS.into_iter().enumerate() {
        stack.paint(name, columns * i / count..columns * (i + 1) / count, names, Side::Left);
    }
}
