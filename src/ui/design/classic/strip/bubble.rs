use crate::report::{Fall, Report};
use crate::ui::app::State;
use crate::ui::design::classic::marks::{GLIDE, SIZE, SQUARE_WHOSE_CORNER_IS_THE_ARROW as ARROW};
use crate::ui::palette::{WHITE, rgb};
use crate::ui::parts::{FeltPress, print};
use crate::ui::tide::{Card, Edge, RADIUS, Tide};
use crate::weather::Hour;
use rune::{Cx, El, Transition, col, el, row};
use std::f32::consts::FRAC_PI_4;

const FACTS_IN_A_ROW: f32 = 5.0;
const SPACE_AT_THE_SIDES: f32 = 12.0;

pub fn view(s: &State) -> El {
    let marks = &s.classic.marks;
    let details = marks.details.view("details", move |s: &State, cx: &mut Cx<State>| {
        let is_moving = !cx.is_reduced_motion();
        let Some(report) = s.report() else { return el() };
        let hour = s.hour.and_then(|time| report.forecast.hours.iter().find(|hour| hour.time == time));
        hour.map_or_else(el, |hour| details(s, &report, hour, is_moving))
    });
    let arrow = el()
        .size(ARROW, ARROW)
        .radius(3.0)
        .rotate(FRAC_PI_4)
        .live_fill(&marks.arrow_color)
        .live_offset(marks.arrow_along_its_edge.smooth(GLIDE));
    let casts_the_shadow_under_the_card = Tide::Rain.color();
    let bubble = el()
        .key("bubble")
        .size(SIZE[0], SIZE[1])
        .radius(RADIUS)
        .fill(casts_the_shadow_under_the_card.into())
        .shadow(6.0, 22.0, rgb(0).alpha(0.3))
        .role("button")
        .label("Close the details")
        .tap(|s, _| s.hour = None)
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
    let content = col()
        .size(SIZE[0], SIZE[1])
        .px(SPACE_AT_THE_SIDES)
        .pt(8.0)
        .gap(12.0)
        .child(fall_and_sky(report, hour, fall))
        .child(facts(report, hour));
    el().size(SIZE[0], SIZE[1])
        .child(card(s, Tide::of(hour, report.is_dark(hour)), hour, depth, is_moving).absolute(0.0, 0.0))
        .child(content)
}

fn quiet(words: impl Into<String>, size: f32) -> El {
    print(words, size, 400.0, WHITE.alpha(0.75))
}

fn fall_and_sky(report: &Report, hour: &Hour, Fall { is_snow, amount_with_unit, chance }: Fall) -> El {
    let what = quiet(if is_snow { "snow" } else { "rain" }, 11.0);
    let (big, small) = match chance {
        Some(chance) => (chance, col().child(what).child(print(amount_with_unit, 11.0, 600.0, WHITE))),
        None => (amount_with_unit, col().child(what)),
    };
    let sky = col()
        .items_end()
        .child(quiet(hour.sky.name(), 11.0))
        .children(hour.margin.map(|margin| quiet(report.units.margin(margin), 11.0)));
    row().w_full().items_center().gap(6.0).child(print(big, 30.0, 700.0, WHITE)).child(small.grow(1.0)).child(sky)
}

fn facts(report: &Report, hour: &Hour) -> El {
    let fact = |(name, value): (&'static str, String)| {
        col()
            .w((SIZE[0] - 2.0 * SPACE_AT_THE_SIDES) / FACTS_IN_A_ROW)
            .items_center()
            .child(print(value, 12.5, 700.0, WHITE))
            .child(quiet(name, 9.5))
    };
    row().w_full().children(report.facts_of(hour).into_iter().map(fact))
}

fn card(s: &State, tide: Tide, hour: &Hour, depth: f32, is_moving: bool) -> El {
    let marks = &s.classic.marks;
    let chance = hour.chance.unwrap_or(0.0).clamp(0.0, 1.0);
    {
        let mut blend = marks.blend.borrow_mut();
        blend.edge_the_arrow_points_out_of = if s.classic.above { Edge::Bottom } else { Edge::Top };
        blend.aim(Card::new(tide, chance, depth), is_moving);
    }
    marks.show_card();
    marks.blend.borrow().draw(&marks.share, SIZE, is_moving)
}
