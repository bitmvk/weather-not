use super::board::{Board, Turning};
use super::face::{
    Bar, DARK, Line, Look, Side as Edge, blank, count_of_flaps, line_saying, line_with_a_value, lines_saying,
    side_by_side,
};
use super::grid::{Grid, Stack};
use super::pace::SLIDING;
use super::signs::Signs;
use super::table::{Column, Table, WhatDoesNotFit};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::chart::LEAST_DEGREES_IN_THE_HOURS;
use crate::ui::design::slide::{self, Grip, PlaceOfAnHour, RoomForABubble, Screen};
use crate::ui::design::{button_that_closes_the_details, details_read_aloud};
use crate::ui::tide::Side;
use crate::units::{Celsius, Extent};
use crate::weather::{HOUR, Hour};
use rune::{Cx, El, el};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

pub fn table<'a>(report: &Report, hours: &'a [Hour], wide: usize, what_does_not_fit: WhatDoesNotFit) -> Table<'a> {
    let units = report.units;
    let words = |say: &dyn Fn(&Hour) -> String| hours.iter().map(say).collect::<Vec<_>>();
    let temperatures = temperatures_of(hours);
    let bars = move |row: usize, wide: usize| {
        let hour = &hours[row];
        let margin = hour.margin.unwrap_or(0.0);
        let [least, here, most] =
            [hour.temp - margin, hour.temp, hour.temp + margin].map(|temp| flap_of(temp, temperatures, wide));
        let bar = |flap| match flap {
            flap if flap == here => Bar::Signal,
            flap if (least..=most).contains(&flap) => Bar::Likely,
            _ => Bar::Unlit,
        };
        (0..wide).map(bar).collect()
    };
    let falls = report.what_falls_in(hours).unwrap_or("Rain");
    let columns = vec![
        Column::of_words("Time", 0, words(&|hour| report.name_of(hour))).written_from_the_left(),
        Column::of_words("Temp", 1, words(&|hour| units.temp(hour.temp))),
        Column::of_words("Feels", 5, words(&|hour| units.temp(hour.feels))).quietly(),
        Column::of_bars("Likely range", 2, Box::new(bars)),
        Column::of_words(falls, 3, words(&|hour| report.rain_of(hour, hours))),
        Column::of_words(units.wind_unit(), 4, words(&|hour| units.wind(hour.wind))).quietly(),
    ];
    Table::new(columns, wide, what_does_not_fit)
}

fn temperatures_of(hours: &[Hour]) -> Extent {
    let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
    let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
    let missing = (LEAST_DEGREES_IN_THE_HOURS - temps.length()).max(0.0) / 2.0;
    Extent { least: temps.least - missing, most: temps.most + missing }
}

pub fn flap_of(celsius: Celsius, all: Extent, count: usize) -> usize {
    let last = count.saturating_sub(1) as f32;
    let share = (celsius - all.least) / all.length().max(1.0);
    (share * last).round().clamp(0.0, last) as usize
}

struct Fact {
    name: &'static str,
    name_in_short: &'static str,
    value: String,
}

impl Fact {
    fn line(&self, columns: usize) -> Line {
        let has_room_for = |name: &str| count_of_flaps(name) + 1 + count_of_flaps(&self.value) <= columns;
        let name = if has_room_for(self.name) { self.name } else { self.name_in_short };
        line_with_a_value(name, &self.value, columns, Look::OF_A_DETAIL)
    }
}

fn facts_of(report: &Report, hour: &Hour) -> Vec<Fact> {
    let likely = report.likely_from_and_to(hour).map(|[least, most]| {
        let is_below_zero = !least.starts_with(|sign: char| sign.is_ascii_digit());
        let margin = report.units.margin(hour.margin.unwrap_or(0.0));
        let value = if is_below_zero { margin } else { format!("{}\u{2013}{most}", least.trim_end_matches('°')) };
        Fact { name: "Likely", name_in_short: "Range", value }
    });
    let facts = report.facts_of(hour).into_iter();
    let facts = facts.map(|fact| Fact { name: fact.name, name_in_short: fact.name_in_short, value: fact.value });
    facts.chain(likely).collect()
}

