use super::card::{self, Face};
use super::dots::{Dots, is_on_the_chequerboard, show, threshold};
use super::lettering::print;
use super::look::{Look, SIDE};
use super::marks::FADE_OF_THE_NUMBERS;
use super::sight::Sight;
use crate::interpolation::{curve_past_hours, lerp, value_on_a_curve};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::slide::{Grip, PlaceOfAnHour, Screen};
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::wind_arrow;
use crate::units::{Celsius, DegreesFromNorth, Extent, UnixSeconds, ZeroToOne};
use crate::weather::{HOUR, Hour};
use rune::{Cx, El, el, row};
use std::ops::RangeInclusive;
use std::rc::Rc;

pub const ROW: i32 = 17;
pub const SUN: i32 = 12;
pub const WORDS_IN_A_ROW: [i32; 2] = [5, 12];
const COLUMN_NAMES: i32 = ROW;

const TEMP_ENDS: f32 = 108.0;
const FEELS_ENDS: f32 = 144.0;
const LINE_STARTS: f32 = 160.0;
const LINE_ENDS_FROM_THE_RIGHT: f32 = 116.0;
const RAIN_ENDS_FROM_THE_RIGHT: f32 = 73.0;
const WIND_ARROW_ENDS_FROM_THE_RIGHT: f32 = 46.0;
const WORDS_OF_THE_SUN_END: f32 = 156.0;

pub struct Hours {
    pub look: Look,
    pub is_moving: bool,
    pub rows: Vec<Row>,
    line: Vec<f32>,
    dots_per_degree: f32,
}

pub struct Row {
    pub time: UnixSeconds,
    pub top: i32,
    pub tall: i32,
    pub face: Face,
    margin: Celsius,
    label: String,
    words: Words,
}

struct Words {
    name: String,
    temp: String,
    feels: String,
    rain: String,
    wind: String,
    wind_from: DegreesFromNorth,
    suns: Vec<String>,
}

impl Row {
    fn new(report: &Report, hour: &Hour, hours: &[Hour], top: i32) -> Row {
        let suns = report.suns(hour.time, hour.time + HOUR);
        Row {
            time: hour.time,
            top,
            tall: ROW + SUN * suns.len() as i32,
            face: Face { colors: Sight::of_hour(report, hour).colors(), wetness: hour.wetness() },
            margin: hour.margin.unwrap_or(0.0),
            label: report.label_of(hour),
            words: Words {
                name: report.name_of(hour),
                temp: report.units.temp(hour.temp),
                feels: report.units.temp(hour.feels),
                rain: report.rain_of(hour, hours),
                wind: report.units.wind(hour.wind),
                wind_from: hour.wind_from,
                suns: suns.iter().map(|sun| report.words_of(sun)).collect(),
            },
        }
    }

    pub fn end(&self) -> i32 {
        self.top + self.tall
    }

    pub fn middle_of_the_numbers(&self) -> f32 {
        self.top as f32 + ROW as f32 / 2.0
    }
}

pub struct List {
    pub view: El,
    pub card_that_reaches_past_the_hours: El,
}

pub fn list(s: &State, cx: &Cx<State>, look: Look, report: &Report, hours: &[Hour], screen: Screen) -> List {
    let names = names_of_the_columns(look, report.what_falls_in(hours), report.units.wind_unit());
    let hours = Rc::new(Hours::new(look, report, hours, !cx.is_reduced_motion()));
    let (raster, marks) = (look.raster, &s.pixel.marks);
    let place = |i: usize| PlaceOfAnHour {
        time: hours.rows[i].time,
        y: hours.y_on_the_page(hours.rows[i].top as f32),
        room: card::room_beside(&hours, i),
    };
    let grip = Grip {
        hours: (0..hours.rows.len()).map(place).collect(),
        row: raster.points(ROW),
        marks: hours.clone(),
        screen,
    };
    if s.hour.is_none() {
        marks.forget();
    }
    grip.settle_unless_held(s);

    let light_and_rain = hours.painted();
    let height = hours.y_on_the_page(light_and_rain.tall as f32);
    let size = [light_and_rain.wide, light_and_rain.tall];
    let picture = show(&s.pixel.album.upload_if_changed(screen.key, light_and_rain), size, raster);
    let open = grip.open_row(s);
    let (is_open, ink) = (open.is_some(), look.colors.ink());
    let layer_that_stays_when_empty_so_nothing_after_it_moves = || el().key("marks").absolute(0.0, 0.0);
    let light_and_picked_row = is_open.then(|| marks.light_and_picked_row(look));
    let rows = (0..hours.rows.len()).map(|i| {
        let words = marks.words_of_a_row(i);
        let tall = raster.points(ROW);
        grip.row_that_opens_its_hour(i, hours.rows[i].label.clone(), open == Some(i))
            .absolute(0.0, grip.hours[i].y)
            .size(look.width, tall)
            .child(hours.time_and_temperature(i, ink, Emphasis::None).live_opacity(&words.time_and_temperature))
            .child(hours.feels(i, ink, Emphasis::None).live_opacity(words.feels.smooth(FADE_OF_THE_NUMBERS)))
            .child(
                hours
                    .rain_and_wind(i, ink, Emphasis::None)
                    .live_opacity(words.rain_and_wind.smooth(FADE_OF_THE_NUMBERS)),
            )
            .child(grip.handle(i, "handle", [LINE_STARTS, hours.line_ends()]))
            .child(grip.thread(i, is_open))
    });
    let suns = (0..hours.rows.len()).map(|i| {
        let goes_with_the_time = marks.words_of_a_row(i).time_and_temperature;
        hours.suns(i, ink).absolute(0.0, grip.hours[i].y + raster.points(ROW)).live_opacity(&goes_with_the_time)
    });
    let view = el()
        .key("strip")
        .size(look.width, height)
        .children(names)
        .child(picture.absolute(0.0, hours.y_on_the_page(0.0)))
        .child(
            layer_that_stays_when_empty_so_nothing_after_it_moves()
                .children(light_and_picked_row.into_iter().flatten()),
        )
        .children(suns)
        .children(rows);
    List {
        view: grip.watch_where_the_hours_are(view),
        card_that_reaches_past_the_hours: layer_that_stays_when_empty_so_nothing_after_it_moves()
            .children(is_open.then(|| marks.card(s, look))),
    }
}

