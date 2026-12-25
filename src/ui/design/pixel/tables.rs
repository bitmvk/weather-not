use super::dots::{Dots, Fill, Raster, is_on_the_chequerboard, threshold};
use super::lettering::print;
use super::pages::{Look, SIDE};
use super::sight::{Colors, Sight};
use super::sprite::Sprite;
use crate::interpolation::lerp;
use crate::report::{Detail, Report, SunEvent};
use crate::ui::app::State;
use crate::ui::design::{button_that_closes_the_details, row_that_opens_a_day, row_that_opens_an_hour};
use crate::ui::parts::wind_arrow;
use crate::units::{Celsius, Extent, ZeroToOne};
use crate::weather::forecast::{temperatures, temperatures_of_days};
use crate::weather::{HOUR, Hour};
use rune::{El, ImageFilter, Pixels, PixelsWrap, col, el, row};

const ROW_IN_DOTS: i32 = 17;
const SUN_IN_DOTS: i32 = 12;

const TEMP_ENDS: ZeroToOne = 0.35;
const FEELS_ENDS: ZeroToOne = 0.48;
const LINE_OF_THE_TEMPERATURE: [ZeroToOne; 2] = [0.53, 0.65];
const RAIN_ENDS: ZeroToOne = 0.81;

struct Row {
    top: i32,
    tall: i32,
    suns: Vec<SunEvent>,
}

fn rows_with_room_for_the_sun(report: &Report, hours: &[Hour]) -> Vec<Row> {
    let mut top = 0;
    let row = |hour: &Hour| {
        let suns = report.suns(hour.time, hour.time + HOUR);
        let tall = ROW_IN_DOTS + SUN_IN_DOTS * suns.len() as i32;
        top += tall;
        Row { top: top - tall, tall, suns }
    };
    hours.iter().map(row).collect()
}

pub fn hours(s: &State, look: Look, report: &Report, hours: &[Hour], name_of_the_picture: &str) -> El {
    let rows = rows_with_room_for_the_sun(report, hours);
    let light_and_rain = painted(look, report, hours, &rows);
    let size = [light_and_rain.wide, light_and_rain.tall].map(|dots| look.raster.points(dots));
    let picture = s.pixel.album.upload_if_changed(name_of_the_picture, light_and_rain);
    let mut table = col().key("strip").w_full().child(titles(look, report, hours));
    for (hour, row) in hours.iter().zip(&rows) {
        let is_open = s.hour == Some(hour.time);
        let words = col()
            .w_full()
            .child(row_of_an_hour(look, report, hour, report.rain_of(hour, hours), is_open))
            .children(row.suns.iter().map(|sun| row_of_the_sun(look, report.words_of(sun))));
        table = table
            .child(on_its_part_of(&picture, size, row, look.raster).child(words))
            .children(is_open.then(|| what_a_row_has_no_room_for(look, report, hour)));
    }
    table
}

fn on_its_part_of(picture: &Pixels, [wide, tall]: [f32; 2], row: &Row, raster: Raster) -> El {
    let whole_picture = [0.0, -raster.points(row.top), wide, tall];
    el().w_full()
        .h(raster.points(row.tall))
        .pixels_wrap(picture, whole_picture, PixelsWrap::Extend)
        .image_filter(ImageFilter::Nearest)
}

fn ending_at(look: Look, share_of_the_width: ZeroToOne, child: El) -> El {
    row()
        .pin(None, Some(0.0), Some(look.width * (1.0 - share_of_the_width)), None)
        .h(look.raster.points(ROW_IN_DOTS))
        .items_center()
        .child(child)
}

fn end_of_the_last_column(look: Look) -> ZeroToOne {
    1.0 - SIDE / look.width
}

fn titles(look: Look, report: &Report, hours: &[Hour]) -> El {
    let title = |ends: ZeroToOne, words: &str| ending_at(look, ends, print(words, 12.5, 400.0, look.colors.quiet()));
    el().w_full()
        .h(look.raster.points(ROW_IN_DOTS))
        .child(title(TEMP_ENDS, "Temp"))
        .child(title(FEELS_ENDS, "Feels"))
        .children(report.what_falls_in(hours).map(|rain| title(RAIN_ENDS, rain)))
        .child(title(end_of_the_last_column(look), report.units.wind_unit()))
}

