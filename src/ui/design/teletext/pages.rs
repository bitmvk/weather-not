use super::picture::{rain, weather};
use super::tables::{details, hours, week};
use super::{BLACK, BLUE, CYAN, GREEN, Grid, RED, WHITE, YELLOW};
use crate::barry::{Scene, Spoken};
use crate::net::Error;
use crate::report::{Headline, NextTwoHours, Report, problem};
use crate::ui::app::{Page, State};
use crate::ui::design::{Home, button_that_may_help};
use crate::ui::palette::Rgb;
use crate::ui::parts::{FeltPress, Icon, wind_arrow};
use crate::weather::Day;
use rune::{Cx, El, ScrollSpec, Tx, col, el, row};

const BUTTONS: f32 = 50.0;
const FIRST_PAGE: usize = 100;
const PAGES_OF_THE_DAYS: usize = 201;

pub fn home(s: &State, cx: &Cx<State>, home: &Home, _: bool) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let g = Grid::of_a_page(cx.window_size().0);
    let (key, content) = match home {
        Home::Weather(report) => ("forecast", forecast(s, g, report)),
        Home::WaitingForAForecast(error) => ("forecast", waiting(s, g, *error)),
        Home::AdBreak(ad) => ("break", page_nobody_has_bought(g, &ad.said.head, &ad.said.tail)),
    };
    let clock = s.place().map(|place| {
        let zone = place.zone();
        let date = format!("{} {}", &zone.weekday(s.now)[..3], zone.date(s.now));
        Clock { date, time: s.units().clock(zone.hour(s.now)) }
    });
    col()
        .w_full()
        .h_full()
        .fill(BLACK.into())
        .pt(top)
        .child(top_row(g, FIRST_PAGE, clock))
        .child(scrolling(key, col().w_full().pb(bottom + BUTTONS + 24.0).child(content)))
}

fn scrolling(key: &'static str, content: El) -> El {
    col().key(key).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(content)
}

struct Clock {
    date: String,
    time: String,
}

fn top_row(g: Grid, page_number: usize, clock: Option<Clock>) -> El {
    let row = el()
        .w_full()
        .h(28.0)
        .child(g.from(1.0, g.say(format!("P{page_number}"), WHITE)))
        .child(g.from(6.0, g.say("WEATHER NOT", GREEN)));
    let Some(Clock { date, time }) = clock else { return row };
    let start_of_the_time = 39.0 - time.chars().count() as f32;
    row.child(g.up_to(39.0, g.say(time, YELLOW))).child(g.up_to(start_of_the_time - 1.0, g.say(date, WHITE)))
}

fn forecast(s: &State, g: Grid, report: &Report) -> El {
    let comment = |words: &str| col().py(10.0).child(g.tell_across_the_page(words, CYAN));
    let gap = || el().h(20.0);
    let trouble = s.error().map(|error| g.tell_across_the_page(problem(error, report.forecast.source), WHITE));
    col()
        .w_full()
        .child(banner(g, &report.place.name))
        .child(headline(g, report))
        .child(now(g, report))
        .children(report.soon.as_ref().map(|soon| rain_soon(g, soon)))
        .child(g.band("Next 24 hours", 101, BLUE, WHITE))
        .children(report.about_hours().map(comment))
        .child(hours(s, g, report, &report.ahead))
        .child(gap())
        .child(g.band("The week", 102, BLUE, WHITE))
        .children(report.about_week().map(comment))
        .child(week(g, report))
        .child(gap())
        .child(g.band("Right now", 103, BLUE, WHITE))
        .child(details(g, &report.details()))
        .children(trouble)
        .child(credit(s, g, report))
}

fn rain_soon(g: Grid, soon: &NextTwoHours) -> El {
    let times = ["Now", "+30 min", "+1 hour", "+90 min"].map(|time| el().grow(1.0).child(g.say(time, CYAN)));
    col()
        .w_full()
        .px(g.letter)
        .pb(16.0)
        .gap(6.0)
        .child(g.say(&soon.sentence, GREEN))
        .child(rain(&soon.millimetres_per_hour_by_quarter, [g.x(38.0), 48.0]))
        .child(row().w_full().children(times))
}

fn credit(s: &State, g: Grid, report: &Report) -> El {
    let line = if s.is_fetching() { "Updating".to_owned() } else { report.credit() };
    el().w_full()
        .min_h(48.0)
        .mt(14.0)
        .role("button")
        .label(format!("{line}. Tap to update."))
        .tap(|s, _| s.refresh(true))
        .child(g.tell_across_the_page(line, GREEN))
}

