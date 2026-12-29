use super::inks::Inks;
use super::picture::{on_its_ground, rain, weather};
use super::tables::{details, hours, week};
use super::{BLACK, BLUE, GREEN, Grid, WHITE, YELLOW};
use crate::barry::read_aloud;
use crate::net::Error;
use crate::report::{Headline, NextTwoHours, Report, problem};
use crate::ui::app::State;
use crate::ui::design::scroll::Scroll;
use crate::ui::design::{
    Home, bar_across_the_bottom, button_that_leaves_the_day, button_that_may_help, button_that_updates_and_its_words,
    name_of_the_city, page_of_a_day, severe_sign_that_opens_the_warnings, sign_that_opens_the_warnings, tab_of_a_day,
};
use crate::ui::palette::Rgb;
use crate::ui::parts::{Icon, always_in_its_place, wind_arrow};
use crate::weather::{Alert, Hour, Sky};
use rune::{Cx, El, col, el, row};

const BUTTONS: f32 = 50.0;
const FIRST_PAGE: usize = 100;

pub fn home(s: &State, cx: &Cx<State>, home: &Home, _: bool) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let (g, inks) = (Grid::of_a_page(cx.window_size().0), Inks::on_screen(s));
    let (scroll, content) = match home {
        Home::Weather(report) => (Scroll::Forecast, forecast(s, g, inks, report)),
        Home::WaitingForAForecast(error) => (Scroll::Forecast, waiting(s, cx, g, inks, *error)),
        Home::AdBreak(ad) => (Scroll::AdBreak, page_nobody_has_bought(g, inks, &ad.said.head, &ad.said.tail)),
    };
    let clock = s.place().map(|place| {
        let zone = place.zone();
        let date = format!("{} {}", &zone.weekday(s.now)[..3], zone.date(s.now));
        Clock { date, time: s.units().clock(zone.hour(s.now)) }
    });
    col()
        .w_full()
        .h_full()
        .fill(inks.page.into())
        .pt(top)
        .child(top_row(g, inks, FIRST_PAGE, clock))
        .child(scrolling(scroll, col().w_full().pb(bottom + BUTTONS + 24.0).child(content)))
}

fn scrolling(scroll: Scroll, content: El) -> El {
    scroll.view().grow(1.0).min_h(0.0).child(content)
}

struct Clock {
    date: String,
    time: String,
}

fn top_row(g: Grid, inks: Inks, page_number: usize, clock: Option<Clock>) -> El {
    let row = el()
        .w_full()
        .h(28.0)
        .child(g.from(1.0, g.say(format!("P{page_number}"), inks.words)))
        .child(g.from(6.0, g.say("WEATHER NOT", inks.green)));
    let Some(Clock { date, time }) = clock else { return row };
    let start_of_the_time = 39.0 - time.chars().count() as f32;
    row.child(g.up_to(39.0, g.say(time, inks.yellow))).child(g.up_to(start_of_the_time - 1.0, g.say(date, inks.words)))
}

fn forecast(s: &State, g: Grid, inks: Inks, report: &Report) -> El {
    let gap = || el().h(20.0);
    let trouble = s.error().map(|error| g.tell_across_the_page(problem(error, report.forecast.source), inks.words));
    let (button, words) = button_that_updates_and_its_words(s, report);
    let button = button.min_h(48.0).mt(14.0).child(g.tell_across_the_page(words, inks.green));
    col()
        .w_full()
        .child(banner(g, &report.place.name))
        .child(headline(g, inks, report))
        .child(now(g, inks, report))
        .child(always_in_its_place(report.soon.as_ref().map(|soon| rain_soon(g, inks, soon))))
        .child(g.band("Next 24 hours", 101, BLUE, WHITE))
        .child(hours(s.hour, g, inks, report, &report.ahead))
        .child(gap())
        .child(g.band("The week", 102, BLUE, WHITE))
        .child(week(g, inks, report))
        .child(gap())
        .child(details(g, inks, g.band("Right now", 103, BLUE, WHITE), &report.details()))
        .children(trouble)
        .child(button)
}

