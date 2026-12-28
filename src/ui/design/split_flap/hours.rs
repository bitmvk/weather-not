use super::board::{Board, Turning};
use super::face::{
    Bar, DARK, Line, Look, Side as Edge, blank, count_of_flaps, fit_on_a_line, line_saying, line_with_a_value,
    line_with_both, lines_saying,
};
use super::grid::{Grid, Stack};
use super::pace::TURNING;
use super::signs::Signs;
use super::table::{Column, RANK_OF_A_CHOSEN_FACT, Table, WhatDoesNotFit};
use crate::report::Report;
use crate::shown::Fact;
use crate::ui::app::State;
use crate::ui::design::button_that_closes_the_details_and_reads_them_aloud;
use crate::ui::design::chart::LEAST_DEGREES_IN_THE_HOURS;
use crate::ui::design::slide::{self, Grip, PlaceOfAnHour, RoomForABubble, Screen};
use crate::ui::tide::Side;
use crate::units::{Celsius, Extent};
use crate::weather::{HOUR, Hour};
use rune::{Cx, El, el};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

const SIDE_THAT_COMES_FIRST: Side = Side::Below;

pub fn table<'a>(
    report: &Report,
    hours: &'a [Hour],
    chosen_fact: Option<Column<'a>>,
    wide: usize,
    what_does_not_fit: WhatDoesNotFit,
) -> Table<'a> {
    let units = report.units;
    let words = |say: &dyn Fn(&Hour) -> String| hours.iter().map(say).collect::<Vec<_>>();
    let temperatures = temperatures_of(hours);
    let bars = move |row: usize, wide: usize| {
        let hour = &hours[row];
        let here = flap_of(hour.temp, temperatures, wide);
        let margin = flaps_for(hour.margin.unwrap_or(0.0), temperatures, wide).round() as usize;
        let bar = |flap: usize| match flap.abs_diff(here) {
            0 => Bar::Signal,
            away if away <= margin => Bar::Likely,
            _ => Bar::Unlit,
        };
        (0..wide).map(bar).collect()
    };
    const RANK_OF_THE_LIKELY_RANGE: usize = RANK_OF_A_CHOSEN_FACT + 1;
    const RANK_OF_THE_FIRST_FACT: usize = RANK_OF_THE_LIKELY_RANGE + 1;
    const PLACE_BESIDE_THE_TEMPERATURE: usize = 2;
    let mut columns = vec![
        Column::of_words("Time", 0, words(&|hour| report.name_of(hour)))
            .or_in_short(words(&|hour| hour_alone(&report.name_of(hour))))
            .written_from_the_left()
            .needed(),
        Column::of_words("Temp", 1, words(&|hour| units.temp(hour.temp))).needed(),
        Column::of_bars("Likely range", RANK_OF_THE_LIKELY_RANGE, Box::new(bars)),
    ];
    for (i, fact) in report.columns(hours).into_iter().enumerate() {
        let is_beside_the_temperature = fact.fact.sits_beside_the_temperature();
        if chosen_fact.is_some() && !is_beside_the_temperature {
            continue;
        }
        let with_their_name = (0..hours.len()).map(|row| fact.value_that_needs_no_head(row)).collect();
        let is_rain = matches!(fact.fact, Fact::ChanceOfRain | Fact::AmountOfRain);
        let place = if is_beside_the_temperature { PLACE_BESIDE_THE_TEMPERATURE } else { columns.len() };
        let column =
            Column::of_words(fact.head, RANK_OF_THE_FIRST_FACT + i, fact.values).that_can_stand_below(with_their_name);
        let column = if is_rain { column } else { column.quietly() };
        columns.insert(place, column);
    }
    columns.extend(chosen_fact);
    Table::new(columns, wide, what_does_not_fit)
}

pub fn without_minutes_or_spaces(name: &str) -> String {
    let (hour, rest) = name.split_once(':').unwrap_or((name, ""));
    let half_of_the_day = rest.chars().filter(|letter| letter.is_alphabetic());
    hour.chars().filter(|letter| !letter.is_whitespace()).chain(half_of_the_day).collect()
}

fn hour_alone(name: &str) -> String {
    name.split([':', ' ']).next().unwrap_or_default().to_owned()
}

fn temperatures_of(hours: &[Hour]) -> Extent {
    let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
    let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
    let missing = (LEAST_DEGREES_IN_THE_HOURS - temps.length()).max(0.0) / 2.0;
    Extent { least: temps.least - missing, most: temps.most + missing }
}

pub fn flap_of(celsius: Celsius, all: Extent, count: usize) -> usize {
    flaps_for(celsius - all.least, all, count).round().clamp(0.0, count.saturating_sub(1) as f32) as usize
}

