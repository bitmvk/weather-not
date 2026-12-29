use super::marks::{ARROW_SQUARE, GLIDE, SIZE};
use crate::report::{FactOfAnHour, Fall, Report};
use crate::ui::app::State;
use crate::ui::design::{button_that_closes_the_details_and_reads_them_aloud, details_of_the_hour};
use crate::ui::palette::{Paper, Rgb, rgb};
use crate::ui::parts::print;
use crate::ui::tide::{Card, RADIUS, Tide};
use crate::weather::Hour;
use rune::{El, Transition, col, el, row};
use std::f32::consts::FRAC_PI_4;

const SPACE_AT_THE_SIDES: f32 = 12.0;

pub fn view(s: &State) -> El {
    let (marks, paper) = (&s.designs.classic.marks, Paper::of(&s.appearance_on_screen()));
    let details =
        details_of_the_hour(s, |s| s.hour, |s, cx, report, hour| details(s, report, hour, !cx.is_reduced_motion()));
    let arrow = el()
        .size(ARROW_SQUARE, ARROW_SQUARE)
        .radius(3.0)
        .rotate(FRAC_PI_4)
        .live_fill(&marks.arrow_color)
        .live_offset(marks.arrow_along_its_edge.smooth(GLIDE));
    let under_the_card_to_cast_its_shadow = Tide::Rain.color(paper);
    let bubble = el()
        .size(SIZE[0], SIZE[1])
        .radius(RADIUS)
        .fill(under_the_card_to_cast_its_shadow.into())
        .shadow(6.0, 22.0, rgb(0).alpha(0.3))
        .live_offset(marks.from_there_to_its_side_of_the_row.smooth(GLIDE))
        .child(el().absolute(0.0, 0.0).live_offset(marks.edge_with_the_arrow.smooth(GLIDE)).child(arrow))
        .child(details.absolute(0.0, 0.0).size(SIZE[0], SIZE[1]));
    el().key("place")
        .absolute(0.0, 0.0)
        .size(SIZE[0], SIZE[1])
        .origin(0.5, 0.0)
        .live_offset(marks.bubble_with_its_top_at_the_row.smooth(GLIDE))
        .transition(Transition::scale(0.85).combined(Transition::opacity()))
        .child(bubble)
}

fn details(s: &State, report: &Report, hour: &Hour, is_moving: bool) -> El {
    let fall = report.fall_in(hour);
    let depth = if fall.is_snow { hour.snow } else { hour.water };
    let chance = hour.chance.unwrap_or(0.0).clamp(0.0, 1.0);
    let (marks, paper) = (&s.designs.classic.marks, Paper::of(&s.appearance_on_screen()));
    {
        let mut blend = marks.blend.borrow_mut();
        blend.side_of_the_row = s.bubble.side_of_the_row;
        blend.aim(Card::new(Tide::of(hour, report.is_dark(hour)), paper, chance, depth), is_moving);
    }
    marks.show_card();
    let card = marks.blend.borrow().draw(&marks.share, SIZE, is_moving);
    let content = col()
        .size(SIZE[0], SIZE[1])
        .px(SPACE_AT_THE_SIDES)
        .pt(8.0)
        .gap(12.0)
        .child(fall_and_sky(report, hour, fall, paper.ink()))
        .child(facts(report, hour, paper.ink()));
    button_that_closes_the_details_and_reads_them_aloud(report, hour)
        .key("bubble")
        .size(SIZE[0], SIZE[1])
        .child(card.absolute(0.0, 0.0))
        .child(content)
}

fn quiet(words: impl Into<String>, size: f32, ink: Rgb) -> El {
    print(words, size, 400.0, ink.alpha(0.75))
}

fn fall_and_sky(report: &Report, hour: &Hour, fall: Fall, ink: Rgb) -> El {
    let what = quiet(fall.name(), 11.0, ink);
    let Fall { amount_with_unit, chance, .. } = fall;
    let (big, small) = match chance {
        Some(chance) => (chance, col().child(what).child(print(amount_with_unit, 11.0, 600.0, ink))),
        None => (amount_with_unit, col().child(what)),
    };
    let sky = col()
        .items_end()
        .child(quiet(hour.sky.name(), 11.0, ink))
        .children(report.likely_range_of(hour).map(|fact| quiet(fact.in_words(), 11.0, ink)));
    row().w_full().items_center().gap(6.0).child(print(big, 30.0, 700.0, ink)).child(small.grow(1.0)).child(sky)
}

fn facts(report: &Report, hour: &Hour, ink: Rgb) -> El {
    const MOST_IN_COLUMNS_OF_ONE_WIDTH: usize = 5;
    const MOST_LETTERS_IN_A_COLUMN: usize = 5;
    let facts = report.facts_of(hour);
    let fits_a_column = |fact: &FactOfAnHour| fact.value.chars().count() <= MOST_LETTERS_IN_A_COLUMN;
    let are_in_columns = facts.len() <= MOST_IN_COLUMNS_OF_ONE_WIDTH && facts.iter().all(fits_a_column);
    let width_of_a_column = (SIZE[0] - 2.0 * SPACE_AT_THE_SIDES) / MOST_IN_COLUMNS_OF_ONE_WIDTH as f32;
    let fact = |fact: FactOfAnHour| {
        let column = if are_in_columns { col().w(width_of_a_column) } else { col() };
        column.items_center().child(print(fact.value, 12.5, 700.0, ink)).child(quiet(fact.name_in_short, 9.5, ink))
    };
    let row = if are_in_columns { row() } else { row().justify_between() };
    row.w_full().children(facts.into_iter().map(fact))
}
