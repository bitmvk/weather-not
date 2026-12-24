//! The page of one day of the week. It has its own sky, that day's at noon, and no Barry: a
//! calendar across the top and the day's name in print say that this is not now.

use super::home::grid;
use super::sheet::{self, LIP, Sheet};
use super::{SIDE, strip};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::parts::{Icon, Press, family, print, sky_icon, style};
use crate::ui::sky::Look;
use rune::{Curve, Cx, Easing, Edge, El, Transition, col, el, row};

/// Height of the calendar.
const CALENDAR: f32 = 68.0;

pub fn view(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let day = &report.days[index];
    let look = Look::of_day(report.place, report.forecast, day);

    let [top, _, bottom, _] = cx.safe_area();
    let (width, height) = cx.window_size();
    let tall = top + CALENDAR;
    let mut sheet =
        Sheet { key: "day", width, start: 0.0, room: [6.0, height - tall - bottom.max(6.0) - 6.0], covered: false };
    let hero;
    (hero, sheet.start) = self::hero(report, index, &look, width);
    let hours = strip::view(s, report, Some(day), look.mood, sheet);
    let details = grid(&report.details_of(day));
    let rest = col().w_full().fill(look.mood.foot().into()).pb(bottom + 32.0).child(details);
    let content = col()
        .key(format!("day{}", day.start))
        .w_full()
        // Another day is there at once and the old one fades off it. Were both see-through, the
        // sky would shine through the hours.
        .transition(Transition::opacity())
        .transition_motion(Curve::tween(0.01, Easing::EASE_OUT), Curve::tween(0.2, Easing::EASE_OUT))
        .child(hero)
        .child(hours.view)
        .child(rest)
        .child(hours.bubble);
    let moving = !cx.is_reduced_motion();
    let below = sheet::view(s, sheet, &look, moving, hours.picked, content);
    el().key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(Transition::move_edge(Edge::Trailing).fade_last(0.01))
        .child(
            col()
                .w_full()
                .h_full()
                .child(calendar(s, report, index, look.mood.foot(), top))
                .child(el().w_full().grow(1.0).min_h(0.0).child(below)),
        )
}

/// The way back, and the days to step between.
fn calendar(s: &State, report: &Report, shown: usize, foot: Rgb, top: f32) -> El {
    let days = report.days.iter().enumerate().map(|(i, day)| {
        let (start, name) = (day.start, report.day_name(i));
        let (fill, ink) = if i == shown { (WHITE.alpha(1.0), foot) } else { (WHITE.alpha(0.0), WHITE) };
        let date = report.date_of(i);
        let number = date.split(' ').next().unwrap_or_default().to_owned();
        col()
            .grow(1.0)
            .flex_basis(0.0)
            .h(52.0)
            .center()
            .radius(16.0)
            .fill(fill)
            .role("tab")
            .checked(i == shown)
            .label(format!("{name}, {date}"))
            .press_scale(0.94)
            .pick(move |s, _| s.open_day(start))
            .child(print(&name[..3], 12.5, 500.0, ink.alpha(0.8)))
            .child(print(number, 17.0, 700.0, ink))
    });
    row()
        .w_full()
        .h(top + CALENDAR)
        .pt(top)
        .pr(10.0)
        .items_center()
        .fill(foot.mix(rgb(0), 0.22).into())
        .child(s.theme().icon_button(Icon::Back, "Back to now", |s, _| {
            // Whatever is open on the page goes with it.
            s.hour = None;
            s.back();
        }))
        .children(days)
}

/// The day's name and the main numbers on its sky, and how tall that is.
fn hero(report: &Report, index: usize, look: &Look, width: f32) -> (El, f32) {
    const HEIGHT: f32 = 262.0 + LIP;
    let (units, day, ink) = (report.units, &report.days[index], look.ink());
    let mut name = style(family::PRINT, 50.0, 800.0);
    (name.tracking, name.line_height) = (-1.2, 54.0);
    let title = col().child(rune::text(report.day_name(index)).font(name).color(ink.into())).child(print(
        format!("{}, {}", report.date_of(index), report.away(index)),
        17.0,
        500.0,
        ink,
    ));

    let fact = |words: String| print(words, 15.0, 400.0, ink);
    let facts = col()
        .child(fact(report.fall_on(day)))
        .child(fact(report.wind(day.wind, day.wind_from)))
        .child(fact(report.sun_on(day)));
    let mut temp = style(family::PRINT, 46.0, 600.0);
    (temp.tracking, temp.line_height) = (-1.6, 50.0);
    let big = |celsius: f32, alpha: f32| {
        // A hyphen here: the minus sign leaves a hole at this size.
        rune::text(units.temp(celsius).replace('−', "-")).font(temp).color(ink.alpha(alpha))
    };
    let range = row().gap(12.0).child(big(day.high, 1.0)).child(big(day.low, 0.62));
    let view = el()
        .size(width, HEIGHT)
        .child(title.absolute(SIDE - 1.0, 22.0))
        .child(
            el().absolute(width - SIDE - 64.0, 116.0)
                .size(64.0, 64.0)
                .radius(20.0)
                .center()
                .fill(look.mood.foot().alpha(0.55))
                .child(sky_icon(day.sky, false, 44.0, WHITE)),
        )
        .child(range.absolute(SIDE - 1.0, 118.0))
        .child(facts.absolute(SIDE, 176.0));
    (view, HEIGHT)
}