fn flaps_for(degrees: Celsius, all: Extent, count: usize) -> f32 {
    degrees / all.length().max(1.0) * count.saturating_sub(1) as f32
}

struct NameAndValue {
    name: &'static str,
    name_in_short: &'static str,
    value: String,
}

impl NameAndValue {
    fn fits(&self, columns: usize) -> bool {
        [self.name, self.name_in_short].into_iter().any(|name| fit_on_a_line(name, &self.value, columns))
    }

    fn line(&self, columns: usize) -> Line {
        let name = if fit_on_a_line(self.name, &self.value, columns) { self.name } else { self.name_in_short };
        line_with_a_value(name, &self.value, columns, Look::OF_A_DETAIL)
    }
}

fn facts_of(report: &Report, hour: &Hour) -> Vec<NameAndValue> {
    let likely = report.likely_from_and_to(hour).map(|[least, most]| {
        let is_below_zero = !least.starts_with(|sign: char| sign.is_ascii_digit());
        let margin = report.units.margin(hour.margin.unwrap_or(0.0));
        let value = if is_below_zero { margin } else { format!("{}\u{2013}{most}", least.trim_end_matches('°')) };
        NameAndValue { name: "Likely", name_in_short: "Range", value }
    });
    let facts = report.facts_of(hour).into_iter();
    let facts =
        facts.map(|fact| NameAndValue { name: fact.name, name_in_short: fact.name_in_short, value: fact.value });
    facts.chain(likely).collect()
}

fn details_of(report: &Report, hour: &Hour, columns: usize) -> Vec<Line> {
    let look = Look::OF_A_DETAIL;
    let (sky, amount) = report.sky_and_amount(hour);
    let mut lines = match amount {
        Some(amount) if fit_on_a_line(sky, &amount, columns) => vec![line_with_both(sky, &amount, columns, look)],
        Some(amount) => {
            [lines_saying(sky, columns, look), vec![line_saying(&amount, columns, Edge::Right, look)]].concat()
        }
        None => lines_saying(sky, columns, look),
    };
    lines.extend(lines_of_facts(facts_of(report, hour), columns));
    lines
}

fn lines_of_facts(facts: Vec<NameAndValue>, columns: usize) -> Vec<Line> {
    const FEWEST_COLUMNS_FOR_TWO: usize = 26;
    const BETWEEN_TWO: usize = 2;
    let wide = if columns < FEWEST_COLUMNS_FOR_TWO { columns } else { (columns - BETWEEN_TWO) / 2 };
    let has_room_for_two = wide < columns;
    let mut lines = Vec::new();
    let mut facts = facts.into_iter().peekable();
    while let Some(fact) = facts.next() {
        if !(has_room_for_two && fact.fits(wide)) {
            lines.push(fact.line(columns));
            continue;
        }
        let mut line = blank(columns, Look::OF_A_DETAIL.ground);
        line[..wide].copy_from_slice(&fact.line(wide));
        if let Some(beside_it) = facts.next_if(|next| next.fits(wide)) {
            line[columns - wide..].copy_from_slice(&beside_it.line(wide));
        }
        lines.push(line);
    }
    lines
}

struct RowOfAnHour {
    hour: Hour,
    label: String,
    lines: Range<usize>,
    when_picked: Vec<Line>,
}

struct RowOfTheSun {
    words: String,
    lines: Range<usize>,
}

fn lines_of_a_sun(words: &str, columns: usize) -> Vec<Line> {
    let has_room = count_of_flaps(words) <= columns;
    let (name, time) = words.split_once(' ').filter(|_| !has_room).unwrap_or((words, ""));
    let lines = [name, time].into_iter().filter(|words| !words.is_empty());
    lines.map(|words| line_saying(words, columns, Edge::Left, Look::ADVICE)).collect()
}

struct Hours {
    grid: Grid,
    rows: Vec<RowOfAnHour>,
    suns: Vec<RowOfTheSun>,
    lines: Vec<Line>,
    lines_of_details: usize,
    temperatures: Extent,
    bars: Range<usize>,
}

impl Hours {
    fn new(grid: Grid, report: &Report, hours: &[Hour], table: &Table) -> Hours {
        let mut lines = Vec::new();
        let mut rows = Vec::with_capacity(hours.len());
        let mut suns = Vec::new();
        for (i, hour) in hours.iter().enumerate() {
            let from = lines.len();
            lines.extend(table.row(i, Look::USUAL));
            rows.push(RowOfAnHour {
                hour: hour.clone(),
                label: report.label_of(hour),
                lines: from..lines.len(),
                when_picked: table.row(i, Look::PICKED),
            });
            for sun in report.suns(hour.time, hour.time + HOUR) {
                let words = report.words_of(&sun);
                let from = lines.len();
                lines.extend(lines_of_a_sun(&words, grid.columns));
                suns.push(RowOfTheSun { words, lines: from..lines.len() });
            }
        }
        let details = hours.iter().map(|hour| details_of(report, hour, grid.columns).len());
        let lines_of_details = details.max().unwrap_or(0);
        let temperatures = temperatures_of(hours);
        Hours { grid, rows, suns, lines, lines_of_details, temperatures, bars: table.bars().unwrap_or(0..grid.columns) }
    }

