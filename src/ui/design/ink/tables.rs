use super::look::{BRUSH, CALM_BRUSH, CAPTION, Look};
use super::pages::{GAP, Scenery};
use super::street::{self, Window};
use crate::report::{Detail, NextTwoHours, Report};
use crate::ui::design::grouped::Size;
use crate::ui::design::hours_on_a_page::Print;
use crate::ui::design::row_that_opens_a_day;
use crate::ui::design::sight::Sight;
use crate::ui::design::two_hours::{bars_by_quarter, names_of_the_half_hours};
use crate::ui::palette::Rgb;
use crate::ui::theme::Surface;
use crate::units::ZeroToOne;
use rune::{El, Pixels, col, el, row};

const GAP_BELOW_A_TITLE: f32 = 10.0;
const NAME: Size = Size::new(15.0, 18.0, 500.0);

fn under_a_line(look: &Look, name: &str) -> El {
    col()
        .grow(1.0)
        .flex_basis(0.0)
        .child(BRUSH.rule(name, look.colours.brushed.into()))
        .child(look.caption.tell(name, NAME, look.colours.quiet).pt(9.0))
}

fn in_columns(cells: Vec<El>, count: usize, gap: f32) -> El {
    let mut cells = cells.into_iter().peekable();
    let mut rows = Vec::new();
    while cells.peek().is_some() {
        let missing = |have: usize| (have..count).map(|_| el().grow(1.0).flex_basis(0.0));
        let in_this_row: Vec<_> = cells.by_ref().take(count).collect();
        let have = in_this_row.len();
        rows.push(row().w_full().gap(GAP).children(in_this_row).children(missing(have)));
    }
    col().w_full().gap(gap).children(rows)
}

pub fn facts(look: &Look, facts: &[(String, String)]) -> El {
    const MOST_IN_A_ROW: usize = 4;
    const VALUE: Size = Size::new(44.0, 48.0, 400.0);
    let widest = |print: Print, words: fn(&(String, String)) -> &String| print.widest(facts.iter().map(words).cloned());
    let widest = widest(Print::new(look.poster, VALUE), |fact| &fact.1)
        .max(widest(Print::new(look.caption, NAME), |fact| &fact.0));
    let fits = MOST_IN_A_ROW as f32 * (widest + GAP) <= look.inner() + GAP;
    let in_a_row = if fits { MOST_IN_A_ROW } else { MOST_IN_A_ROW / 2 };
    let facts = facts
        .iter()
        .map(|(name, value)| under_a_line(look, name).child(look.poster.say(value, VALUE, look.colours.brushed)));
    in_columns(facts.collect(), in_a_row, 10.0)
}

pub fn details(look: &Look, title: El, details: &[Detail]) -> El {
    if details.is_empty() {
        return el();
    }
    const VALUE: Size = Size::new(30.0, 34.0, 400.0);
    let count = if look.has_large_letters() { 1 } else { 2 };
    let within = (look.inner() - GAP * (count - 1) as f32) / count as f32;
    let cells = details.iter().map(|Detail { subject, value, note, .. }| {
        under_a_line(look, subject.name())
            .child(look.poster.tell_within(within, value, VALUE, look.colours.brushed))
            .children((!note.is_empty()).then(|| look.note(note)))
    });
    col().w_full().gap(GAP_BELOW_A_TITLE).child(title).child(in_columns(cells.collect(), count, 16.0))
}

pub fn rain_soon(look: &Look, soon: &NextTwoHours) -> El {
    const TALLEST: f32 = 46.0;
    const LEAST: f32 = 7.0;
    const WIDE: f32 = 13.0;
    let bar = |quarter: usize, share: ZeroToOne| {
        let name = format!("quarter {quarter}");
        if share > 0.0 {
            let bar = el().size(WIDE, (share * TALLEST).max(LEAST));
            CALM_BRUSH.paint(bar, &name, Surface::filled(look.colours.page))
        } else {
            el().w(WIDE).child(BRUSH.rule(&name, look.colours.page.into()))
        }
    };
    let within = look.within_a_card();
    look.card(&soon.sentence, look.colours.brushed)
        .child(look.poster.tell_within(within, &soon.sentence, Size::new(28.0, 31.0, 400.0), look.colours.page))
        .child(bars_by_quarter(soon, TALLEST, bar).mt(6.0))
        .child(names_of_the_half_hours(soon, within, Print::new(look.caption, CAPTION), look.colours.page))
}

const DAY: Size = Size::new(15.0, 18.0, 500.0);
const HIGH: Size = Size::new(31.0, 33.0, 400.0);
const LOW: Size = Size::new(16.0, 18.0, 500.0);
const RAIN: Size = Size::new(14.0, 18.0, 600.0);

struct Slice {
    left: f32,
    wide: f32,
    tall: f32,
    zoom: f32,
    unseen: f32,
    page: Rgb,
}