fn row_of_an_hour(look: Look, report: &Report, hour: &Hour, rain: String, is_open: bool) -> El {
    const WIND: f32 = 26.0;
    let (units, ink, quiet) = (report.units, look.colors.ink(), look.colors.quiet());
    let end = end_of_the_last_column(look);
    let tall = look.raster.points(ROW_IN_DOTS);
    let name = row().absolute(SIDE, 0.0).h(tall).items_center().child(print(report.name_of(hour), 15.0, 500.0, ink));
    row_that_opens_an_hour(report, hour, is_open)
        .w_full()
        .h(tall)
        .child(name)
        .child(ending_at(look, TEMP_ENDS, print(units.temp(hour.temp), 17.0, 700.0, ink)))
        .child(ending_at(look, FEELS_ENDS, print(units.temp(hour.feels), 15.0, 400.0, quiet)))
        .child(ending_at(look, RAIN_ENDS, print(rain, 15.0, 400.0, ink)))
        .child(ending_at(look, end, print(units.wind(hour.wind), 15.0, 400.0, ink)))
        .child(ending_at(look, end - WIND / look.width, wind_arrow(hour.wind_from, quiet)))
}

fn row_of_the_sun(look: Look, words: String) -> El {
    let words = print(words, 12.5, 400.0, look.colors.ink());
    row().w_full().h(look.raster.points(SUN_IN_DOTS)).px(SIDE).child(words)
}

fn what_a_row_has_no_room_for(look: Look, report: &Report, hour: &Hour) -> El {
    let ground = look.colors.ground();
    let [sky, fall] = report.sky_and_fall_of(hour);
    let fact = |(name, value): (&str, String)| {
        let name = print(name, 14.5, 400.0, ground);
        row().w(look.between_the_sides() / 2.0 - 8.0).gap(6.0).child(name).child(print(value, 14.5, 700.0, ground))
    };
    button_that_closes_the_details()
        .key("details")
        .w_full()
        .px(SIDE)
        .py(14.0)
        .gap(6.0)
        .fill(look.colors.ink().into())
        .child(look.big(sky, 28.0, ground))
        .child(print(fall, 14.5, 400.0, ground))
        .child(row().w_full().flex_wrap().gaps(4.0, 12.0).children(report.facts_of(hour).into_iter().map(fact)))
}

struct Behind<'a> {
    hours: &'a [Hour],
    colors: Vec<Colors>,
    wide: f32,
    coldest: Celsius,
    dots_per_degree: f32,
}

struct RowOfDots {
    line: i32,
    margin: f32,
    rain: f32,
    hour: usize,
    neighbour: usize,
    share_of_the_neighbour: ZeroToOne,
}

impl Behind<'_> {
    fn row_of_dots(&self, hour: usize, from_the_middle: f32) -> RowOfDots {
        const RAIN_REACHES: ZeroToOne = 0.24;
        let last = self.hours.len() - 1;
        let neighbour = if from_the_middle < 0.0 { hour.saturating_sub(1) } else { (hour + 1).min(last) };
        let share_of_the_neighbour = from_the_middle.abs();
        let blend = |value: fn(&Hour) -> f32| {
            lerp(value(&self.hours[hour]), value(&self.hours[neighbour]), share_of_the_neighbour)
        };
        let warmer = blend(|hour| hour.temp) - self.coldest;
        RowOfDots {
            line: (LINE_OF_THE_TEMPERATURE[0] * self.wide + warmer * self.dots_per_degree).round() as i32,
            margin: blend(|hour| hour.margin.unwrap_or(0.0)) * self.dots_per_degree,
            rain: blend(Hour::wetness) * RAIN_REACHES * self.wide,
            hour,
            neighbour,
            share_of_the_neighbour,
        }
    }
}

