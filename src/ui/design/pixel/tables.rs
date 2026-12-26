use super::dots::{Dots, Fill};
use super::lettering::print;
use super::look::{Look, SIDE};
use super::sight::Colors;
use super::sprite::Sprite;
use crate::report::{Detail, Report};
use crate::ui::app::State;
use crate::ui::design::row_that_opens_a_day;
use crate::units::{Celsius, Extent};
use crate::weather::forecast::temperatures_of_days;
use rune::{El, col, el, row};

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
    let cells = details.iter().map(|Detail { subject, value, note, .. }| {
        let name = subject.name();
        let about = if note.is_empty() { name.to_owned() } else { format!("{name}, {}", after_a_comma(note)) };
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