fn banner(g: Grid, name: &str) -> El {
    el().w_full().h(48.0).fill(BLUE.into()).child(g.from(1.0, as_big_as_fits_a_row(g, name, YELLOW)))
}

fn as_big_as_fits_a_row(g: Grid, words: &str, ink: Rgb) -> El {
    const MOST_LETTERS_TWICE_AS_WIDE: usize = 19;
    if words.chars().count() <= MOST_LETTERS_TWICE_AS_WIDE { g.big(words, 2.0, ink) } else { g.tall(words, ink) }
}

fn words(g: Grid, head: &[String], tail: &str) -> El {
    let ink = |i: usize| if i.is_multiple_of(2) { WHITE } else { YELLOW };
    let rows = head.iter().enumerate().map(|(i, row)| as_big_as_fits_a_row(g, row, ink(i)));
    col()
        .w_full()
        .pt(18.0)
        .pb(16.0)
        .gap(12.0)
        .child(col().px(g.letter).gap(4.0).children(rows))
        .child(g.tell_across_the_page(tail, CYAN))
        .label(format!("{} {tail}", head.join(" ")))
}

fn headline(g: Grid, report: &Report) -> El {
    let red_sign = |title: &str, label: String| {
        col()
            .w_full()
            .px(g.letter)
            .py(12.0)
            .gap(6.0)
            .fill(RED.into())
            .role("button")
            .tap(|s, _| s.open(Page::Alerts))
            .child(g.tall(title, WHITE).wrap().w_full())
            .label(label)
    };
    match report.headline() {
        Headline::Warning { title, remark: advice } => col()
            .w_full()
            .child(red_sign(title, format!("{title}. {advice}")))
            .child(col().py(16.0).child(g.tell_across_the_page(advice, WHITE))),
        Headline::Barry { rows, remark } => col()
            .w_full()
            .child(words(g, rows, remark))
            .children(report.advisory().map(|alert| red_sign(&alert.title, alert.title.clone()))),
    }
}

fn now(g: Grid, report: &Report) -> El {
    let (units, now) = (report.units, &report.now);
    let temp = units.temp(now.temp);
    let is_frost_or_american_heat = temp.chars().count() > 3;
    let times = if is_frost_or_american_heat { 3.0 } else { 4.0 };
    let fact =
        |what: &str, value: String, ink: Rgb| row().gap(g.letter).child(g.say(what, GREEN)).child(g.say(value, ink));
    let wind = fact("Wind ", units.wind_with_unit(now.wind), WHITE).child(wind_arrow(now.wind_from, WHITE));
    let facts = col()
        .gap(3.0)
        .child(fact("Feels", units.temp(now.feels), WHITE))
        .child(fact("High ", units.temp(report.high), YELLOW))
        .child(fact("Low  ", units.temp(report.low), CYAN))
        .child(wind);
    row()
        .w_full()
        .h(112.0)
        .px(g.letter)
        .gap(g.letter)
        .items_center()
        .child(weather(now.sky, report.sun.is_down(), block_of_a_large_picture(g)))
        .child(el().grow(1.0).items_center().justify_center().child(g.big(&temp, times, WHITE)))
        .child(facts)
}

fn block_of_a_large_picture(g: Grid) -> f32 {
    g.letter * 0.5
}

fn waiting(s: &State, g: Grid, error: Option<&Error>) -> El {
    let help = error.map(|error| {
        col()
            .w_full()
            .gap(16.0)
            .child(g.tell_across_the_page(problem(error, s.settings.source), WHITE))
            .child(el().w_full().px(g.letter).child(button_that_may_help(s, error)))
    });
    let script = &s.desk.script;
    col().w_full().child(banner(g, "Please stand by")).child(words(g, &script.head, &script.tail)).children(help)
}

fn page_nobody_has_bought(g: Grid, head: &[String], tail: &str) -> El {
    let sign = col()
        .w_full()
        .h(150.0)
        .center()
        .gap(6.0)
        .fill(YELLOW.into())
        .child(g.big("YOUR AD", 3.0, BLACK))
        .child(g.big("HERE", 3.0, RED));
    col()
        .w_full()
        .child(banner(g, "Advertisement"))
        .child(words(g, head, tail))
        .child(el().w_full().px(g.letter).child(sign))
}

pub fn line(_: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let g = Grid::of_a_page(cx.window_size().0);
    col()
        .w_full()
        .h_full()
        .fill(BLACK.into())
        .pt(cx.safe_area()[0] + 64.0)
        .child(g.band(scene.name(), FIRST_PAGE, BLUE, YELLOW))
        .child(words(g, &spoken.head, &spoken.tail))
}

pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let g = Grid::of_a_page(cx.window_size().0);
    let day = &report.days[index];
    let content = col()
        .key(format!("day{}", day.start))
        .w_full()
        .pb(bottom + 32.0)
        .child(title_of_a_day(g, report, index))
        .child(reading_of_a_day(g, report, day))
        .child(facts_of_a_day(g, report, day))
        .child(g.band("Hour by hour", 211 + index, BLUE, WHITE))
        .child(hours(s, g, report, report.hours_of(day)))
        .child(el().h(20.0))
        .child(g.band("The day", 221 + index, BLUE, WHITE))
        .child(details(g, &report.details_of(day)));
    let clock = Clock { date: report.date_of(index), time: report.units.clock(report.zone.hour(report.time)) };
    col()
        .key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(BLACK.into())
        .pt(top)
        .child(top_row(g, PAGES_OF_THE_DAYS + index, Some(clock)))
        .child(back_and_days_to_step_between(g, report, index))
        .child(scrolling("day", content))
}

fn back_and_days_to_step_between(g: Grid, report: &Report, shown: usize) -> El {
    const HEIGHT: f32 = 44.0;
    let tabs = report.days.iter().enumerate().map(|(i, day)| {
        let start = day.start;
        let (ground, ink) = if i == shown { (YELLOW, BLACK) } else { (BLUE, WHITE) };
        el().grow(1.0)
            .flex_basis(0.0)
            .h(HEIGHT)
            .center()
            .fill(ground.into())
            .role("tab")
            .checked(i == shown)
            .label(format!("{}, {}", report.day_name(i), report.date_of(i)))
            .pick(move |s, _| s.open_day(start))
            .child(g.say(&report.day_name(i)[..2], ink))
    });
    let back = el()
        .size(g.x(6.0), HEIGHT)
        .center()
        .fill(RED.into())
        .role("button")
        .label("Back to now")
        .tap(|s, _| {
            s.leave_the_day();
        })
        .child(Icon::Back.draw(20.0, WHITE));
    row().w_full().gap(2.0).child(back).children(tabs)
}

fn title_of_a_day(g: Grid, report: &Report, index: usize) -> El {
    el().w_full()
        .h(48.0)
        .mt(8.0)
        .child(g.from(1.0, g.big(report.day_name(index), 2.0, YELLOW)))
        .child(g.up_to(39.0, g.say(report.away(index), CYAN)))
}

fn reading_of_a_day(g: Grid, report: &Report, day: &Day) -> El {
    row()
        .w_full()
        .h(84.0)
        .px(g.letter)
        .gap(g.letter * 2.0)
        .items_center()
        .child(weather(day.sky, false, block_of_a_large_picture(g)))
        .child(g.big(report.units.temp(day.high), 3.0, WHITE))
        .child(g.big(report.units.temp(day.low), 2.0, CYAN))
}

fn facts_of_a_day(g: Grid, report: &Report, day: &Day) -> El {
    let facts = [report.fall_on(day), report.wind(day.wind, day.wind_from), report.sun_on(day)];
    col().px(g.letter).pt(6.0).pb(18.0).gap(4.0).children(facts.map(|fact| g.say(fact, WHITE)))
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let bottom = cx.safe_area()[2];
    let g = Grid::of_a_page(cx.window_size().0);
    let city = s.place().map_or("City", |place| place.name.as_str());
    let button = |words: &str, label: String, ground: Rgb, ink: Rgb, press: fn(&mut State, &mut Tx)| {
        let button = el().h_full().px(g.letter).center().fill(ground.into()).role("button").label(label);
        button.tap(press).child(g.say(words, ink).shrink().truncate())
    };
    let settings = button("Settings", "Settings".into(), RED, WHITE, |s, _| s.open(Page::Settings));
    let cities = button(city, format!("{city}. Choose a city."), GREEN, BLACK, |s, _| s.open_cities());
    let map = button("Map", "Open the map".into(), YELLOW, BLACK, |s, _| s.open_map());
    row()
        .key("bar")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(bottom + BUTTONS)
        .pb(bottom)
        .gap(2.0)
        .fill(BLACK.into())
        .claims_drag_axis(true)
        .on_drag(State::swipe_bar)
        .child(settings)
        .child(cities.grow(1.0).min_w(0.0))
        .child(map.w(g.x(9.0)))
}
