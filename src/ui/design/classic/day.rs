use super::home::{fact, grid};
use super::sheet::{self, LIP, Sheet};
use super::{SIDE, strip, with_a_hyphen_as_a_large_minus_leaves_a_hole};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::parts::{FeltPress, Icon, family, print, sky_icon, style};
use crate::ui::sky::Look;
use crate::units::Celsius;
use rune::{Curve, Cx, Easing, Edge, El, Transition, col, el, row, text};

const CALENDAR: f32 = 68.0;
const HERO: f32 = 262.0 + LIP;

pub fn view(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let day = &report.days[index];
    let look = Look::of_day(report.place, report.forecast, day);
    let [top, _, bottom, _] = cx.safe_area();
    let (width, height) = cx.window_size();
    let room = [6.0, height - top - CALENDAR - bottom.max(6.0) - 6.0];
    let sheet = Sheet { key: "day", width, start_of_the_hours: HERO, visible_from_top_to_bottom: room, covered: false };
    let hours = strip::hours_of_a_day(s, report, day, look.mood, sheet);
    let details = grid(&report.details_of(day));
    let rest = col().w_full().fill(look.mood.foot().into()).pb(bottom + 32.0).child(details);
    let content = is_there_at_once_while_the_old_one_fades(col().key(format!("day{}", day.start)))
        .w_full()
        .child(hero(report, index, &look, width))
        .child(hours.view)
        .child(rest)
        .child(hours.bubble_that_reaches_past_the_hours);
    let below = sheet::view(s, sheet, &look, !cx.is_reduced_motion(), hours.open_row_down_the_page, content);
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

fn is_there_at_once_while_the_old_one_fades(content: El) -> El {
    let so_the_sky_never_shines_through_two_see_through_days = Curve::tween(0.01, Easing::EASE_OUT);
    let old_one = Curve::tween(0.2, Easing::EASE_OUT);
    content
        .transition(Transition::opacity())
        .transition_motion(so_the_sky_never_shines_through_two_see_through_days, old_one)
}

fn calendar(s: &State, report: &Report, shown: usize, foot: Rgb, top: f32) -> El {
    let back = s.theme().icon_button(Icon::Back, "Back to now", |s, _| {
        s.leave_the_day();
    });
    row()
        .w_full()
        .h(top + CALENDAR)
        .pt(top)
        .pr(10.0)
        .items_center()
        .fill(foot.mix(rgb(0), 0.22).into())
        .child(back)
        .children((0..report.days.len()).map(|i| day_of_the_calendar(report, i, i == shown, foot)))
}

fn day_of_the_calendar(report: &Report, index: usize, is_shown: bool, foot: Rgb) -> El {
    let (day, name) = (&report.days[index], report.day_name(index));
    let start = day.start;
    let (fill, ink) = if is_shown { (WHITE.alpha(1.0), foot) } else { (WHITE.alpha(0.0), WHITE) };
    let number = report.zone.day_of_the_month(day.noon()).to_string();
    col()
        .grow(1.0)
        .flex_basis(0.0)
        .h(52.0)
        .center()
        .radius(16.0)
        .fill(fill)
        .role("tab")
        .checked(is_shown)
        .label(format!("{name}, {}", report.date_of(index)))
        .press_scale(0.94)
        .pick(move |s, _| s.open_day(start))
        .child(print(&name[..3], 12.5, 500.0, ink.alpha(0.8)))
        .child(print(number, 17.0, 700.0, ink))
}

fn hero(report: &Report, index: usize, look: &Look, width: f32) -> El {
    let (day, ink) = (&report.days[index], look.ink());
    let mut name = style(family::PRINT, 50.0, 800.0);
    (name.tracking, name.line_height) = (-1.2, 54.0);
    let date = format!("{}, {}", report.date_of(index), report.away(index));
    let title =
        col().child(text(report.day_name(index)).font(name).color(ink.into())).child(print(date, 17.0, 500.0, ink));
    let facts = col()
        .child(fact(report.fall_on(day), ink))
        .child(fact(report.wind(day.wind, day.wind_from), ink))
        .child(fact(report.sun_on(day), ink));
    let mut large = style(family::PRINT, 46.0, 600.0);
    (large.tracking, large.line_height) = (-1.6, 50.0);
    let temperature = |temp: Celsius, alpha: f32| {
        text(with_a_hyphen_as_a_large_minus_leaves_a_hole(&report.units.temp(temp))).font(large).color(ink.alpha(alpha))
    };
    let icon = el()
        .size(64.0, 64.0)
        .radius(20.0)
        .center()
        .fill(look.mood.foot().alpha(0.55))
        .child(sky_icon(day.sky, false, 44.0, WHITE));
    el().size(width, HERO)
        .child(title.absolute(SIDE - 1.0, 22.0))
        .child(icon.absolute(width - SIDE - 64.0, 116.0))
        .child(
            row()
                .gap(12.0)
                .child(temperature(day.high, 1.0))
                .child(temperature(day.low, 0.62))
                .absolute(SIDE - 1.0, 118.0),
        )
        .child(facts.absolute(SIDE, 176.0))
}