fn details_of(report: &Report, hour: &Hour, columns: usize) -> Vec<Line> {
    const FEWEST_COLUMNS_FOR_TWO_FACTS: usize = 26;
    const BETWEEN_TWO_FACTS: usize = 2;
    let look = Look::OF_A_DETAIL;
    let (sky, amount) = report.sky_and_amount(hour);
    let mut lines = match amount {
        Some(amount) if count_of_flaps(sky) + 1 + count_of_flaps(&amount) <= columns => {
            let wide = count_of_flaps(&amount);
            side_by_side([
                vec![line_saying(sky, columns - wide, Edge::Left, look)],
                vec![line_saying(&amount, wide, Edge::Right, look)],
            ])
        }
        Some(amount) => {
            [lines_saying(sky, columns, look), vec![line_saying(&amount, columns, Edge::Right, look)]].concat()
        }
        None => lines_saying(sky, columns, look),
    };
    let facts = facts_of(report, hour);
    if columns < FEWEST_COLUMNS_FOR_TWO_FACTS {
        lines.extend(facts.iter().map(|fact| fact.line(columns)));
        return lines;
    }
    let wide = (columns - BETWEEN_TWO_FACTS) / 2;
    lines.extend(facts.chunks(2).map(|pair| {
        let mut line = blank(columns, look.ground);
        line[..wide].copy_from_slice(&pair[0].line(wide));
        if let Some(second) = pair.get(1) {
            line[columns - wide..].copy_from_slice(&second.line(wide));
        }
        line
    }));
    lines
}

struct RowOfAnHour {
    hour: Hour,
    label: String,
    lines: Range<usize>,
    when_picked: Vec<Line>,
}

struct Hours {
    grid: Grid,
    rows: Vec<RowOfAnHour>,
    lines: Vec<Line>,
    lines_of_details: usize,
    temperatures: Extent,
    bars: Range<usize>,
}

impl Hours {
    fn new(grid: Grid, report: &Report, hours: &[Hour], table: &Table) -> Hours {
        let mut lines = Vec::new();
        let mut rows = Vec::with_capacity(hours.len());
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
                lines.push(line_saying(&report.words_of(&sun), grid.columns, Edge::Left, Look::ADVICE));
            }
        }
        let details = hours.iter().map(|hour| details_of(report, hour, grid.columns).len());
        let lines_of_details = details.max().unwrap_or(0);
        let enough_for_the_details_on_one_side_of_any_hour = 2 * lines_of_details + table.lines_of_a_row() - 1;
        let least = enough_for_the_details_on_one_side_of_any_hour.max(lines.len());
        lines.resize(least, blank(grid.columns, DARK));
        let temperatures = temperatures_of(hours);
        Hours { grid, rows, lines, lines_of_details, temperatures, bars: table.bars().unwrap_or(0..grid.columns) }
    }

    fn lines_beside(&self, row: usize, side: Side) -> Option<Range<usize>> {
        let hour = &self.rows[row].lines;
        let wanted = self.lines_of_details;
        match side {
            Side::Above => Some(hour.start.checked_sub(wanted)?..hour.start),
            Side::Below => Some(hour.end..hour.end + wanted).filter(|lines| lines.end <= self.lines.len()),
        }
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
            details.resize(self.lines_of_details, blank(self.grid.columns, Look::OF_A_DETAIL.ground));
            lines[place_of_the_details].clone_from_slice(&details);
        }
        lines
    }

    fn view(&self, s: &State, shown: &RefCell<BoardOfHours>, may_open: bool, changing: Turning) -> El {
        let report = s.report();
        let is_open = |row: &RowOfAnHour| may_open && Some(row.hour.time) == s.hour;
        let open = self.rows.iter().position(is_open).filter(|_| report.is_some());
        let open = open.map(|row| (row, self.lines_of_the_details(row, s.bubble.side_of_the_row)));
        let lines = report.as_ref().map_or_else(|| self.lines.clone(), |report| self.lines_with(report, open.clone()));
        let flaps = shown.borrow_mut().show(&s.split_flap.signs, self, &lines, changing);
        let button = report.zip(open).map(|(report, (row, lines))| {
            let button =
                button_that_closes_the_details().key("bubble").child(details_read_aloud(&report, &self.rows[row].hour));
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
        let turning = if the_hours_are_the_same { changing.map(|_| &SLIDING) } else { changing };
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
        Side::Below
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
    let table = table(report, hours, grid.columns, WhatDoesNotFit::GoesBelow);
    table.paint_the_names(stack);
    let hours = Rc::new(Hours::new(grid, report, hours, &table));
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
    let strip = el().key("strip").children(presses);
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
