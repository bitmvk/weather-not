use super::card::{self, Card};
use super::pace::Pace;
use super::plate::{BETWEEN_PLATES, Ink, Letters, Plate, Row, Side as Edge, Tone, Words};
use super::stack::{FROM_THE_EDGE, Sizes, Stack};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::chart::LEAST_DEGREES_IN_THE_HOURS;
use crate::ui::design::slide::{self, Grip, PlaceOfAnHour, RoomForABubble, Screen, height_that_cuts_no_number};
use crate::ui::tide::Side;
use crate::units::{Celsius, Extent};
use crate::weather::{HOUR, Hour};
use rune::{Cx, El, el};
use std::rc::Rc;

pub struct Hours {
    sizes: Sizes,
    columns: Columns,
    rows: Vec<RowOfAnHour>,
    temperatures: Extent,
    top: f32,
    tallest_card: f32,
    falls: &'static str,
    unit_of_the_wind: &'static str,
}

struct RowOfAnHour {
    y: f32,
    hour: Hour,
    label: String,
    words: [String; 5],
    suns: Vec<String>,
}

const TALL_OF_A_SUN: f32 = 24.0;
const TIME: usize = 0;
const TEMPERATURE: usize = 1;
const FEELS: usize = 2;
const RAIN: usize = 3;
const WIND: usize = 4;

#[derive(Clone, Debug, PartialEq)]
struct Columns {
    is_stacked: bool,
    plates: [[f32; 2]; 5],
    strip: [f32; 2],
    tall: f32,
}

impl Columns {
    fn new(sizes: &Sizes, widest: [f32; 5]) -> Columns {
        const USUAL: [f32; 5] = [54.0, 44.0, 40.0, 46.0, 34.0];
        const TALL: f32 = 33.0;
        const BESIDE_THE_WORDS: f32 = 4.0;
        const BESIDE_THE_STRIP: f32 = 3.0;
        const NARROWEST_STRIP: f32 = 56.0;
        let least = |i: usize| (USUAL[i] * sizes.times.min(1.0)).max(widest[i] + 2.0 * BESIDE_THE_WORDS);
        let wide: [f32; 5] = std::array::from_fn(least);
        let (start, end) = (sizes.margin, sizes.margin + sizes.inner());
        let tall = TALL * sizes.times;
        let place = |from: f32, wide: f32| [from, wide];
        let time = place(start, wide[TIME]);
        let temperature = place(start + wide[TIME] + BETWEEN_PLATES, wide[TEMPERATURE]);
        let feels = place(temperature[0] + temperature[1] + BETWEEN_PLATES, wide[FEELS]);
        let wind = place(end - wide[WIND], wide[WIND]);
        let rain = place(wind[0] - BETWEEN_PLATES - wide[RAIN], wide[RAIN]);
        let strip = [feels[0] + feels[1] + BESIDE_THE_STRIP, rain[0] - BESIDE_THE_STRIP];
        if strip[1] - strip[0] >= NARROWEST_STRIP {
            return Columns { is_stacked: false, plates: [time, temperature, feels, rain, wind], strip, tall };
        }
        let strip =
            [temperature[0] + temperature[1] + BESIDE_THE_STRIP, end.max(temperature[0] + temperature[1] + 20.0)];
        let third = (sizes.inner() - 2.0 * BETWEEN_PLATES) / 3.0;
        let [feels, rain, wind] = [0.0, 1.0, 2.0].map(|i| [start + i * (third + BETWEEN_PLATES), third.max(1.0)]);
        Columns { is_stacked: true, plates: [time, temperature, feels, rain, wind], strip, tall }
    }

    fn across_a_card(&self, sizes: &Sizes) -> [f32; 2] {
        const WIDEST: f32 = 230.0;
        let end = sizes.margin + sizes.inner();
        if self.is_stacked {
            return [sizes.margin, sizes.inner()];
        }
        let room = end - self.strip[0];
        [self.strip[0], room.min(WIDEST * sizes.times.max(1.0))]
    }

    fn plates_of_an_hour(&self, top: f32) -> impl Iterator<Item = [f32; 2]> {
        let count = if self.is_stacked { 2 } else { 1 };
        let tall = self.tall;
        (0..count).map(move |i| top + i as f32 * (tall + BETWEEN_PLATES)).map(move |top| [top, top + tall])
    }