fn rain_soon(g: Grid, inks: Inks, soon: &NextTwoHours) -> El {
    let times = ["Now", "+30 min", "+1 hour", "+90 min"].map(|time| el().grow(1.0).child(g.say(time, inks.cyan)));
    col()
        .w_full()
        .px(g.letter)
        .pb(16.0)
        .gap(6.0)
        .child(g.say(&soon.sentence, inks.green))
        .child(rain(inks, &soon.millimetres_per_hour_by_quarter, [g.x(38.0), 48.0]))
        .child(row().w_full().children(times))
}

fn banner(g: Grid, name: &str) -> El {
    el().w_full().h(48.0).fill(BLUE.into()).child(g.from(1.0, as_big_as_fits_a_row(g, name, YELLOW)))
}

fn as_big_as_fits_a_row(g: Grid, words: &str, ink: Rgb) -> El {
    const MOST_LETTERS_TWICE_AS_WIDE: usize = 19;
    if words.chars().count() <= MOST_LETTERS_TWICE_AS_WIDE { g.big(words, 2.0, ink) } else { g.tall(words, ink) }
}

fn words(g: Grid, inks: Inks, head: &[String], tail: &str) -> El {
    let ink = |i: usize| if i.is_multiple_of(2) { inks.words } else { inks.yellow };
    let rows = head.iter().enumerate().map(|(i, row)| as_big_as_fits_a_row(g, row, ink(i)));
    col()
        .w_full()
        .pt(18.0)
        .pb(16.0)
        .gap(12.0)
        .child(col().px(g.letter).gap(4.0).children(rows))
        .child(g.tell_across_the_page(tail, inks.cyan))
        .label(read_aloud(head, tail))
}

fn headline(g: Grid, inks: Inks, report: &Report) -> El {
    let red_sign = |sign: El, title: &str| {
        sign.w_full().px(g.letter).py(12.0).gap(6.0).fill(inks.red.into()).child(g.tall(title, WHITE).wrap().w_full())
    };
    match report.headline() {
        Headline::Warning { title, remark: advice } => col()
            .w_full()
            .child(red_sign(severe_sign_that_opens_the_warnings(col(), title, advice), title))
            .child(col().py(16.0).child(g.tell_across_the_page(advice, inks.words))),
        Headline::Barry { rows, remark } => col().w_full().child(words(g, inks, rows, remark)).children(
            report
                .advisory()
                .map(|Alert { title, .. }| red_sign(sign_that_opens_the_warnings(col(), title.clone()), title)),
        ),
    }
}

fn now(g: Grid, inks: Inks, report: &Report) -> El {
    let (units, now) = (report.units, &report.now);
    let temp = units.temp(now.temp);
    let is_frost_or_american_heat = temp.chars().count() > 3;
    let times = if is_frost_or_american_heat { 3.0 } else { 4.0 };
    let fact = |what: &str, value: String, ink: Rgb| {
        row().gap(g.letter).child(g.say(what, inks.green)).child(g.say(value, ink))
    };
    let wind = fact("Wind ", units.wind_with_unit(now.wind), inks.words).child(wind_arrow(now.wind_from, inks.words));
    let facts = col()
        .gap(3.0)
        .child(fact("Feels", units.temp(now.feels), inks.words))
        .child(fact("High ", units.temp(report.high), inks.yellow))
        .child(fact("Low  ", units.temp(report.low), inks.cyan))
        .child(wind);
    row()
        .w_full()
        .h(112.0)
        .px(g.letter)
        .gap(g.letter)
        .items_center()
        .child(large_picture(g, inks, now.sky, report.sun.is_down()))
        .child(el().grow(1.0).items_center().justify_center().child(g.big(&temp, times, inks.words)))
        .child(facts)
}

fn large_picture(g: Grid, inks: Inks, sky: Sky, is_dark: bool) -> El {
    let block = g.letter * 0.5;
    on_its_ground(inks, weather(sky, is_dark, block), block)
}

fn waiting(s: &State, cx: &Cx<State>, g: Grid, inks: Inks, error: Option<&Error>) -> El {
    let help = error.map(|error| {
        col()
            .w_full()
            .gap(16.0)
            .child(g.tell_across_the_page(problem(error, s.settings.source), inks.words))
            .child(el().w_full().px(g.letter).child(button_that_may_help(&s.theme(cx), error)))
    });
    let script = &s.desk.script;
    col().w_full().child(banner(g, "Please stand by")).child(words(g, inks, &script.head, &script.tail)).children(help)
}

