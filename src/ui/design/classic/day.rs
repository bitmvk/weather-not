use super::colours::Colours;
use super::home::{fact, grid};
use super::sheet::{self, LIP, Sheet};
use super::{SIDE, strip, with_a_hyphen_as_a_large_minus_leaves_a_hole};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::page_of_a_day;
use crate::ui::design::scroll::Scroll;
use crate::ui::design::{button_that_leaves_the_day, tab_of_a_day};
use crate::ui::palette::Paper;
use crate::ui::parts::{Icon, family, print, sky_icon_in, style};
use crate::ui::sky::Look;
use crate::units::Celsius;
use rune::{Color, Curve, Cx, Easing, Edge, El, Transition, col, el, row, text};

const CALENDAR: f32 = 68.0;
const HERO: f32 = 262.0 + LIP;

pub fn view(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let day = &report.days[index];
    let paper = Paper::of(&s.appearance_on_screen());
    let look = Look::of_day(report.place, report.forecast, day).over(paper);
    let colours = Colours::under(&look, paper);
    let [top, _, bottom, _] = cx.safe_area();
    let (width, height) = cx.window_size();
    let room = [6.0, height - top - CALENDAR - bottom.max(6.0) - 6.0];
    let sheet = Sheet {
        scroll: Scroll::Day,
        width,
        y_on_screen: top + CALENDAR,
        start_of_the_hours: HERO,
        visible_from_top_to_bottom: room,
        is_covered: false,
    };
    let hours = strip::view(s, report, report.forecast.hours_of(day), "Hour by hour", colours, sheet);
    let details = grid(&report.details_of(day), &colours);
    let rest = col().w_full().fill(colours.ground.into()).pb(bottom + 32.0).child(details);
    let at_once_so_the_sky_never_shines_through_two_days = Curve::tween(0.01, Easing::EASE_OUT);
    let old_day_fades = Curve::tween(0.2, Easing::EASE_OUT);
    let content = col()
        .key(format!("day{}", day.start))
        .transition(Transition::opacity())
        .transition_motion(at_once_so_the_sky_never_shines_through_two_days, old_day_fades)
        .w_full()
        .child(hero(report, index, &look, &colours, width))
        .child(hours.view)
        .child(rest)
        .child(hours.bubble_that_reaches_past_the_hours);
    let below = sheet::view(s, sheet, &look, &colours, !cx.is_reduced_motion(), content);
    page_of_a_day(el()).transition(Transition::move_edge(Edge::Trailing).fade_last(0.01)).child(
        col()
            .w_full()
            .h_full()
            .child(calendar(report, index, &colours, top))
            .child(el().w_full().grow(1.0).min_h(0.0).child(below)),
    )
}

fn calendar(report: &Report, shown: usize, colours: &Colours, top: f32) -> El {
    let back =
        button_that_leaves_the_day(el().size(52.0, 52.0)).press_scale(0.9).child(Icon::Back.draw(24.0, colours.ink));
    row()
        .w_full()
        .h(top + CALENDAR)
        .pt(top)
        .pr(10.0)
        .items_center()
        .fill(colours.calendar.into())
        .child(back)
        .children((0..report.days.len()).map(|i| day_of_the_calendar(report, i, i == shown, colours)))
}

fn day_of_the_calendar(report: &Report, index: usize, is_shown: bool, colours: &Colours) -> El {
    let (fill, ink) =
        if is_shown { (colours.ink.alpha(1.0), colours.ground) } else { (colours.ink.alpha(0.0), colours.ink) };
    let number = report.zone.day_of_the_month(report.days[index].noon()).to_string();
    tab_of_a_day(report, index, is_shown)
        .h(52.0)
        .radius(16.0)
        .fill(fill)
        .press_scale(0.94)
        .child(print(&report.day_name(index)[..3], 12.5, 500.0, ink.alpha(0.8)))
        .child(print(number, 17.0, 700.0, ink))
}

fn hero(report: &Report, index: usize, look: &Look, colours: &Colours, width: f32) -> El {
    let (day, ink) = (&report.days[index], look.ink);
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
    let temperature = |temp: Celsius, color: Color| {
        text(with_a_hyphen_as_a_large_minus_leaves_a_hole(&report.units.temp(temp))).font(large).color(color)
    };
    let icon = el().size(64.0, 64.0).radius(20.0).center().fill(colours.ground.alpha(0.55)).child(sky_icon_in(
        colours.icons,
        day.sky,
        false,
        44.0,
    ));
    el().size(width, HERO)
        .child(title.absolute(SIDE - 1.0, 22.0))
        .child(icon.absolute(width - SIDE - 64.0, 116.0))
        .child(
            row()
                .gap(12.0)
                .child(temperature(day.high, ink.into()))
                .child(temperature(day.low, colours.faint_on_the_sky(look, 0.62)))
                .absolute(SIDE - 1.0, 118.0),
        )
        .child(facts.absolute(SIDE, 176.0))
}