    fn tall_of_an_hour(&self) -> f32 {
        if self.is_stacked { 2.0 * self.tall + BETWEEN_PLATES } else { self.tall }
    }
}

fn letters_of(sizes: &Sizes, column: usize) -> Letters {
    if column == TEMPERATURE { sizes.letters(21.0, 600.0) } else { sizes.letters(17.0, 500.0) }
}

impl Hours {
    fn start_at(&mut self, top: f32) {
        self.rows.iter_mut().for_each(|row| row.y += top - self.top);
        self.top = top;
    }

    fn new(sizes: Sizes, report: &Report, hours: &[Hour]) -> Hours {
        let units = report.units;
        let words = |hour: &Hour| {
            [
                report.name_of(hour),
                units.temp(hour.temp),
                units.temp(hour.feels),
                report.rain_of(hour, hours),
                units.wind(hour.wind),
            ]
        };
        let all: Vec<[String; 5]> = hours.iter().map(words).collect();
        let widest = std::array::from_fn(|column| {
            all.iter().map(|words| letters_of(&sizes, column).width_of(&words[column])).fold(0.0, f32::max)
        });
        let columns = Columns::new(&sizes, widest);
        let mut y = 0.0;
        let rows = hours.iter().zip(all).map(|(hour, words)| {
            let suns: Vec<_> =
                report.suns(hour.time, hour.time + HOUR).iter().map(|sun| report.words_of(sun)).collect();
            let row = RowOfAnHour { y, label: report.label_of(hour), hour: hour.clone(), words, suns };
            y += columns.tall_of_an_hour() + BETWEEN_PLATES;
            y += row.suns.len() as f32 * (TALL_OF_A_SUN * sizes.times + BETWEEN_PLATES);
            row
        });
        let rows: Vec<_> = rows.collect();
        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
        let missing = (LEAST_DEGREES_IN_THE_HOURS - temps.length()).max(0.0) / 2.0;
        let temperatures = Extent { least: temps.least - missing, most: temps.most + missing };
        let wide = columns.across_a_card(&sizes)[1];
        let tallest_card = hours.iter().map(|hour| card::tall(&sizes, report, hour, wide)).fold(0.0, f32::max);
        let falls = report.what_falls_in(hours).unwrap_or("Rain");
        let unit_of_the_wind = units.wind_unit();
        Hours { sizes, columns, rows, temperatures, top: 0.0, tallest_card, falls, unit_of_the_wind }
    }

    fn flaps_of_the_strip(&self) -> usize {
        const WIDTH_OF_A_FLAP: f32 = 7.0;
        let [from, to] = self.columns.strip;
        (((to - from) / WIDTH_OF_A_FLAP).round() as usize).max(3)
    }

    fn flap_of(&self, celsius: Celsius) -> usize {
        let last = (self.flaps_of_the_strip() - 1) as f32;
        let share = (celsius - self.temperatures.least) / self.temperatures.length();
        (share * last).round().clamp(0.0, last) as usize
    }

    fn strip(&self, hour: &Hour, is_picked: bool) -> impl Iterator<Item = Plate> {
        const BETWEEN: f32 = 1.0;
        let [from, to] = self.columns.strip;
        let count = self.flaps_of_the_strip();
        let step = (to - from + BETWEEN) / count as f32;
        let margin = hour.margin.unwrap_or(0.0);
        let [least, here, most] = [hour.temp - margin, hour.temp, hour.temp + margin].map(|temp| self.flap_of(temp));
        (0..count).map(move |i| {
            let tone = match i {
                i if i == here => Tone::Signal,
                i if (least..=most).contains(&i) => Tone::Likely,
                _ if is_picked => Tone::BlankOnLight,
                _ => Tone::Blank,
            };
            Plate::new(from + i as f32 * step, step - BETWEEN, tone)
        })
    }