    fn with_room_for_the_details(mut self) -> Hours {
        let have_no_room_above = self.rows.iter().filter(|row| row.lines.start < self.lines_of_details);
        let least = have_no_room_above.map(|row| row.lines.end + self.lines_of_details).max().unwrap_or(0);
        let least = least.max(self.lines.len());
        self.lines.resize(least, blank(self.grid.columns, DARK));
        self
    }

    fn lines_beside(&self, row: usize, side: Side) -> Option<Range<usize>> {
        let hour = &self.rows[row].lines;
        let wanted = self.lines_of_details;
        match side {
            Side::Above => Some(self.start_of_the_hour_at(hour.start.checked_sub(wanted)?)..hour.start),
            Side::Below => {
                let to = hour.end + wanted;
                (to <= self.lines.len()).then(|| hour.end..self.end_of_the_hour_before(to))
            }
        }
    }

    fn hour_cut_at(&self, line: usize) -> Option<&Range<usize>> {
        self.rows.iter().map(|row| &row.lines).find(|lines| lines.start < line && line < lines.end)
    }

    fn start_of_the_hour_at(&self, line: usize) -> usize {
        self.hour_cut_at(line).map_or(line, |hour| hour.start)
    }

    fn end_of_the_hour_before(&self, line: usize) -> usize {
        self.hour_cut_at(line).map_or(line, |hour| hour.end)
    }

    fn lines_of_the_details(&self, row: usize, side: Side) -> Range<usize> {
        let other = if side == Side::Above { Side::Below } else { Side::Above };
        let beside = self.lines_beside(row, side).or_else(|| self.lines_beside(row, other));
        beside.expect("the table has room for the details on one side of any hour")
    }

    fn place_of(&self, row: usize) -> PlaceOfAnHour {
        let there_is_no_room = f32::INFINITY;
        let tall = |side| self.lines_beside(row, side).map(|lines| self.grid.tall(lines.len()));
        PlaceOfAnHour {
            time: self.rows[row].hour.time,
            y: self.grid.tall(self.rows[row].lines.start),
            room: RoomForABubble { above: tall(Side::Above), below: tall(Side::Below).unwrap_or(there_is_no_room) },
        }
    }

    fn lines_with(&self, report: &Report, open: Option<(usize, Range<usize>)>) -> Vec<Line> {
        let mut lines = self.lines.clone();
        if let Some((row, place_of_the_details)) = open {
            let RowOfAnHour { hour, lines: place, when_picked, .. } = &self.rows[row];
            lines[place.clone()].clone_from_slice(when_picked);
            let mut details = details_of(report, hour, self.grid.columns);
            details.resize(place_of_the_details.len(), blank(self.grid.columns, Look::OF_A_DETAIL.ground));
            lines[place_of_the_details].clone_from_slice(&details);
        }
        lines
    }

    fn view(&self, s: &State, shown: &RefCell<BoardOfHours>, may_open: bool, changing: Turning) -> El {
        let report = s.report();
        let is_open = |row: &RowOfAnHour| may_open && Some(row.hour.time) == s.hour;
        let open = self.rows.iter().position(is_open).filter(|_| report.is_some());
        let open = open.map(|row| (row, self.lines_of_the_details(row, s.bubble.side_or(SIDE_THAT_COMES_FIRST))));
        let lines = report.as_ref().map_or_else(|| self.lines.clone(), |report| self.lines_with(report, open.clone()));
        let flaps = shown.borrow_mut().show(&s.designs.split_flap.signs, self, &lines, changing);
        let button = report.zip(open).map(|(report, (row, lines))| {
            let button =
                button_that_closes_the_details_and_reads_them_aloud(&report, &self.rows[row].hour).key("bubble");
            self.grid.place(button, 0..self.grid.columns, lines)
        });
        el().child(flaps.absolute(self.grid.left, 0.0)).children(button)
    }
}

#[derive(Default)]
pub struct BoardOfHours {
    pub board: Board,
    when_closed: Vec<Line>,
}

impl BoardOfHours {
    fn show(&mut self, signs: &RefCell<Signs>, hours: &Hours, lines: &[Line], changing: Turning) -> El {
        let the_hours_are_the_same = self.when_closed == hours.lines;
        if !the_hours_are_the_same {
            self.when_closed.clone_from(&hours.lines);
        }
        let turning = if the_hours_are_the_same { changing.map(|_| &TURNING) } else { changing };
        self.board.show(signs, lines, hours.grid.flap, turning)
    }
}

