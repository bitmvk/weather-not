use super::chart::{Chart, Row, Turn};
use super::look::{BODY, BRUSH_NEAR_WORDS, CALM_BRUSH, Colours, Look, MARGIN};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::grouped::Size;
use crate::ui::design::hours_on_a_page::{
    self, BehindTheHours, CardOfAnHour, Drawn, Hours, InksOfARow, Print, WordsOfACard,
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
const PAPER_OF_THE_HOURS: &str = "hours";

pub fn view(s: &State, look: &Look, report: &Report, hours: Hours, kept: &Kept<Chart, Pixels>) -> El {
    const DOT: f32 = 22.0;
    let Colours { page, quiet, paper, ink, .. } = look.colours;
    let is_dark = |hour: &&Hour| report.is_between_sunset_and_sunrise(hour.time);
    let starts_of_dark_hours: Vec<_> = hours.hours.iter().filter(is_dark).map(|hour| hour.time).collect();
    let starts_in_the_dark = |hour: &Hour| starts_of_dark_hours.contains(&hour.time);
    let ink_of_the_words = |hour: &Hour| if starts_in_the_dark(hour) { paper } else { ink };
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
        inks_of_the_heads: one_ink(quiet),
        inks: &|hour| one_ink(ink_of_the_words(hour)),
        above_the_rows: look.caption.height(HEAD) + 6.0,
        below_the_rows: 10.0,
        glide: Curve::Spring(Spring::new(0.24, 0.0)),
        picked: &|[wide, tall]| {
            let line = Surface::default().with_an_edge(LINE_OF_A_FRAME, ink);
            let frame = CALM_BRUSH.paint(el().w_full().h_full(), "picked hour", line);
            el().size(wide, tall).px(MARGIN).child(frame)
        },
        dot: CALM_BRUSH.ring(el(), paper.into(), ink.into()),
        size_of_the_dot: DOT,
        card: CardOfAnHour {
            look: BRUSH_NEAR_WORDS.paint(
                el(),
                "card of an hour",
                Surface::filled(paper).with_an_edge(LINE_OF_A_FRAME, ink),
            ),
            inks: [ink, ink],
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
        let chart = chart(look, &starts_in_the_dark, of_the_rows, drawn);
        let pixels = kept.get(&chart, Chart::pixels);
        let around = BRUSH_NEAR_WORDS.page_around_a_picture(PAPER_OF_THE_HOURS, page.into());
        let around = el().absolute(MARGIN, above).size(look.inner(), chart.tall).child(around);
        BehindTheHours {
            picture: el().child(el().pt(above).child(chart.view(&pixels))).child(around),
            marks_on_it: Box::new(move |marks| chart.in_the_ink_of_the_ground_below(marks, &pixels)),
        }
    })
}

fn book(look: &Look, weight: f32) -> Print {
    Print::new(look.book, BODY.weighing(weight))
}

fn chart(look: &Look, starts_in_the_dark: &dyn Fn(&Hour) -> bool, hours: &[Hour], drawn: Drawn) -> Chart {
    const AROUND_THE_RAIN: f32 = 9.0;
    let Drawn { columns, rows, line, likely, end_of_the_suns, .. } = drawn;
    let panel = [MARGIN, look.width - MARGIN];
    let where_it_rains = columns
        .at_the_right
        .first()
        .map_or([0.0; 2], |nearest| [nearest.ends_at - nearest.wide - AROUND_THE_RAIN, panel[1] - 4.0]);
    let rows_with_the_suns_below_them = hours.iter().enumerate().flat_map(|(i, hour)| {
        let is_dark = starts_in_the_dark(hour);
        let foot = rows.hours[i] + rows.tall;
        let next = rows.hours.get(i + 1).copied().unwrap_or(rows.height);
        let rain = if hour.wetness() > 0.0 { hour.chance.unwrap_or(1.0) } else { 0.0 };
        let sun = (next > foot).then_some(Row { until: next, is_dark, rain: 0.0 });
        [Some(Row { until: foot, is_dark, rain }), sun].into_iter().flatten()
    });
    let turns = hours.windows(2).enumerate().filter_map(|(i, pair)| {
        let [is_dark, will_be_dark] = [&pair[0], &pair[1]].map(starts_in_the_dark);
        let (from, until) = (rows.hours[i] + rows.tall, rows.hours[i + 1]);
        (is_dark != will_be_dark).then_some(Turn { from, until, is_into_the_dark: will_be_dark })
    });
    Chart {
        colours: look.colours,
        width: look.width,
        tall: rows.height,
        tall_of_an_hour: rows.tall,
        panel,
        line,
        likely,
        rows: rows_with_the_suns_below_them.collect(),
        turns: turns.collect(),
        end_of_the_words_of_a_turn: end_of_the_suns,
        where_it_rains,
        words_in_the_rain: drawn.words_of_the_facts_in_a_row,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rough_edge_beside_the_hours_leaves_their_words_alone() {
        const FURTHEST_IN: f32 = 7.0;
        const CLEAR_OF_THE_WORDS: f32 = 4.0;
        const { assert!(FURTHEST_IN + CLEAR_OF_THE_WORDS <= BESIDE_THE_WORDS - MARGIN) };
        for wide in [304.0, 344.0, 396.0, 800.0] {
            for tall in (60..6000).step_by(7) {
                let reach = BRUSH_NEAR_WORDS
                    .furthest_in_from_the_left_and_right_of_a_picture(PAPER_OF_THE_HOURS, [wide, tall as f32]);
                assert!(reach <= FURTHEST_IN, "{reach} in from a side of {wide} by {tall}");
            }
        }
    }
}