fn page_nobody_has_bought(g: Grid, inks: Inks, head: &[String], tail: &str) -> El {
    let sign = col()
        .w_full()
        .h(150.0)
        .center()
        .gap(6.0)
        .fill(YELLOW.into())
        .child(g.big("YOUR AD", 3.0, BLACK))
        .child(g.big("HERE", 3.0, inks.red));
    col()
        .w_full()
        .child(banner(g, "Advertisement"))
        .child(words(g, inks, head, tail))
        .child(el().w_full().px(g.letter).child(sign))
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let (g, inks) = (Grid::of_a_page(cx.window_size().0), Inks::on_screen(s));
    let (day, units) = (&report.days[index], report.units);
    let title = el()
        .w_full()
        .h(48.0)
        .mt(8.0)
        .child(g.from(1.0, g.big(report.day_name(index), 2.0, inks.yellow)))
        .child(g.up_to(39.0, g.say(report.away(index), inks.cyan)));
    let reading = row()
        .w_full()
        .h(84.0)
        .px(g.letter)
        .gap(g.letter * 2.0)
        .items_center()
        .child(large_picture(g, inks, day.sky, false))
        .child(g.big(units.temp(day.high), 3.0, inks.words))
        .child(g.big(units.temp(day.low), 2.0, inks.cyan));
    let facts = [report.fall_on(day), report.wind(day.wind, day.wind_from), report.sun_on(day)];
    let facts = col().px(g.letter).pt(6.0).pb(18.0).gap(4.0).children(facts.map(|fact| g.say(fact, inks.words)));
    let content = col()
        .key(format!("day{}", day.start))
        .w_full()
        .pb(bottom + 32.0)
        .child(title)
        .child(reading)
        .child(facts)
        .child(g.band("Hour by hour", 211 + index, BLUE, WHITE))
        .child(hours(s.hour, g, inks, report, report.forecast.hours_of(day)))
        .child(el().h(20.0))
        .child(details(g, inks, g.band("The day", 221 + index, BLUE, WHITE), &report.details_of(day)));
    let clock = Clock { date: report.date_of(index), time: units.clock(report.zone.hour(report.time)) };
    page_of_a_day(col())
        .fill(inks.page.into())
        .pt(top)
        .child(top_row(g, inks, 201 + index, Some(clock)))
        .child(back_and_days_to_step_between(g, inks, report, index))
        .child(scrolling(Scroll::Day, content))
}

fn back_and_days_to_step_between(g: Grid, inks: Inks, report: &Report, shown: usize) -> El {
    const HEIGHT: f32 = 44.0;
    let tabs = (0..report.days.len()).map(|i| {
        let (ground, ink) = if i == shown { (YELLOW, BLACK) } else { (BLUE, WHITE) };
        tab_of_a_day(report, i, i == shown).h(HEIGHT).fill(ground.into()).child(g.say(&report.day_name(i)[..2], ink))
    });
    let back = button_that_leaves_the_day(el().size(g.x(6.0), HEIGHT).fill(inks.red.into()))
        .child(Icon::Back.draw(20.0, WHITE));
    row().w_full().gap(2.0).child(back).children(tabs)
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let bottom = cx.safe_area()[2];
    let (g, inks) = (Grid::of_a_page(cx.window_size().0), Inks::on_screen(s));
    let button = |words: &str, ground: Rgb, ink: Rgb| {
        el().px(g.letter).fill(ground.into()).child(g.say(words, ink).shrink().truncate())
    };
    bar_across_the_bottom(
        [
            button("Settings", inks.red, WHITE),
            button(name_of_the_city(s), GREEN, BLACK),
            button("Map", YELLOW, BLACK).w(g.x(9.0)),
        ],
        name_of_the_city(s),
    )
    .h(bottom + BUTTONS)
    .pb(bottom)
    .gap(2.0)
    .fill(inks.page.into())
}

pub fn example_of_the_hours(s: &State, cx: &Cx<State>, report: &Report, of_the_example: &[Hour]) -> El {
    let (g, inks) = (Grid::of_a_page(cx.window_size().0), Inks::on_screen(s));
    el().w_full().fill(inks.page.into()).child(hours(None, g, inks, report, of_the_example))
}