fn names_of_the_columns(look: Look, what_falls: Option<&str>, unit_of_the_wind: &str) -> Vec<El> {
    let name = |right: f32, words: &str| ending_at(look, right, print(words, 12.5, 400.0, look.colors.quiet()));
    let mut names = vec![name(TEMP_ENDS, "Temp"), name(FEELS_ENDS, "Feels"), name(look.width - SIDE, unit_of_the_wind)];
    names.extend(what_falls.map(|rain| name(look.width - RAIN_ENDS_FROM_THE_RIGHT, rain)));
    names
}

fn ending_at(look: Look, right: f32, child: El) -> El {
    const WIDTH: f32 = 90.0;
    row().absolute(right - WIDTH, 0.0).size(WIDTH, look.raster.points(ROW)).justify_end().items_center().child(child)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Emphasis {
    None,
    Picked,
}

impl Emphasis {
    fn weight(self, usual: f32) -> f32 {
        if self == Emphasis::Picked { 700.0 } else { usual }
    }
}

impl Hours {
    fn new(look: Look, report: &Report, hours: &[Hour], is_moving: bool) -> Hours {
        const LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY: Celsius = 6.0;
        let mut rows: Vec<Row> = Vec::with_capacity(hours.len());
        for hour in hours {
            let top = rows.last().map_or(0, Row::end);
            rows.push(Row::new(report, hour, hours, top));
        }
        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
        let degrees = temps.length().max(LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY);
        let [from, to] = [LINE_STARTS, line_ends(look)].map(|points| points / look.raster.dot);
        let dots_per_degree = (to - from) / degrees;
        let x = |hour: &Hour| from + (hour.temp - temps.least) * dots_per_degree;
        let points: Vec<_> = rows.iter().zip(hours).map(|(row, hour)| [row.middle_of_the_numbers(), x(hour)]).collect();
        let curve = curve_past_hours(&points, ROW as f32);
        let middle_of_a_dot = |y: i32| y as f32 + 0.5;
        let line = (0..rows[rows.len() - 1].end()).map(|y| value_on_a_curve(&curve, middle_of_a_dot(y))).collect();
        Hours { look, is_moving, rows, line, dots_per_degree }
    }

    pub fn feels_from_to(&self) -> [f32; 2] {
        [TEMP_ENDS, FEELS_ENDS]
    }

    pub fn rain_and_wind_from_to(&self) -> [f32; 2] {
        [self.line_ends(), self.look.width]
    }

    fn line_ends(&self) -> f32 {
        line_ends(self.look)
    }

    pub fn tall(&self) -> i32 {
        self.line.len() as i32
    }

    pub fn y_on_the_page(&self, dots: f32) -> f32 {
        self.look.raster.points(COLUMN_NAMES) + dots * self.look.raster.dot
    }

    pub fn dots_down(&self, y_on_the_page: f32) -> f32 {
        (y_on_the_page - self.look.raster.points(COLUMN_NAMES)) / self.look.raster.dot
    }

    pub fn middle_of_the_line(&self, y: f32) -> f32 {
        const HALF_OF_ITS_TWO_DOTS: f32 = 1.0;
        self.line[(y.max(0.0) as usize).min(self.line.len() - 1)] + HALF_OF_ITS_TWO_DOTS
    }

    pub fn line_without_gaps(&self, y: i32) -> RangeInclusive<i32> {
        let at = |y: i32| self.line[y.max(0) as usize].round() as i32;
        let (here, above) = (at(y), at(y - 1));
        here.min(above)..=here.max(above) + 1
    }

    pub fn row_at(&self, y: i32) -> &Row {
        self.rows.iter().rfind(|row| row.top <= y).unwrap_or(&self.rows[0])
    }

    pub fn has_words_of_the_sun(&self, x: i32, y: i32) -> bool {
        y >= self.row_at(y).top + ROW && self.look.raster.points(x) < WORDS_OF_THE_SUN_END
    }

    fn painted(&self) -> Dots {
        const LIGHT_REACHES: ZeroToOne = 0.42;
        const RAIN_REACHES: ZeroToOne = 0.28;
        let wide_in_dots = self.look.raster.dots_to_cover(self.look.width);
        let mut dots = Dots::see_through(wide_in_dots, self.tall() as usize);
        let (wide, last) = (wide_in_dots as f32, self.rows.len() - 1);
        for (i, row) in self.rows.iter().enumerate() {
            for y in row.top..row.end() {
                let from_the_middle = (y - row.top) as f32 / row.tall as f32 - 0.5;
                let neighbour = if from_the_middle < 0.0 { i.saturating_sub(1) } else { (i + 1).min(last) };
                let (neighbour, share_of_the_neighbour) = (&self.rows[neighbour], from_the_middle.abs());
                let wetness = lerp(row.face.wetness, neighbour.face.wetness, share_of_the_neighbour);
                let rain_starts = wide * (1.0 - wetness * RAIN_REACHES);
                let likely = lerp(row.margin, neighbour.margin, share_of_the_neighbour) * self.dots_per_degree;
                let (line, middle_of_the_line) = (self.line_without_gaps(y), self.middle_of_the_line(y as f32));
                for x in 0..dots.wide {
                    let (across, threshold) = (x as f32, threshold(x, y));
                    let colors = if threshold < share_of_the_neighbour { neighbour } else { row }.face.colors;
                    let is_likely = (across + 0.5 - middle_of_the_line).abs() < likely;
                    let is_dotted = is_likely || across > rain_starts;
                    let light = (1.0 - across / (LIGHT_REACHES * wide)) * 0.8;
                    let color = if line.contains(&x) {
                        colors.ink()
                    } else if light > threshold || (is_dotted && is_on_the_chequerboard(x, y)) {
                        colors.deep()
                    } else {
                        colors.ground()
                    };
                    dots.set(x, y, color);
                }
            }
        }
        dots
    }

    fn layer_for_a_row(&self) -> El {
        el().absolute(0.0, 0.0).size(self.look.width, self.look.raster.points(ROW))
    }

    fn time_and_temperature(&self, row: usize, ink: Rgb, emphasis: Emphasis) -> El {
        const LARGER_WHEN_PICKED: f32 = 3.0;
        let words = &self.rows[row].words;
        let size = 17.0 + if emphasis == Emphasis::Picked { LARGER_WHEN_PICKED } else { 0.0 };
        let name = rune::row().absolute(SIDE, 0.0).h(self.look.raster.points(ROW)).items_center();
        self.layer_for_a_row()
            .child(name.child(print(&words.name, 15.0, emphasis.weight(500.0), ink)))
            .child(ending_at(self.look, TEMP_ENDS, print(&words.temp, size, 700.0, ink)))
    }

    fn number_ending_at(&self, right: f32, words: &str, ink: Rgb, emphasis: Emphasis) -> El {
        ending_at(self.look, right, print(words, 15.0, emphasis.weight(400.0), ink))
    }

    fn feels(&self, row: usize, ink: Rgb, emphasis: Emphasis) -> El {
        let feels = &self.rows[row].words.feels;
        self.layer_for_a_row().child(self.number_ending_at(FEELS_ENDS, feels, ink, emphasis))
    }

    fn rain_and_wind(&self, row: usize, ink: Rgb, emphasis: Emphasis) -> El {
        let (look, words) = (self.look, &self.rows[row].words);
        let number = |right: f32, words: &str| self.number_ending_at(right, words, ink, emphasis);
        let arrow = wind_arrow(words.wind_from, ink);
        self.layer_for_a_row()
            .child(number(look.width - RAIN_ENDS_FROM_THE_RIGHT, &words.rain))
            .child(ending_at(look, look.width - WIND_ARROW_ENDS_FROM_THE_RIGHT, arrow))
            .child(number(look.width - SIDE, &words.wind))
    }

    fn suns(&self, row: usize, ink: Rgb) -> El {
        let suns = &self.rows[row].words.suns;
        let words = suns.iter().map(|sun| {
            let words = print(sun, 12.5, 600.0, ink);
            el().h(self.look.raster.points(SUN)).px(SIDE).child(words)
        });
        rune::col().children(words)
    }

    pub fn picked_row(&self, row: usize) -> El {
        const NEARLY_WHITE: Rgb = rgb(0xFFFDF0);
        el().child(self.time_and_temperature(row, NEARLY_WHITE, Emphasis::Picked))
            .child(self.feels(row, NEARLY_WHITE, Emphasis::Picked))
            .child(self.rain_and_wind(row, NEARLY_WHITE, Emphasis::Picked))
            .child(self.suns(row, NEARLY_WHITE).absolute(0.0, self.look.raster.points(ROW)))
    }
}

fn line_ends(look: Look) -> f32 {
    (look.width - LINE_ENDS_FROM_THE_RIGHT).max(LINE_STARTS)
}