    fn rows_of(&self, i: usize, is_picked: bool) -> Vec<Row> {
        let (row, c) = (&self.rows[i], &self.columns);
        let tone = if is_picked { Tone::Light } else { Tone::Dark };
        let plate = |column: usize| {
            let [x, wide] = c.plates[column];
            let words = match column {
                FEELS if c.is_stacked => format!("Feels {}", row.words[column]),
                RAIN if c.is_stacked && !row.words[column].is_empty() => {
                    format!("{} {}", self.falls, row.words[column])
                }
                WIND if c.is_stacked => format!("{} {}", row.words[column], self.unit_of_the_wind),
                _ => row.words[column].clone(),
            };
            let letters =
                letters_that_fit(letters_of(&self.sizes, column), &words, wide - if c.is_stacked { 12.0 } else { 4.0 });
            Plate::new(x, wide, tone).saying(Words::new(words, letters, Edge::Middle))
        };
        let strip = self.strip(&row.hour, is_picked);
        let key = format!("hour {i}");
        if c.is_stacked {
            let first = [TIME, TEMPERATURE].map(plate).into_iter().chain(strip).collect();
            let second = [FEELS, RAIN, WIND].map(plate).to_vec();
            let y = row.y + c.tall + BETWEEN_PLATES;
            return vec![
                Row { key: format!("{key} above"), y: row.y, tall: c.tall, plates: first },
                Row { key, y, tall: c.tall, plates: second },
            ];
        }
        let plates = [TIME, TEMPERATURE, FEELS, RAIN, WIND].map(plate).into_iter().chain(strip).collect();
        vec![Row { key, y: row.y, tall: c.tall, plates }]
    }

    fn end(&self) -> f32 {
        self.rows.last().map_or(self.top, |row| row.y + self.columns.tall_of_an_hour() + BETWEEN_PLATES)
    }

    fn tall_of_the_card_beside(&self, row: &RowOfAnHour, side: Side, least: f32) -> f32 {
        if !self.columns.is_stacked {
            return least;
        }
        let from = match side {
            Side::Above => row.y - card::FROM_THE_ROW,
            Side::Below => row.y + self.columns.tall_of_an_hour() + card::FROM_THE_ROW,
        };
        height_that_cuts_no_number(
            least,
            from,
            side,
            self.rows.iter().flat_map(|row| self.columns.plates_of_an_hour(row.y)),
        )
    }

    fn card_of(&self, report: &Report, row: &RowOfAnHour, side: Side) -> Card {
        let [from, wide] = self.columns.across_a_card(&self.sizes);
        let tall = self.tall_of_the_card_beside(row, side, card::tall(&self.sizes, report, &row.hour, wide));
        let top = match side {
            Side::Above => row.y - card::FROM_THE_ROW - tall,
            Side::Below => row.y + self.columns.tall_of_an_hour() + card::FROM_THE_ROW,
        };
        let x_of_the_line = self.x_of(&row.hour);
        let last = self.sizes.margin + self.sizes.inner() - wide;
        let left = (x_of_the_line - wide / 2.0).clamp(from, last.max(from));
        Card { place: [left, top, wide, tall], x_of_the_line, is_above_its_row: side == Side::Above }
    }

    fn x_of(&self, hour: &Hour) -> f32 {
        let [from, to] = self.columns.strip;
        from + (to - from) * (self.flap_of(hour.temp) as f32 + 0.5) / self.flaps_of_the_strip() as f32
    }

    fn picked(&self, s: &State, turning: Option<&'static Pace>, height: f32) -> El {
        let picked = self.rows.iter().position(|row| Some(row.hour.time) == s.hour);
        let mut asked = Vec::new();
        let (mut case, mut button) = (None, None);
        if let (Some(report), Some(i)) = (s.report(), picked) {
            let row = &self.rows[i];
            let card = self.card_of(&report, row, s.bubble.side_of_the_row);
            asked = self.rows_of(i, true);
            asked.extend(card.flaps(&self.sizes, &report, &row.hour));
            case = Some(card.case());
            button = Some(card.button(&report, &row.hour));
        }
        let under: Vec<Row> = (0..self.rows.len()).flat_map(|i| self.rows_of(i, false)).collect();
        let size = [self.sizes.width, height];
        let mut board = s.split_flap.picked.borrow_mut();
        let flaps = board.show_over(&under, asked, size, self.sizes.pixels_per_point, turning);
        let case = el().key("case").absolute(0.0, 0.0).children(case);
        el().child(case).child(flaps).children(button)
    }
}

pub fn letters_that_fit(letters: Letters, words: &str, room: f32) -> Letters {
    let wide = letters.width_of(words);
    letters.times((room.max(1.0) / wide.max(1.0)).min(1.0))
}