impl slide::Marks for Rc<Hours> {
    fn x_of_the_line(&self, y: f32) -> f32 {
        let line = (y / self.grid.flap.tall()) as usize;
        let row = self.rows.iter().rposition(|row| row.lines.start <= line).unwrap_or(0);
        let flap = self.bars.start + flap_of(self.rows[row].hour.temp, self.temperatures, self.bars.len());
        self.grid.left + (flap as f32 + 0.5) * self.grid.flap.wide()
    }

    fn side_that_comes_first(&self) -> Side {
        SIDE_THAT_COMES_FIRST
    }

    fn settle(&self, _: &State, _: f32) {}

    fn grab(&self, _: &mut State, _: f32, _: bool) {}

    fn follow(&self, _: &State, _: f32) {}
}

pub fn list(
    s: &State,
    stack: &mut Stack,
    report: &Report,
    hours: &[Hour],
    screen: Screen,
    shown: fn(&State) -> &RefCell<BoardOfHours>,
    changing: Turning,
) {
    let grid = stack.grid;
    let table = table(report, hours, None, grid.columns, WhatDoesNotFit::GoesBelow);
    table.paint_the_names(stack);
    let hours = Rc::new(Hours::new(grid, report, hours, &table).with_room_for_the_details());
    let grip = Grip {
        hours: (0..hours.rows.len()).map(|row| hours.place_of(row)).collect(),
        row: grid.tall(table.lines_of_a_row()),
        marks: hours.clone(),
        screen,
    };
    let open = grip.open_row(s);
    let [from, to] = [hours.bars.start, hours.bars.end].map(|flap| grid.left + flap as f32 * grid.flap.wide());
    let presses = hours.rows.iter().enumerate().map(|(i, row)| {
        grip.row_that_opens_its_hour(i, row.label.clone(), open == Some(i))
            .absolute(0.0, grid.tall(row.lines.start))
            .size(grid.width, grip.row)
            .child(grip.handle(i, "handle", [from, to]))
            .child(grip.thread(i, open.is_some()))
    });
    let suns = hours
        .suns
        .iter()
        .map(|RowOfTheSun { words, lines }| grid.place(el().label(words.clone()), 0..grid.columns, lines.clone()));
    let strip = el().key("strip").children(presses).children(suns);
    let lines = stack.bare_lines(hours.lines.len());
    stack.across_the_page(grip.watch_where_the_hours_are(strip), lines.clone());
    let view = move |s: &State| hours.view(s, shown(s), !screen.is_covered, changing);
    let flaps = if screen.is_covered {
        view(s)
    } else {
        s.bubble.details.view("details", move |s: &State, _: &mut Cx<State>| view(s))
    };
    stack.across_the_page(
        el().key("marks").child(flaps.absolute(0.0, 0.0).size(grid.width, grid.tall(lines.len()))),
        lines,
    );
}

pub fn example(stack: &mut Stack, report: &Report, hours: &[Hour]) {
    let table = table(report, hours, None, stack.grid.columns, WhatDoesNotFit::GoesBelow);
    table.paint_the_names(stack);
    stack.lines(Hours::new(stack.grid, report, hours, &table).lines);
}

#[cfg(test)]
mod tests {
    use super::super::face::words_on;
    use super::*;

    fn said(facts: &[(&'static str, &'static str, &str)], columns: usize) -> Vec<String> {
        let facts = facts.iter().map(|&(name, name_in_short, value)| NameAndValue {
            name,
            name_in_short,
            value: value.to_owned(),
        });
        lines_of_facts(facts.collect(), columns).iter().map(|line| words_on(line)).collect()
    }

    #[test]
    fn a_time_of_the_sun_is_never_cut() {
        let said = |words, columns| -> Vec<String> {
            lines_of_a_sun(words, columns).iter().map(|line| words_on(line)).collect()
        };
        assert_eq!(said("Sunrise 6:14 AM", 28), ["SUNRISE 6:14 AM"]);
        assert_eq!(said("Sunrise 6:14 AM", 14), ["SUNRISE", "6:14 AM"]);
    }

    #[test]
    fn facts_stand_in_pairs_and_one_that_is_too_long_has_a_line_of_its_own() {
        let facts = [("Gusts", "gusts", "44"), ("Visibility", "sight", "10 miles"), ("Dew point", "dew", "−12°")];
        assert_eq!(said(&facts, 28), ["GUSTS      44", "VISIBILITY          10 MILES", "DEW      −12°"]);
        assert_eq!(said(&facts[..1], 14), ["GUSTS       44"]);
    }
}
