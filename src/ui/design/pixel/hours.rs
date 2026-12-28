use super::card::{self, Face};
use super::colors::Colors;
use super::dots::{Dots, is_on_the_chequerboard, threshold};
use super::lettering::{print, print_width};
use super::look::{Look, SIDE};
use super::marks::FADE_OF_THE_NUMBERS;
use crate::interpolation::{curve_past_hours, lerp, value_on_a_curve};
use crate::report::Report;
use crate::shown::Fact;
use crate::ui::app::State;
use crate::ui::design::chart::LEAST_DEGREES_IN_THE_HOURS;
use crate::ui::design::rows_of_hours::{AtTheRight, ColumnsBesideTheLine, NumbersBesideTheLine};
use crate::ui::design::sight::Sight;
use crate::ui::design::slide::{Grip, PlaceOfAnHour, Screen};
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::wind_arrow;
use crate::units::{Celsius, DegreesFromNorth, Extent, UnixSeconds, ZeroToOne};
use crate::weather::{HOUR, Hour};
use rune::{Cx, El, el, row};
use std::ops::{Range, RangeInclusive};
use std::rc::Rc;

pub const ROW: i32 = 17;
pub const LINE_BELOW: i32 = 12;
pub const WORDS_IN_A_ROW: [i32; 2] = [5, 12];
const COLUMN_NAMES: i32 = ROW + 4;
const FADE_INTO_THE_PAGE: i32 = 10;

const TEMP_ENDS: f32 = 108.0;
const FEELS_ENDS: f32 = 144.0;
const LINE_STARTS: f32 = 160.0;
const FROM_THE_WIND_TO_ITS_ARROW: f32 = 24.0;
const SIZE_OF_A_NUMBER: f32 = 15.0;
const SIZE_OF_A_HEAD: f32 = 12.5;
const WORDS_BELOW_THE_NUMBERS_END: f32 = 156.0;

pub struct Hours {
    pub look: Look,
    pub is_moving: bool,
    pub rows: Vec<Row>,
    columns: ColumnsBesideTheLine,
    line: Vec<f32>,
    dots_per_degree: f32,
}

const NUMBERS_BESIDE_THE_LINE: NumbersBesideTheLine = NumbersBesideTheLine {
    width: print_width,
    size_of_a_number: SIZE_OF_A_NUMBER,
    size_of_a_head: SIZE_OF_A_HEAD,
    width_of_the_chance_of_rain: 37.0,
    width_of_the_wind: 51.0,
    line_after_the_temperature: LINE_STARTS - (FEELS_ENDS - TEMP_ENDS),
    line_after_the_feeling: LINE_STARTS,
    beside_the_line: 6.0,
};

fn heads(columns: &ColumnsBesideTheLine, look: Look) -> Vec<El> {
    let head =
        |right: f32, words: &str| ending_at(look, right, print(words, SIZE_OF_A_HEAD, 400.0, look.colors.quiet()));
    let feels = columns.feels.iter().map(|feels| head(FEELS_ENDS, feels.head));
    let others = columns.at_the_right.iter().filter(|other| !other.column.has_nothing_to_say());
    let others = others.map(|AtTheRight { column, ends_at }| head(*ends_at, column.head));
    std::iter::once(head(TEMP_ENDS, "Temp")).chain(feels).chain(others).collect()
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
    wind_from: DegreesFromNorth,
    below: Vec<String>,
}

