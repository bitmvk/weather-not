use super::{ARROW_OR_DROP, LEAST_FOR_A_FINGER, Look};
use crate::report::Report;
use crate::ui::design::row_that_opens_a_day;
use crate::ui::parts::sky_icon_in;
use crate::units::{Celsius, Extent};
use crate::weather::Day;
use crate::weather::forecast::temperatures_of_days;
use rune::{El, col, el, row};

const ICON: f32 = 24.0;
const THICK: f32 = 8.0;
const LEAST_BAR: f32 = 24.0;
const AROUND_THE_BAR: f32 = 4.0;
const GAP: f32 = 6.0;

pub fn week(look: &Look, report: &Report) -> El {
    let temps = temperatures_of_days(&report.days);
    let columns = Columns::that_fit(look, report);
    look.group((0..report.days.len()).map(|i| day(look, report, i, temps, columns.as_ref())))
}

struct Columns {
    name: f32,
    temperature: f32,
    rain_and_wind: f32,
}

impl Columns {
    fn that_fit(look: &Look, report: &Report) -> Option<Columns> {
        let (letters, sizes, units, days) = (look.letters, look.sizes, report.units, &report.days);
        let names = (0..days.len()).map(|i| report.short_name(i).to_string());
        let temperatures = days.iter().flat_map(|day| [day.low, day.high]).map(|temp| units.temp(temp));
        let winds = days.iter().map(|day| units.wind_with_unit(day.wind));
        let columns = Columns {
            name: letters.widest(names, sizes.body.weighing(sizes.weight_of_a_name)),
            temperature: letters.widest(temperatures, sizes.body.weighing(700.0)),
            rain_and_wind: letters.widest(winds, sizes.small) + ARROW_OR_DROP,
        };
        let words = columns.name + look.icon(ICON) + 2.0 * columns.temperature + columns.rain_and_wind;
        let room = look.width_of_a_group() - 2.0 * look.padding - words - 5.0 * GAP - 2.0 * AROUND_THE_BAR;
        (room >= LEAST_BAR).then_some(columns)
    }
}

fn day(look: &Look, report: &Report, index: usize, temps: Extent, columns: Option<&Columns>) -> El {
    let (day, letters) = (&report.days[index], look.letters);
    let [low, high] = [day.low, day.high].map(|temp| report.units.temp(temp));
    let name =
        letters.say(report.short_name(index), look.sizes.body.weighing(look.sizes.weight_of_a_name), look.inks.ink);
    let low = letters.say(low, look.sizes.body, look.inks.quiet);
    let high = letters.say(high, look.sizes.body.weighing(700.0), look.inks.ink);
    let icon = sky_icon_in(look.sky, day.sky, false, look.icon(ICON));
    let rain = look.rain(report.rain_on(day), look.inks.ink);
    let wind = look.wind(report.units.wind_with_unit(day.wind), day.wind_from, look.inks.quiet);
    let bar = from_low_to_high(look, day, temps);
    let row_of_the_group = look.item(index, report.days.len());
    let words = if let Some(columns) = columns {
        let ending = |wide: f32, child: El| row().w(wide).justify_end().child(child);
        let rain_and_wind = col()
            .w(columns.rain_and_wind)
            .min_h(2.0 * letters.height(look.sizes.small))
            .justify_center()
            .items_end()
            .children(rain)
            .child(wind);
        row_of_the_group
            .gap(GAP)
            .child(row().w(columns.name).child(name))
            .child(icon)
            .child(ending(columns.temperature, low))
            .child(bar)
            .child(ending(columns.temperature, high))
            .child(rain_and_wind)
    } else {
        let from_edge_to_edge = || row().w_full().items_center();
        let first = from_edge_to_edge().gap(12.0).child(name.grow(1.0)).child(icon).child(low).child(high);
        let last = from_edge_to_edge().justify_between().child(wind).children(rain);
        row_of_the_group
            .child(col().grow(1.0).min_w(0.0).gap(6.0).child(first).child(from_edge_to_edge().child(bar)).child(last))
    };
    row_that_opens_a_day(report, index).w_full().min_h(LEAST_FOR_A_FINGER).press_scale(0.98).child(words)
}

fn from_low_to_high(look: &Look, day: &Day, temps: Extent) -> El {
    let part = |temp: Celsius| (temp - temps.least) / temps.length().max(1.0);
    let piece = |share: f32| el().flex_basis(0.0).grow(share.max(0.001)).h(THICK);
    let range = piece(part(day.high) - part(day.low)).min_w(THICK).radius(THICK / 2.0).fill(look.accent.into());
    row()
        .grow(1.0)
        .min_w(LEAST_BAR)
        .h(THICK)
        .mx(AROUND_THE_BAR)
        .radius(THICK / 2.0)
        .fill(look.track.into())
        .child(piece(part(day.low)))
        .child(range)
        .child(piece(1.0 - part(day.high)))
}
