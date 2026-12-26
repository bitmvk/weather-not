use super::chart::{Chart, Row, Turn};
use super::look::{BODY, BRUSH, CALM_BRUSH, INK, Look, MARGIN, PAPER, QUIET_ON_INK};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::grouped::Size;
use crate::ui::design::hours_on_a_page::{
    self, BESIDE_THE_SUN, CardOfAnHour, Drawn, Hours, InksOfARow, Print, SUN, WordsOfACard,
};
use crate::ui::design::kept::Kept;
use crate::ui::palette::Rgb;
use crate::ui::theme::Surface;
use crate::weather::Hour;
use rune::{Curve, El, Pixels, Spring, el};

const TEMPERATURE: Size = Size::new(30.0, 32.0, 400.0);
const HEAD: Size = Size::new(14.0, 18.0, 500.0);
const TITLE_OF_A_CARD: Size = Size::new(28.0, 32.0, 400.0);
const LINE_OF_A_FRAME: f32 = 2.5;
const BESIDE_THE_WORDS: f32 = 20.0;
const START_OF_THE_WORDS_OF_A_SUN: f32 = BESIDE_THE_WORDS + SUN + BESIDE_THE_SUN;

pub fn view(s: &State, look: &Look, report: &Report, hours: Hours, kept: &Kept<Chart, Pixels>) -> El {
    const DOT: f32 = 22.0;
    let ground_and_ink = |hour: &Hour| if starts_in_the_dark(report, hour) { [INK, PAPER] } else { [PAPER, INK] };
    let one_ink = |ink: Rgb| InksOfARow { ink, quiet: ink, rain: ink, wind: ink };
    let temperature = Print::new(look.poster, TEMPERATURE);
    let look_of_the_hours = hours_on_a_page::Look {
        width: look.width,
        left: BESIDE_THE_WORDS,
        right: BESIDE_THE_WORDS,
        time: book(look, 500.0),
        temperature,
        time_and_temperature_that_stand_out: [book(look, 600.0), temperature],
        small: book(look, 500.0),
        rain: book(look, 600.0),
        head: Print::new(look.caption, HEAD),
        inks_of_the_heads: one_ink(QUIET_ON_INK),
        inks: &|hour| one_ink(ground_and_ink(hour)[1]),
        above_the_rows: look.caption.height(HEAD) + 6.0,
        below_the_rows: 10.0,
        glide: Curve::Spring(Spring::new(0.24, 0.0)),
        picked: &|[wide, tall], hour| {
            let line = Surface::default().with_an_edge(LINE_OF_A_FRAME, ground_and_ink(hour)[1]);
            let frame = CALM_BRUSH.paint(el().w_full().h_full(), "picked hour", line);
            el().size(wide, tall).px(MARGIN).child(frame)
        },
        dot: &|hour| {
            let [ground, ink] = ground_and_ink(hour);
            CALM_BRUSH.ring(el(), ground.into(), ink.into())
        },
        size_of_the_dot: DOT,
        card: CardOfAnHour {
            look: CALM_BRUSH.paint(el(), "card of an hour", Surface::filled(PAPER).with_an_edge(LINE_OF_A_FRAME, INK)),
            inks: [INK, INK],
            words: WordsOfACard {
                title: Print::new(look.poster, TITLE_OF_A_CARD),
                name: book(look, 500.0),
                value: book(look, 600.0),
            },
        },
    };
    let of_the_rows = hours.hours;
    hours_on_a_page::view(s, look_of_the_hours, report, hours, |drawn| {
        let above = drawn.above_the_rows;
        let chart = chart(look, report, of_the_rows, drawn);
        let pixels = kept.get(&chart, Chart::pixels);
        let around = BRUSH.without_dry_hairs().page_around_a_picture("hours", INK.into());
        let around = el().absolute(MARGIN, above).size(look.inner(), chart.tall).child(around);
        el().child(el().pt(above).child(chart.view(&pixels))).child(around)
    })
}

fn book(look: &Look, weight: f32) -> Print {
    Print::new(look.book, BODY.weighing(weight))
}

fn chart(look: &Look, report: &Report, hours: &[Hour], drawn: Drawn) -> Chart {
    const AROUND_THE_WORDS: f32 = 3.0;
    const AROUND_THE_RAIN: f32 = 6.0;
    let Drawn { columns, rows, line, likely, .. } = drawn;
    let words: Vec<[f32; 2]> = columns
        .at_the_right
        .iter()
        .map(|column| [column.ends_at - column.wide - AROUND_THE_WORDS, column.ends_at + AROUND_THE_WORDS])
        .collect();
    let from_the_first_to_the_last = |words: &[[f32; 2]]| match words {
        [] => [0.0; 2],
        [first, ..] => [first[0], words[words.len() - 1][1]],
    };
    let (nearest_the_line, others) = words.split_at(words.len().min(1));
    let [chance, wind] = [nearest_the_line, others].map(from_the_first_to_the_last);
    let panel = [MARGIN, look.width - MARGIN];
    let where_it_rains = if words.is_empty() { [0.0; 2] } else { [chance[0] - AROUND_THE_RAIN, panel[1] - 4.0] };
    let rows_with_the_suns_below_them = hours.iter().enumerate().flat_map(|(i, hour)| {
        let is_dark = starts_in_the_dark(report, hour);
        let foot = rows.hours[i] + rows.tall;
        let next = rows.hours.get(i + 1).copied().unwrap_or(rows.height);
        let rain = if hour.wetness() > 0.0 { hour.chance.unwrap_or(1.0) } else { 0.0 };
        let sun = (next > foot).then_some(Row { until: next, is_dark, rain: 0.0 });
        [Some(Row { until: foot, is_dark, rain }), sun].into_iter().flatten()
    });
    let turns = hours.windows(2).enumerate().filter_map(|(i, pair)| {
        let [is_dark, will_be_dark] = [&pair[0], &pair[1]].map(|hour| starts_in_the_dark(report, hour));
        let (from, until) = (rows.hours[i] + rows.tall, rows.hours[i + 1]);
        let words = rows.suns.iter().filter(|sun| (from..until).contains(&sun.top)).map(|sun| sun.words.clone());
        let end_of_the_words = START_OF_THE_WORDS_OF_A_SUN + book(look, 500.0).widest(words);
        (is_dark != will_be_dark).then_some(Turn { from, until, end_of_the_words, is_into_the_dark: will_be_dark })
    });
    Chart {
        width: look.width,
        tall: rows.height,
        tall_of_an_hour: rows.tall,
        panel,
        line,
        likely,
        rows: rows_with_the_suns_below_them.collect(),
        turns: turns.collect(),
        where_it_rains,
        chance,
        wind,
    }
}

fn starts_in_the_dark(report: &Report, hour: &Hour) -> bool {
    report.is_between_sunset_and_sunrise(hour.time)
}
