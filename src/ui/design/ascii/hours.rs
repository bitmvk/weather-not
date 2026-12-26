use super::block::{Block, count};
use super::card::{self, Card};
use super::paper::{Column, Inks, Paper, Row};
use super::skies;
use crate::interpolation::{curve_past_hours, value_on_a_curve};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::chart::LEAST_DEGREES_IN_THE_HOURS;
use crate::ui::design::slide::{self, Grip, PlaceOfAnHour, RoomForABubble, Screen, height_that_cuts_no_number};
use crate::ui::palette::Rgb;
use crate::ui::tide::Side;
use crate::units::{Extent, UnixSeconds, initials_of_the_compass};
use crate::weather::{HOUR, Hour};
use rune::{Cx, El, el};
use std::rc::Rc;

pub struct Hours {
    paper: Paper,
    columns: Columns,
    rows: Vec<RowOfAnHour>,
    names: Vec<([usize; 2], &'static str)>,
    line: Vec<Spot>,
    rows_of_the_tallest_card: usize,
}

struct RowOfAnHour {
    time: UnixSeconds,
    top: Row,
    hour: Hour,
    is_dark: bool,
    label: String,
    name: String,
    temperature: String,
    feels: String,
    rain: String,
    wind: String,
    wind_from: String,
    suns: Vec<String>,
}

#[derive(Clone, Copy)]
struct Spot {
    x: Column,
    slope: f32,
    likely: Option<[Column; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Columns {
    is_stacked: bool,
    sky: Column,
    temperature_ends: Column,
    line: [Column; 2],
    rain_ends: Column,
    end: Column,
    unit_of_the_wind: &'static str,
}

const SPACE: usize = 1;
const FOR_THE_RAIN: usize = 4;
const TEMPERATURE: &str = "Temp";

impl Columns {
    fn new(paper: &Paper, [name, temperature, wind]: [usize; 3], unit_of_the_wind: &'static str) -> Columns {
        const NARROWEST_LINE: usize = 6;
        let Paper { first, end, .. } = *paper;
        let sky = first + name + SPACE;
        let large = (2 * temperature.saturating_sub(1) + 1).max(TEMPERATURE.len() + 1);
        let temperature_starts = sky + skies::WIDE + SPACE;
        let temperature_ends = temperature_starts + large;
        let rain_ends = end.saturating_sub(wind.max(count(unit_of_the_wind)) + 2 * SPACE);
        let line = [temperature_ends + SPACE, rain_ends.saturating_sub(FOR_THE_RAIN + SPACE)];
        if line[1] >= line[0] + NARROWEST_LINE {
            let is_stacked = false;
            return Columns { is_stacked, sky, temperature_ends, line, rain_ends, end, unit_of_the_wind };
        }
        let line_starts = (sky + skies::WIDE + SPACE).min(end - 2);
        let line_ends = end.saturating_sub(large + SPACE).max(line_starts + 1);
        Columns {
            is_stacked: true,
            sky,
            temperature_ends: end,
            line: [line_starts, line_ends],
            rain_ends: end,
            end,
            unit_of_the_wind,
        }
    }

    fn across_a_card(&self, paper: &Paper, line: Column) -> [Column; 2] {
        const WIDEST: usize = 30;
        let end = self.end - card::SHADOW;
        if self.is_stacked {
            return [paper.first, end];
        }
        let from = self.temperature_ends;
        let wide = (end - from).min(WIDEST);
        let left = line.saturating_sub(wide / 2).clamp(from, end - wide);
        [left, left + wide]
    }

    fn rows_of_an_hour(&self) -> usize {
        if self.is_stacked { 4 } else { 2 }
    }

    fn rows_of_the_names(&self) -> usize {
        if self.is_stacked { 0 } else { 2 }
    }

    fn names(&self, first: Column, falls: &'static str) -> Vec<([usize; 2], &'static str)> {
        let [from, to] = self.line;
        let line_is = if to - from >= count("Likely range") { "Likely range" } else { "Range" };
        vec![
            ([first, 0], "Time"),
            ([first, 1], "Feels"),
            ([self.sky, 0], "Sky"),
            ([self.temperature_ends - 1 - TEMPERATURE.len(), 0], TEMPERATURE),
            ([from + (to - from - count(line_is)) / 2, 0], line_is),
            ([self.rain_ends - FOR_THE_RAIN, 0], falls),
            ([self.end - count(self.unit_of_the_wind), 0], self.unit_of_the_wind),
        ]
    }
}

impl Hours {
    fn new(paper: Paper, report: &Report, hours: &[Hour]) -> Hours {
        let units = report.units;
        let mut rows: Vec<RowOfAnHour> = hours
            .iter()
            .map(|hour| RowOfAnHour {
                time: hour.time,
                top: 0,
                is_dark: report.is_dark(hour),
                label: report.label_of(hour),
                name: report.name_of(hour),
                temperature: units.temp(hour.temp),
                feels: units.temp(hour.feels),
                rain: report.rain_of(hour, hours),
                wind: units.wind(hour.wind),
                wind_from: initials_of_the_compass(hour.wind_from),
                suns: report.suns(hour.time, hour.time + HOUR).iter().map(|sun| report.words_of(sun)).collect(),
                hour: hour.clone(),
            })
            .collect();
        let widest = |words: fn(&RowOfAnHour) -> &str| rows.iter().map(|row| count(words(row))).max().unwrap_or(0);
        let temperature = widest(|row| &row.temperature);
        let widths = [widest(|row| &row.name).max(widest(|row| &row.feels)), temperature, widest(|row| &row.wind)];
        let columns = Columns::new(&paper, widths, units.wind_unit());
        let mut top = columns.rows_of_the_names();
        for row in &mut rows {
            row.top = top;
            top += columns.rows_of_an_hour() + row.suns.len();
        }

        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
        let degrees = temps.length().max(LEAST_DEGREES_IN_THE_HOURS);
        let [from, to] = columns.line;
        let columns_of_a_degree = (to - from - 1) as f32 / degrees;
        let first_line_of = |row: &RowOfAnHour| row.top as f32;
        let curve_of = |value: fn(&Hour) -> f32| {
            let points: Vec<_> = rows.iter().map(|row| [first_line_of(row), value(&row.hour)]).collect();
            curve_past_hours(&points, columns.rows_of_an_hour() as f32)
        };
        let (temperatures, margins) = (curve_of(|hour| hour.temp), curve_of(|hour| hour.margin.unwrap_or(0.0)));
        let has_margins = hours.iter().any(|hour| hour.margin.is_some());
        let x = |row: f32| (value_on_a_curve(&temperatures, row) - temps.least) * columns_of_a_degree;
        let within = |x: f32| from + (x.round().max(0.0) as usize).min(to - from - 1);
        let line = (0..top)
            .map(|row| {
                let row = row as f32;
                let (here, margin) = (x(row), value_on_a_curve(&margins, row) * columns_of_a_degree);
                let likely = has_margins.then(|| [within(here - margin), within(here + margin)]);
                Spot { x: within(here), slope: x(row + 0.5) - x(row - 0.5), likely }
            })
            .collect();

        let falls = report.what_falls_in(hours).unwrap_or_default();
        let names = if columns.is_stacked { Vec::new() } else { columns.names(paper.first, falls) };
        let across = columns.across_a_card(&paper, columns.line[0]);
        let rows_of_the_tallest_card = hours.iter().map(|hour| card::rows(report, hour, across)).max().unwrap_or(0);
        Hours { paper, columns, rows, names, line, rows_of_the_tallest_card }
    }

    fn rows_on_the_page(&self) -> usize {
        self.line.len()
    }

    fn rows_of_the_card_beside(&self, row: &RowOfAnHour, side: Side, least: usize) -> usize {
        const ROWS_OF_A_LARGE_NUMBER: usize = 2;
        if !self.columns.is_stacked {
            return least;
        }
        let from = if side == Side::Above { row.top } else { row.top + self.columns.rows_of_an_hour() };
        let numbers = self.rows.iter().map(|row| [row.top, row.top + ROWS_OF_A_LARGE_NUMBER].map(|row| row as f32));
        let least = (least + card::SHADOW) as f32;
        height_that_cuts_no_number(least, from as f32, side, numbers) as usize - card::SHADOW
    }

    fn card_of(&self, report: &Report, row: &RowOfAnHour, side: Side) -> Card {
        let tall = self.columns.rows_of_an_hour();
        let line = self.line[row.top + if side == Side::Above { 0 } else { tall - 1 }].x;
        let across = self.columns.across_a_card(&self.paper, line);
        let rows = self.rows_of_the_card_beside(row, side, card::rows(report, &row.hour, across));
        let top = match side {
            Side::Above => row.top.saturating_sub(rows + card::SHADOW),
            Side::Below => row.top + tall,
        };
        Card { across, top, rows, line, side }
    }

    fn block_of_an_hour(&self, i: usize, paper: Paper, mark_on_the_line: &str) -> Block {
        let Inks { black, quiet, blue, red, .. } = paper.inks;
        let (row, c) = (&self.rows[i], self.columns);
        let mut block = Block::new(paper, c.rows_of_an_hour());
        block.say([paper.first, 0], &row.name, black);
        block.draw_sky([c.sky, 0], row.hour.sky, row.is_dark);
        block.say_large_degrees_up_to([c.temperature_ends, 0], &row.temperature, black);
        let drops = "/".repeat((row.hour.wetness() * 5.0).round() as usize);
        if c.is_stacked {
            let wind = format!("{} {} {}", row.wind, c.unit_of_the_wind, row.wind_from);
            block.say([paper.first, 1], &row.rain, blue);
            block.say([paper.first, 2], format!("Feels {}", row.feels), black);
            block.draw([c.end.saturating_sub(drops.len()), 2], &drops, blue);
            block.say([paper.first, 3], wind, quiet);
        } else {
            let rain_starts = c.rain_ends - FOR_THE_RAIN;
            block.say([paper.first, 1], &row.feels, quiet);
            block.say_up_to([c.rain_ends, 0], &row.rain, blue);
            block.draw([rain_starts, 1], &drops, blue);
            block.say_up_to([c.end, 0], &row.wind, black);
            block.say_up_to([c.end, 1], &row.wind_from, quiet);
        }
        let rows_of_the_line = if c.is_stacked { 2 } else { c.rows_of_an_hour() };
        for line in 0..rows_of_the_line {
            let Spot { x, slope, likely } = self.line[row.top + line];
            for edge in likely.into_iter().flatten().filter(|&edge| edge != x) {
                block.draw([edge, line], ":", quiet);
            }
            let sign = match slope {
                _ if line == 0 => mark_on_the_line,
                s if s.abs() < 0.28 => "|",
                s if s > 0.0 => "\\",
                _ => "/",
            };
            block.draw([x, line], sign, red);
        }
        block
    }

    fn sun(&self, block: &mut Block, row: Row, words: &str) {
        const SUN: &str = " \\_|_/ ";
        let Paper { inks, first, end, .. } = self.paper;
        block.draw([first, row], &"~".repeat(end - first), inks.red);
        let after = first + 2 + count(words) + 2;
        block.draw([first + 2, row], &" ".repeat(after - first - 2), inks.red);
        block.say([first + 3, row], words, inks.red);
        if after + SUN.len() + 2 <= end {
            block.draw([end - SUN.len() - 2, row], SUN, inks.orange);
        }
    }

    fn picked(&self, s: &State) -> El {
        const HELD: &str = "O";
        let (Some(report), Some(i)) = (s.report(), self.rows.iter().position(|row| Some(row.time) == s.hour)) else {
            return el();
        };
        let (row, album) = (&self.rows[i], &s.ascii.album);
        let inverted = self.paper.with_inks(self.paper.inks.inverted());
        let tall = self.columns.rows_of_an_hour();
        let hour = self.block_of_an_hour(i, inverted, HELD).print(album, "picked hour");
        let card = self.card_of(&report, row, s.bubble.side_of_the_row);
        let ground: Rgb = inverted.inks.paper;
        let [x, wide] = [self.paper.x(self.paper.first), self.paper.wide(self.paper.inside())];
        let highlight = el().absolute(x, 0.0).size(wide, self.paper.tall(tall)).fill(ground.into());
        el().child(
            el().absolute(0.0, self.paper.tall(row.top))
                .size(self.paper.width, self.paper.tall(tall))
                .inert()
                .child(highlight)
                .child(hour.absolute(0.0, 0.0)),
        )
        .child(card.view(&self.paper, album, &report, &row.hour))
    }
}

impl slide::Marks for Rc<Hours> {
    fn x_of_the_line(&self, y: f32) -> f32 {
        let row = ((y / self.paper.tall(1)) as usize).min(self.line.len() - 1);
        self.paper.x(self.line[row].x) + self.paper.wide(1) / 2.0
    }

    fn settle(&self, _: &State, _: f32) {}

    fn grab(&self, _: &mut State, _: f32, _: bool) {}

    fn follow(&self, _: &State, _: f32) {}
}

pub struct List {
    pub view: El,
    pub rows: usize,
    pub picked_hour_that_reaches_past_the_hours: El,
}

pub fn list(s: &State, paper: Paper, report: &Report, hours: &[Hour], screen: Screen) -> List {
    let hours = Rc::new(Hours::new(paper, report, hours));
    let tall = hours.columns.rows_of_an_hour();
    let place = |row: &RowOfAnHour| {
        let y = paper.tall(row.top);
        let [above, below] = [Side::Above, Side::Below].map(|side| {
            let rows = hours.rows_of_the_card_beside(row, side, hours.rows_of_the_tallest_card);
            paper.tall(rows + card::SHADOW)
        });
        let covers_no_title = y - paper.tall(hours.columns.rows_of_the_names()) >= above;
        PlaceOfAnHour { time: row.time, y, room: RoomForABubble { above: covers_no_title.then_some(above), below } }
    };
    let grip =
        Grip { hours: hours.rows.iter().map(place).collect(), row: paper.tall(tall), marks: hours.clone(), screen };
    let open = grip.open_row(s);
    let mut all = Block::new(paper, hours.rows_on_the_page());
    for (at, name) in &hours.names {
        all.say(*at, *name, paper.inks.quiet);
    }
    let mut rows = Vec::with_capacity(hours.rows.len());
    for (i, row) in hours.rows.iter().enumerate() {
        const HOUR_ON_THE_LINE: &str = "*";
        let block = hours.block_of_an_hour(i, paper, HOUR_ON_THE_LINE);
        all.signs.put_sheet(row.top, &block.signs);
        for (k, words) in row.suns.iter().enumerate() {
            hours.sun(&mut all, row.top + tall + k, words);
        }
        let [from, to] = hours.columns.line.map(|column| paper.x(column));
        rows.push(
            grip.row_that_opens_its_hour(i, row.label.clone(), open == Some(i))
                .absolute(0.0, paper.tall(row.top))
                .size(paper.width, paper.tall(tall))
                .children(block.words)
                .child(grip.handle(i, "handle", [from, to]))
                .child(grip.thread(i, open.is_some())),
        );
    }
    let count_of_rows = all.rows();
    let view = all.print(&s.ascii.album, screen.key).key("strip").children(rows);
    let picked = open.is_some().then(|| {
        s.bubble
            .details
            .view("details", move |s: &State, _: &mut Cx<State>| hours.picked(s))
            .absolute(0.0, 0.0)
            .size(paper.width, paper.tall(count_of_rows))
    });
    List {
        view: grip.watch_where_the_hours_are(view),
        rows: count_of_rows,
        picked_hour_that_reaches_past_the_hours: el().key("marks").absolute(0.0, 0.0).children(picked),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::design::ascii::paper::tests::paper;

    #[test]
    fn the_columns_of_an_hour_never_run_into_each_other() {
        for width in (200..=900).step_by(7) {
            for times in [0.85, 1.0, 1.3, 2.0] {
                for temperature in [2, 3, 4] {
                    let paper = paper(width as f32, times);
                    let c = Columns::new(&paper, [5, temperature, 3], "km/h");
                    let what = format!("{width} at {times}: {c:?}");
                    assert!(c.line[0] < c.line[1] && c.line[1] <= paper.end, "{what}");
                    if !c.is_stacked {
                        let temperature_starts = c.temperature_ends + 1 - 2 * temperature;
                        assert!(c.sky + skies::WIDE <= temperature_starts, "{what}");
                        assert!(
                            c.line[1] + FOR_THE_RAIN < c.rain_ends && c.rain_ends + count("km/h") < c.end,
                            "{what}"
                        );
                        let mut names = c.names(paper.first, "Rain");
                        names.sort_by_key(|&([column, row], _)| [row, column]);
                        for pair in names.windows(2) {
                            let [([from, row], name), ([next, row_of_the_next], _)] = pair else { panic!("two names") };
                            assert!(row != row_of_the_next || from + count(name) < *next, "{what}: {name}");
                        }
                    }
                }
            }
        }
    }
}
