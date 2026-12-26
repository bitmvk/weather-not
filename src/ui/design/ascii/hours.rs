use super::block::{Block, count};
use super::card;
use super::paper::{Column, Inks, Paper, Row};
use super::skies;
use crate::interpolation::{curve_past_hours, value_on_a_curve};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::slide::{self, Grip, PlaceOfAnHour, RoomForABubble, Screen};
use crate::ui::palette::Rgb;
use crate::ui::tide::Side;
use crate::units::{Celsius, Extent, UnixSeconds, compass};
use crate::weather::{HOUR, Hour};
use rune::{Cx, El, el};
use std::rc::Rc;

pub struct Hours {
    paper: Paper,
    columns: Columns,
    rows: Vec<RowOfAnHour>,
    names: Vec<(Column, String)>,
    line: Vec<Spot>,
    height_of_a_card: usize,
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
    feels_ends: Column,
    line: [Column; 2],
    rain_ends: Column,
    end: Column,
    unit_of_the_wind: &'static str,
}

const SPACE: usize = 1;
const FOR_THE_RAIN: usize = 4;

impl Columns {
    fn new(paper: &Paper, [name, temperature, wind]: [usize; 3], unit_of_the_wind: &'static str) -> Columns {
        const NARROWEST_LINE: usize = 4;
        const FEELS: usize = 5;
        let Paper { first, end, .. } = *paper;
        let sky = first + name + SPACE;
        let large = 2 * temperature.saturating_sub(1) + 1;
        let temperature_starts = sky + skies::WIDE + SPACE;
        let temperature_ends = temperature_starts + large;
        let feels_ends = temperature_ends + FEELS;
        let rain_ends = end.saturating_sub(wind.max(count(unit_of_the_wind)) + 2 * SPACE);
        let line = [feels_ends + SPACE, rain_ends.saturating_sub(FOR_THE_RAIN + SPACE)];
        if line[1] >= line[0] + NARROWEST_LINE {
            let is_stacked = false;
            return Columns { is_stacked, sky, temperature_ends, feels_ends, line, rain_ends, end, unit_of_the_wind };
        }
        let line_starts = (sky + skies::WIDE + SPACE).min(end - 2);
        let line_ends = end.saturating_sub(large + SPACE).max(line_starts + 1);
        Columns {
            is_stacked: true,
            sky,
            temperature_ends: end,
            feels_ends: end,
            line: [line_starts, line_ends],
            rain_ends: end,
            end,
            unit_of_the_wind,
        }
    }

    fn rows_of_an_hour(&self) -> usize {
        if self.is_stacked { 4 } else { 2 }
    }

    fn rows_of_the_names(&self) -> usize {
        if self.is_stacked { 0 } else { 1 }
    }
}

fn initials_of_the_compass(hour: &Hour) -> String {
    compass(hour.wind_from).split('-').filter_map(|part| part.chars().next()).flat_map(char::to_uppercase).collect()
}

impl Hours {
    fn new(paper: Paper, report: &Report, hours: &[Hour]) -> Hours {
        const LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY: Celsius = 6.0;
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
                wind_from: initials_of_the_compass(hour),
                suns: report.suns(hour.time, hour.time + HOUR).iter().map(|sun| report.words_of(sun)).collect(),
                hour: hour.clone(),
            })
            .collect();
        let widest = |words: fn(&RowOfAnHour) -> &str| rows.iter().map(|row| count(words(row))).max().unwrap_or(0);
        let temperature = widest(|row| &row.temperature).max(widest(|row| &row.feels));
        let widths = [widest(|row| &row.name), temperature, widest(|row| &row.wind)];
        let columns = Columns::new(&paper, widths, units.wind_unit());
        let mut top = columns.rows_of_the_names();
        for row in &mut rows {
            row.top = top;
            top += columns.rows_of_an_hour() + row.suns.len();
        }

        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
        let degrees = temps.length().max(LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY);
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
        let names = if columns.is_stacked {
            Vec::new()
        } else {
            let line_is = if to - from >= count("Likely range") { "Likely range" } else { "Range" };
            vec![
                (paper.first, "Time".to_owned()),
                (columns.sky, "Sky".to_owned()),
                (columns.temperature_ends - 1 - count("Temp"), "Temp".to_owned()),
                (columns.feels_ends - count("Feels"), "Feels".to_owned()),
                (from + (to - from - count(line_is).min(to - from)) / 2, line_is.to_owned()),
                (columns.rain_ends - FOR_THE_RAIN, falls.to_owned()),
                (columns.end - count(columns.unit_of_the_wind), columns.unit_of_the_wind.to_owned()),
            ]
        };
        let height_of_a_card = hours.iter().map(|hour| card::rows(&paper, report, hour)).max().unwrap_or(0);
        let height_of_a_card = height_of_a_card.next_multiple_of(columns.rows_of_an_hour());
        Hours { paper, columns, rows, names, line, height_of_a_card }
    }

    fn rows_on_the_page(&self) -> usize {
        self.line.len()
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
            block.say_up_to([c.feels_ends, 0], &row.feels, quiet);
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
        let line = self.line[row.top + if s.bubble.side_of_the_row == Side::Above { 0 } else { tall - 1 }].x;
        let card = card::card(&inverted, &report, &row.hour, line, s.bubble.side_of_the_row, self.height_of_a_card);
        let y_of_the_card = match s.bubble.side_of_the_row {
            Side::Above => self.paper.tall(row.top) - self.paper.tall(self.height_of_a_card),
            Side::Below => self.paper.tall(row.top + tall),
        };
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
        .child(card.view(album).absolute(0.0, y_of_the_card))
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
    let room = paper.tall(hours.height_of_a_card);
    let place = |row: &RowOfAnHour| {
        let y = paper.tall(row.top);
        let covers_no_title = y >= room;
        PlaceOfAnHour {
            time: row.time,
            y,
            room: RoomForABubble { above: covers_no_title.then_some(room), below: room },
        }
    };
    let grip =
        Grip { hours: hours.rows.iter().map(place).collect(), row: paper.tall(tall), marks: hours.clone(), screen };
    let open = grip.open_row(s);
    let mut all = Block::new(paper, hours.rows_on_the_page());
    for (column, name) in &hours.names {
        all.say([*column, 0], name, paper.inks.quiet);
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
                        assert!(c.temperature_ends + temperature <= c.feels_ends, "{what}");
                        assert!(
                            c.line[1] + FOR_THE_RAIN < c.rain_ends && c.rain_ends + count("km/h") < c.end,
                            "{what}"
                        );
                    }
                }
            }
        }
    }
}