impl Row {
    fn new(report: &Report, hour: &Hour, facts_below: Option<String>, top: i32) -> Row {
        let suns = report.suns(hour.time, hour.time + HOUR);
        let suns = suns.iter().map(|sun| report.words_of(sun));
        let below: Vec<String> = facts_below.into_iter().chain(suns).collect();
        Row {
            time: hour.time,
            top,
            tall: ROW + LINE_BELOW * below.len() as i32,
            face: Face { colors: Colors::under(&Sight::of_hour(report, hour)), wetness: hour.wetness() },
            margin: hour.margin.unwrap_or(0.0),
            label: report.label_of(hour),
            words: Words {
                name: report.name_of(hour),
                temp: report.units.temp(hour.temp),
                wind_from: hour.wind_from,
                below,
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
    let hours = Rc::new(Hours::new(look, report, hours, !cx.is_reduced_motion()));
    let (raster, marks) = (look.raster, &s.designs.pixel.marks);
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
    let painted = hours.painted_from_to();
    let height = hours.y_on_the_page(painted.end as f32);
    let picture = light_and_rain.keep_in(&s.designs.pixel.album, screen.scroll.key(), raster);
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
                    .numbers_at_the_right(i, ink, Emphasis::None)
                    .live_opacity(words.numbers_at_the_right.smooth(FADE_OF_THE_NUMBERS)),
            )
            .child(grip.handle(i, "handle", hours.columns.line))
            .child(grip.thread(i, is_open))
    });
    let suns = (0..hours.rows.len()).map(|i| {
        let goes_with_the_time = marks.words_of_a_row(i).time_and_temperature;
        hours.lines_below(i, ink).absolute(0.0, grip.hours[i].y + raster.points(ROW)).live_opacity(&goes_with_the_time)
    });
    let view = el()
        .key("strip")
        .size(look.width, height)
        .child(picture.absolute(0.0, hours.y_on_the_page(painted.start as f32)))
        .children(heads(&hours.columns, look))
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
        let mut rows: Vec<Row> = Vec::with_capacity(hours.len());
        let columns =
            ColumnsBesideTheLine::of_the_hours(report.columns(hours), NUMBERS_BESIDE_THE_LINE, look.width - SIDE);
        for (i, hour) in hours.iter().enumerate() {
            let top = rows.last().map_or(0, Row::end);
            let facts_below = (!columns.below.is_empty()).then(|| columns.facts_below(i, "  "));
            rows.push(Row::new(report, hour, facts_below, top));
        }
        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
        let degrees = temps.length().max(LEAST_DEGREES_IN_THE_HOURS);
        let [from, to] = columns.line.map(|points| points / look.raster.dot);
        let dots_per_degree = (to - from) / degrees;
        let x = |hour: &Hour| from + (hour.temp - temps.least) * dots_per_degree;
        let points: Vec<_> = rows.iter().zip(hours).map(|(row, hour)| [row.middle_of_the_numbers(), x(hour)]).collect();
        let curve = curve_past_hours(&points, ROW as f32);
        let middle_of_a_dot = |y: i32| y as f32 + 0.5;
        let line = (0..rows[rows.len() - 1].end()).map(|y| value_on_a_curve(&curve, middle_of_a_dot(y))).collect();
        Hours { look, is_moving, rows, columns, line, dots_per_degree }
    }

    pub fn feels_from_to(&self) -> [f32; 2] {
        [TEMP_ENDS, FEELS_ENDS]
    }

    pub fn numbers_at_the_right_from_to(&self) -> [f32; 2] {
        [self.columns.line[1], self.look.width]
    }

    fn tall(&self) -> i32 {
        self.line.len() as i32
    }

    pub fn painted_from_to(&self) -> Range<i32> {
        -FADE_INTO_THE_PAGE..self.tall() + FADE_INTO_THE_PAGE
    }

    pub fn is_dissolved_into_the_page(&self, x: i32, y: i32) -> bool {
        let Range { start, end } = self.painted_from_to();
        let from_the_nearest_end = (y - start).min(end - 1 - y) as f32 + 0.5;
        threshold(x, y) > from_the_nearest_end / (2 * FADE_INTO_THE_PAGE) as f32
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
        let at = |y: i32| self.line[y.clamp(0, self.tall() - 1) as usize].round() as i32;
        let (here, above) = (at(y), at(y - 1));
        here.min(above)..=here.max(above) + 1
    }

    fn index_of_the_row_at(&self, y: i32) -> usize {
        self.rows.iter().rposition(|row| row.top <= y).unwrap_or(0)
    }

    pub fn row_at(&self, y: i32) -> &Row {
        &self.rows[self.index_of_the_row_at(y)]
    }

    pub fn has_words_below_the_numbers(&self, x: i32, y: i32) -> bool {
        y >= self.row_at(y).top + ROW && self.look.raster.points(x) < WORDS_BELOW_THE_NUMBERS_END
    }

    fn painted(&self) -> Dots {
        const LIGHT_REACHES: ZeroToOne = 0.42;
        const RAIN_REACHES: ZeroToOne = 0.28;
        let wide_in_dots = self.look.raster.dots_to_cover(self.look.width);
        let painted = self.painted_from_to();
        let mut dots = Dots::see_through(wide_in_dots, painted.len());
        let (wide, last) = (wide_in_dots as f32, self.rows.len() - 1);
        for y in painted.clone() {
            let i = self.index_of_the_row_at(y);
            let row = &self.rows[i];
            let from_the_middle = (y - row.top) as f32 / row.tall as f32 - 0.5;
            let neighbour = if from_the_middle < 0.0 { i.saturating_sub(1) } else { (i + 1).min(last) };
            let (neighbour, share_of_the_neighbour) = (&self.rows[neighbour], from_the_middle.abs());
            let wetness = lerp(row.face.wetness, neighbour.face.wetness, share_of_the_neighbour);
            let rain_starts = wide * (1.0 - wetness * RAIN_REACHES);
            let likely = lerp(row.margin, neighbour.margin, share_of_the_neighbour) * self.dots_per_degree;
            let (line, middle_of_the_line) = (self.line_without_gaps(y), self.middle_of_the_line(y as f32));
            for x in (0..dots.wide).filter(|&x| !self.is_dissolved_into_the_page(x, y)) {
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
                dots.set(x, y - painted.start, color);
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
        ending_at(self.look, right, print(words, SIZE_OF_A_NUMBER, emphasis.weight(400.0), ink))
    }

    fn feels(&self, row: usize, ink: Rgb, emphasis: Emphasis) -> El {
        let feels = self.columns.feels.iter();
        let feels = feels.map(|feels| self.number_ending_at(FEELS_ENDS, &feels.values[row], ink, emphasis));
        self.layer_for_a_row().children(feels)
    }

    fn numbers_at_the_right(&self, row: usize, ink: Rgb, emphasis: Emphasis) -> El {
        let numbers = self.columns.at_the_right.iter().flat_map(|AtTheRight { column, ends_at }| {
            let arrow = (column.fact == Fact::Wind).then(|| {
                let arrow = wind_arrow(self.rows[row].words.wind_from, ink);
                ending_at(self.look, ends_at - FROM_THE_WIND_TO_ITS_ARROW, arrow)
            });
            arrow.into_iter().chain([self.number_ending_at(*ends_at, &column.values[row], ink, emphasis)])
        });
        self.layer_for_a_row().children(numbers)
    }

    fn lines_below(&self, row: usize, ink: Rgb) -> El {
        let below = &self.rows[row].words.below;
        let words = below.iter().map(|line| {
            let words = print(line, 12.5, 600.0, ink);
            el().h(self.look.raster.points(LINE_BELOW)).px(SIDE).child(words)
        });
        rune::col().children(words)
    }

    pub fn picked_row(&self, row: usize) -> El {
        const NEARLY_WHITE: Rgb = rgb(0xFFFDF0);
        el().child(self.time_and_temperature(row, NEARLY_WHITE, Emphasis::Picked))
            .child(self.feels(row, NEARLY_WHITE, Emphasis::Picked))
            .child(self.numbers_at_the_right(row, NEARLY_WHITE, Emphasis::Picked))
            .child(self.lines_below(row, NEARLY_WHITE).absolute(0.0, self.look.raster.points(ROW)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::design::rows_of_hours::tests::facts_at_the_right_and_below;
    use crate::ui::tests::open_in_a_window;

    #[test]
    fn the_hours_dissolve_into_the_page_above_and_below() {
        let rt = open_in_a_window("pixel", "pixel-hour", (411.0, 2400.0));
        let hours = rt.state.designs.pixel.marks.hours_shown().expect("an open hour");
        let dots_left = |y: i32| (0..8).filter(|&x| !hours.is_dissolved_into_the_page(x, y)).count();
        let Range { start, end } = hours.painted_from_to();
        let dots_left_in = |rows: Range<i32>| rows.map(dots_left).sum::<usize>();
        for [outer, inner] in [[start..start + 8, start + 8..start + 16], [end - 8..end, end - 16..end - 8]] {
            let (outer, inner) = (dots_left_in(outer), dots_left_in(inner));
            assert!(0 < outer && outer < inner && inner < 64, "{outer} of 64 dots, then {inner}");
        }
        assert_eq!(dots_left_in(FADE_INTO_THE_PAGE..FADE_INTO_THE_PAGE + 8), 64);
    }

    #[test]
    fn facts_stand_at_the_right_of_the_line_while_it_stays_long_enough_and_the_rest_go_below() {
        let at = |width: f32| facts_at_the_right_and_below(NUMBERS_BESIDE_THE_LINE, width - SIDE);
        assert_eq!(at(320.0), [vec!["Rain", "km/h"], vec!["UV", "Hum", "Gusts"]]);
        assert_eq!(at(411.0), [vec!["Rain", "km/h", "UV", "Hum"], vec!["Gusts"]]);
    }
}