impl slide::Marks for Rc<Hours> {
    fn x_of_the_line(&self, y: f32) -> f32 {
        let row = self.rows.iter().rposition(|row| row.y - self.top <= y).unwrap_or(0);
        self.x_of(&self.rows[row].hour)
    }

    fn settle(&self, _: &State, _: f32) {}

    fn grab(&self, _: &mut State, _: f32, _: bool) {}

    fn follow(&self, _: &State, _: f32) {}
}

fn names_of_the_columns(stack: &mut Stack, hours: &Hours) {
    const TALL: f32 = 18.0;
    let letters = stack.sizes.letters(13.0, 500.0);
    let line = [stack.y, TALL * stack.sizes.times];
    let columns = &hours.columns;
    let names = ["Time", "Temp", "Feels", hours.falls, hours.unit_of_the_wind];
    for (name, [x, wide]) in names.into_iter().zip(columns.plates) {
        stack.label(name, letters, x + (wide - letters.width_of(name)) / 2.0, line);
    }
    let [from, to] = columns.strip;
    let name = ["Likely range", "Likely"].into_iter().find(|name| letters.width_of(name) < to - from - 8.0);
    if let Some(name) = name {
        stack.label(name, letters, (from + to - letters.width_of(name)) / 2.0, line);
    }
    stack.skip(line[1] + BETWEEN_PLATES);
}

pub fn list(
    s: &State,
    stack: &mut Stack,
    report: &Report,
    hours: &[Hour],
    screen: Screen,
    turning: Option<&'static Pace>,
) -> El {
    let sizes = stack.sizes;
    let mut hours = Hours::new(sizes, report, hours);
    if !hours.columns.is_stacked {
        names_of_the_columns(stack, &hours);
    }
    let top = stack.y;
    hours.start_at(top);
    let hours = Rc::new(hours);
    let tall = hours.columns.tall_of_an_hour();
    let place = |row: &RowOfAnHour| {
        let y = row.y - top;
        let [above, below] = [Side::Above, Side::Below]
            .map(|side| card::FROM_THE_ROW + hours.tall_of_the_card_beside(row, side, hours.tallest_card));
        let covers_no_title = y >= above;
        PlaceOfAnHour {
            time: row.hour.time,
            y,
            room: RoomForABubble { above: covers_no_title.then_some(above), below },
        }
    };
    let grip = Grip { hours: hours.rows.iter().map(place).collect(), row: tall, marks: hours.clone(), screen };
    let open = grip.open_row(s);
    let mut presses = Vec::with_capacity(hours.rows.len());
    for (i, row) in hours.rows.iter().enumerate() {
        stack.rows.extend(hours.rows_of(i, false));
        for (k, words) in row.suns.iter().enumerate() {
            stack.y = row.y + tall + BETWEEN_PLATES + k as f32 * (TALL_OF_A_SUN * sizes.times + BETWEEN_PLATES);
            let words = Words::new(words, sizes.letters(14.0, 500.0), Edge::Left(FROM_THE_EDGE));
            let plate = stack.across(Tone::Dark).in_strips().in_ink(Ink::Signal).saying(words);
            stack.row(format!("sun {i} {k}"), TALL_OF_A_SUN * sizes.times, vec![plate]);
        }
        presses.push(
            grip.row_that_opens_its_hour(i, row.label.clone(), open == Some(i))
                .absolute(0.0, row.y - top)
                .size(sizes.width, tall)
                .child(grip.handle(i, "handle", hours.columns.strip))
                .child(grip.thread(i, open.is_some())),
        );
    }
    stack.y = stack.y.max(hours.end());
    let height = stack.y - top;
    let view = el().key("strip").absolute(0.0, top).size(sizes.width, height).children(presses);
    stack.over(grip.watch_where_the_hours_are(view));
    let is_shown = open.is_some() || s.split_flap.picked.borrow().is_turning();
    let height = stack.y;
    let picked = is_shown.then(|| {
        s.bubble
            .details
            .view("details", move |s: &State, _: &mut Cx<State>| hours.picked(s, turning, height))
            .absolute(0.0, 0.0)
            .size(sizes.width, height)
    });
    el().key("marks").absolute(0.0, 0.0).children(picked)
}