fn slice_of_the_roofs(report: &Report, index: usize, roofs: &Pixels, slice: Slice) -> El {
    const TIMES_THE_SUN: f32 = 0.5;
    const TOP_OF_THE_SUN_S_SKY: f32 = 152.0;
    let Slice { left, wide, tall, zoom, unseen, page } = slice;
    let sight = Sight::of_day(report.forecast, &report.days[index]);
    let window = Window {
        size: [wide, tall],
        zoom,
        seen_from: [street::X_ABOVE_THE_ROAD - wide / zoom / 2.0, TOP_OF_THE_SUN_S_SKY + unseen * 0.4],
        drawn_from: [left / zoom, unseen],
        times_the_sun: TIMES_THE_SUN,
        has_streaks: false,
        drawing: roofs,
        temperature: None,
        is_moving: false,
    };
    let around = CALM_BRUSH.without_dry_hairs().page_around_a_picture(report.short_name(index), page.into());
    el().size(wide, tall).child(street::view(&sight, window)).child(around)
}

pub fn week(look: &Look, report: &Report, scenery: &Scenery) -> El {
    const BETWEEN: f32 = 3.0;
    const TALL: f32 = 226.0;
    const TALLEST: f32 = 380.0;
    const HILLS_IN_THE_DRAWING: f32 = 62.0;
    let (days, units) = (&report.days, report.units);
    let roofs = scenery.roofs();
    let count = days.len() as f32;
    let wide = (look.inner() - BETWEEN * (count - 1.0)) / count;
    let names = look.caption.widest((0..days.len()).map(|i| report.short_name(i).to_owned()), DAY);
    let highs = look.poster.widest(days.iter().map(|day| units.temp(day.high)), HIGH);
    let rains = look.book.widest(days.iter().map(|day| report.rain_on(day)), RAIN);
    let widest = names.max(highs).max(rains);
    let zoom = look.inner() / (street::WIDE + 3.0);
    if widest > wide {
        return week_in_rows(look, report, &roofs, [names, rains, highs]);
    }
    let tall = (TALL * zoom).min(TALLEST);
    let unseen = (street::TALL_OF_THE_ROOFS - tall / zoom).clamp(0.0, HILLS_IN_THE_DRAWING);
    let days = days.iter().enumerate().map(|(i, day)| {
        let slice = Slice { left: i as f32 * (wide + BETWEEN), wide, tall, zoom, unseen, page: look.colours.page };
        let words = [
            look.caption.say(report.short_name(i), DAY, look.colours.brushed),
            look.poster.say(units.temp(day.high), HIGH, look.colours.brushed),
            look.book.say(units.temp(day.low), LOW, look.colours.quiet),
            look.book.say(report.rain_on(day), RAIN, look.colours.chance_of_rain),
        ];
        let words = col().w_full().pt(5.0).items_center().children(words);
        let column = col().w(wide).child(slice_of_the_roofs(report, i, &roofs, slice)).child(words);
        row_that_opens_a_day(report, i).child(column)
    });
    row().w_full().justify_between().children(days.collect::<Vec<_>>())
}

fn week_in_rows(look: &Look, report: &Report, roofs: &Pixels, [names, rains, highs]: [f32; 3]) -> El {
    const WIDEST_SLICE: f32 = 64.0;
    const BETWEEN_WORDS: f32 = 10.0;
    const ZOOM: f32 = 0.5;
    let units = report.units;
    let lows = look.book.widest(report.days.iter().map(|day| units.temp(day.low)), LOW);
    let room = look.inner() - names.max(rains) - highs - lows - 3.0 * BETWEEN_WORDS;
    let wide = room.min(WIDEST_SLICE);
    let tall = (look.caption.height(DAY) + look.book.height(RAIN) + 12.0).max(64.0);
    let days = report.days.iter().enumerate().map(|(i, day)| {
        let step = (street::WIDE - wide / ZOOM) * ZOOM / report.days.len() as f32;
        let slice = Slice { left: i as f32 * step, wide, tall, zoom: ZOOM, unseen: 0.0, page: look.colours.page };
        let slice = (wide > 24.0).then(|| slice_of_the_roofs(report, i, roofs, slice));
        let words = col()
            .grow(1.0)
            .child(look.caption.say(report.short_name(i), DAY, look.colours.brushed))
            .child(look.book.say(report.rain_on(day), RAIN, look.colours.chance_of_rain));
        row_that_opens_a_day(report, i)
            .w_full()
            .h(tall)
            .gap(BETWEEN_WORDS)
            .items_center()
            .children(slice)
            .child(words)
            .child(look.book.say(units.temp(day.low), LOW, look.colours.quiet))
            .child(row().w(highs).justify_end().child(look.poster.say(
                units.temp(day.high),
                HIGH,
                look.colours.brushed,
            )))
    });
    col().w_full().gap(3.0).children(days.collect::<Vec<_>>())
}