fn painted(look: Look, report: &Report, hours: &[Hour], rows: &[Row]) -> Dots {
    const LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY: Celsius = 6.0;
    const LIGHT_REACHES: ZeroToOne = 0.42;
    let wide = look.raster.dots_to_cover(look.width);
    let temps = temperatures(hours);
    let [left, right] = LINE_OF_THE_TEMPERATURE;
    let degrees = temps.length().max(LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY);
    let behind = Behind {
        hours,
        colors: hours.iter().map(|hour| Sight::of_hour(report, hour).colors()).collect(),
        wide: wide as f32,
        coldest: temps.least,
        dots_per_degree: (right - left) * wide as f32 / degrees,
    };
    let tall = rows.last().map_or(1, |row| row.top + row.tall);
    let mut dots = Dots::see_through(wide, tall as usize);
    let mut last_line = None;
    for (hour, row) in rows.iter().enumerate() {
        for y in row.top..row.top + row.tall {
            let from_the_middle = (y - row.top) as f32 / row.tall as f32 - 0.5;
            let of = behind.row_of_dots(hour, from_the_middle);
            let before = last_line.replace(of.line).unwrap_or(of.line);
            let line_without_gaps = of.line.min(before)..=of.line.max(before) + 1;
            for x in 0..dots.wide {
                let (across, threshold) = (x as f32, threshold(x, y));
                let is_the_neighbours = threshold < of.share_of_the_neighbour;
                let colors = behind.colors[if is_the_neighbours { of.neighbour } else { of.hour }];
                let is_rain = across > behind.wide - of.rain;
                let is_likely = ((x - of.line) as f32).abs() < of.margin;
                let light = (1.0 - across / (LIGHT_REACHES * behind.wide)) * 0.8;
                let is_shaded = (is_on_the_chequerboard(x, y) && (is_rain || is_likely)) || light > threshold;
                let color = if line_without_gaps.contains(&x) {
                    colors.ink()
                } else if is_shaded {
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

pub fn week(s: &State, look: Look, report: &Report) -> El {
    const NAME: f32 = 98.0;
    const RAIN: f32 = 46.0;
    const LOW: f32 = 40.0;
    const HIGH: f32 = 44.0;
    const GAP: f32 = 12.0;
    const BESIDE_THE_BAR: f32 = 262.0;
    let (units, raster) = (report.units, look.raster);
    let (ink, quiet) = (look.colors.ink(), look.colors.quiet());
    let temps = temperatures_of_days(&report.days);
    let size = [raster.dots_to_cover(look.between_the_sides() - BESIDE_THE_BAR).max(12), 5];
    let ending = |width: f32, words: El| row().w(width).justify_end().child(words);
    let rows = report.days.iter().enumerate().map(|(i, day)| {
        let name = if i == 0 { "Today" } else { report.day_name(i) };
        let bar = bar_from_to([day.low, day.high], temps, size, look.colors, Fill::dotted_if(day.is_wet()));
        row_that_opens_a_day(report, i)
            .w_full()
            .h(44.0)
            .px(SIDE)
            .items_center()
            .child(el().w(NAME).child(print(name, 16.0, 500.0, ink)))
            .child(Sprite::of(day.sky, false).draw(raster, ink))
            .child(ending(RAIN, print(report.rain_on(day), 14.0, 400.0, quiet)))
            .child(ending(LOW, print(units.temp(day.low), 16.0, 400.0, quiet)))
            .child(s.pixel.album.draw(&format!("day {i} of the week"), bar, raster).ml(GAP))
            .child(el().grow(1.0))
            .child(ending(HIGH, print(units.temp(day.high), 16.0, 700.0, ink)))
    });
    col().w_full().children(rows)
}

pub fn bar_from_to(
    [low, high]: [Celsius; 2],
    all: Extent,
    [wide, tall]: [usize; 2],
    colors: Colors,
    fill: Fill,
) -> Dots {
    let degrees = all.length().max(1.0);
    let temp_at = |x: i32| all.least + degrees * x as f32 / wide as f32;
    Dots::paint(wide, tall, |x, y| {
        let is_in_between = temp_at(x + 1) > low && temp_at(x) < high;
        if is_in_between {
            return fill.has(x, y).then_some(colors.quiet());
        }
        let is_dotted_line_below = y == tall as i32 - 1 && x % 2 == 0;
        is_dotted_line_below.then_some(colors.deep())
    })
}

pub fn details(look: Look, details: &[Detail]) -> El {
    const GAP: f32 = 12.0;
    let cells = details.iter().map(|Detail { value, name, note }| {
        let about = if note.is_empty() { (*name).to_owned() } else { format!("{name}, {}", after_a_comma(note)) };
        col()
            .w((look.between_the_sides() - GAP) / 2.0 - 1.0)
            .label(format!("{name}: {value}. {note}"))
            .child(look.big(value, 37.4, look.colors.ink()))
            .child(print(about, 13.5, 400.0, look.colors.quiet()).wrap().w_full())
    });
    row().w_full().px(SIDE).flex_wrap().gaps(16.0, GAP).children(cells)
}

fn after_a_comma(note: &str) -> String {
    match note.split_at_checked(1) {
        Some((first, rest)) if rest.chars().all(|c| c.is_lowercase() || c == ' ') => first.to_lowercase() + rest,
        _ => note.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_begins_small_after_a_comma_and_a_unit_keeps_its_letters() {
        assert_eq!(["Very high", "km/h", "GMT"].map(after_a_comma), ["very high", "km/h", "GMT"]);
    }
}
