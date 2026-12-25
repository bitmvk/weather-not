//! The pages: the forecast, a day, and what stands there while there is no forecast.

use super::picture::{rain, range, weather};
use super::{BLACK, BLUE, CYAN, GREEN, Grid, RED, WHITE, YELLOW};
use crate::barry::{Scene, Spoken};
use crate::net::Error;
use crate::report::{Detail, Headline, Report, SunEvent, problem};
use crate::ui::app::{Page, State};
use crate::ui::design::{Home, button_that_may_help};
use crate::ui::palette::Rgb;
use crate::ui::parts::{FeltPress, Icon, wind_arrow};
use crate::weather::{Day, HOUR, Hour};
use rune::{Cx, El, ScrollSpec, Tx, col, el, row};

/// How tall a row of double letters is.
const ROW: f32 = 34.0;
/// How tall the buttons at the bottom are.
const BUTTONS: f32 = 50.0;
/// The most letters twice as wide that fit in a row.
const WIDE: usize = 19;

pub fn home(s: &State, cx: &Cx<State>, home: &Home, _: bool) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let g = Grid::new(cx.window_size().0);
    let (key, content) = match home {
        Home::Weather(report) => ("forecast", forecast(s, g, report)),
        Home::WaitingForAForecast(error) => ("forecast", waiting(s, g, *error)),
        Home::AdBreak(ad) => ("break", billboard(g, &ad.said.head, &ad.said.tail)),
    };
    let place = s.place();
    let clock = place.map(|place| {
        let zone = place.zone();
        (format!("{} {}", &zone.weekday(s.now)[..3], zone.date(s.now)), s.units().clock(zone.hour(s.now)))
    });
    let content = col().w_full().pb(bottom + BUTTONS + 24.0).child(content);
    col()
        .w_full()
        .h_full()
        .fill(BLACK.into())
        .pt(top)
        .child(header(g, 100, clock))
        .child(col().key(key).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(content))
}

/// The top row of every page: its number, whose it is, the date and the time.
fn header(g: Grid, number: usize, clock: Option<(String, String)>) -> El {
    let head = el()
        .w_full()
        .h(28.0)
        .child(g.from(1.0, g.say(format!("P{number}"), WHITE)))
        .child(g.from(6.0, g.say("WEATHER NOT", GREEN)));
    let Some((date, time)) = clock else { return head };
    let end = 39.0 - time.chars().count() as f32;
    head.child(g.to(39.0, g.say(time, YELLOW))).child(g.to(end - 1.0, g.say(date, WHITE)))
}

fn forecast(s: &State, g: Grid, report: &Report) -> El {
    let banner = el().w_full().h(48.0).fill(BLUE.into()).child(g.from(1.0, name(g, &report.place.name, YELLOW)));
    let comment = |words: Option<&str>| words.map(|words| col().py(10.0).child(g.tell(words, CYAN)));
    let line = if s.is_fetching() { "Updating".to_owned() } else { report.credit() };
    let foot = el()
        .w_full()
        .min_h(48.0)
        .mt(14.0)
        .role("button")
        .label(format!("{line}. Tap to update."))
        .tap(|s, _| s.refresh(true))
        .child(g.tell(line, GREEN));
    let trouble = s.error.as_ref().map(|error| g.tell(problem(error, report.forecast.source), WHITE));
    col()
        .w_full()
        .child(banner)
        .child(headline(g, report))
        .child(now(g, report))
        .children(report.soon.as_ref().map(|soon| {
            let chart = rain(&soon.millimetres_per_hour_by_quarter, [g.x(38.0), 48.0]);
            let times = ["Now", "+30 min", "+1 hour", "+90 min"].map(|time| el().grow(1.0).child(g.say(time, CYAN)));
            col()
                .w_full()
                .px(g.letter)
                .pb(16.0)
                .gap(6.0)
                .child(g.say(&soon.sentence, GREEN))
                .child(chart)
                .child(row().w_full().children(times))
        }))
        .child(g.band("Next 24 hours", 101, BLUE, WHITE))
        .children(comment(report.about_hours()))
        .child(hours(s, g, report, &report.ahead))
        .child(el().h(20.0))
        .child(g.band("The week", 102, BLUE, WHITE))
        .children(comment(report.about_week()))
        .child(week(g, report))
        .child(el().h(20.0))
        .child(g.band("Right now", 103, BLUE, WHITE))
        .child(details(g, &report.details()))
        .children(trouble)
        .child(foot)
}

/// As big as there is room for.
fn name(g: Grid, words: &str, ink: Rgb) -> El {
    if words.chars().count() <= WIDE { g.big(words, 2.0, ink) } else { g.tall(words, ink) }
}

/// Rows of big letters in changing colours, with a remark under them.
fn words(g: Grid, head: &[String], tail: &str) -> El {
    let rows = head.iter().enumerate().map(|(i, row)| name(g, row, if i % 2 == 0 { WHITE } else { YELLOW }));
    col()
        .w_full()
        .pt(18.0)
        .pb(16.0)
        .gap(12.0)
        .child(col().px(g.letter).gap(4.0).children(rows))
        .child(g.tell(tail, CYAN))
        .label(format!("{} {tail}", head.join(" ")))
}

fn headline(g: Grid, report: &Report) -> El {
    let red = |title: &str| {
        let sign = col().w_full().px(g.letter).py(12.0).gap(6.0).fill(RED.into()).role("button");
        sign.tap(|s, _| s.open(Page::Alerts)).child(g.tall(title, WHITE).wrap().w_full())
    };
    match report.headline() {
        Headline::Warning { title, remark: advice } => col()
            .w_full()
            .child(red(title).label(format!("{title}. {advice}")))
            .child(col().py(16.0).child(g.tell(advice, WHITE))),
        Headline::Barry { rows: head, remark: tail } => col()
            .w_full()
            .child(words(g, head, tail))
            .children(report.advisory().map(|alert| red(&alert.title).label(alert.title.clone()))),
    }
}

/// A picture of the weather, the temperature, and what goes with it.
fn now(g: Grid, report: &Report) -> El {
    let (units, now) = (report.units, &report.now);
    let block = g.letter * 0.5;
    let temp = units.temp(now.temp);
    // Frost and American heat take one more letter.
    let times = if temp.chars().count() > 3 { 3.0 } else { 4.0 };
    let fact =
        |what: &str, value: String, ink: Rgb| row().gap(g.letter).child(g.say(what, GREEN)).child(g.say(value, ink));
    let wind = units.wind_with_unit(now.wind);
    let facts = col()
        .gap(3.0)
        .child(fact("Feels", units.temp(now.feels), WHITE))
        .child(fact("High ", units.temp(report.high), YELLOW))
        .child(fact("Low  ", units.temp(report.low), CYAN))
        .child(fact("Wind ", wind, WHITE).child(wind_arrow(now.wind_from, WHITE)));
    row()
        .w_full()
        .h(112.0)
        .px(g.letter)
        .gap(g.letter)
        .items_center()
        .child(weather(now.sky, report.sun.is_down(), block))
        .child(el().grow(1.0).items_center().justify_center().child(g.big(&temp, times, WHITE)))
        .child(facts)
}

/// A table of hours. The one that was tapped has its details under it.
fn hours(s: &State, g: Grid, report: &Report, hours: &[Hour]) -> El {
    let units = report.units;
    let head = |column: f32, words: &str| g.to(column, g.say(words, GREEN));
    let is_wet = hours.iter().any(|hour| hour.wetness() > 0.0);
    let is_snow = hours.iter().any(|hour| hour.snow >= 0.1);
    let titles = el()
        .w_full()
        .h(30.0)
        .child(head(17.0, "Temp"))
        .child(head(23.0, "Feels"))
        .children(is_wet.then(|| head(30.0, if is_snow { "Snow" } else { "Rain" })))
        .child(head(39.0, units.wind_unit()));
    let mut table = col().key("strip").w_full().pt(4.0).child(titles);
    for hour in hours {
        let time = hour.time;
        let is_open = s.hour == Some(time);
        // The picked row is turned inside out.
        let ink = |ink: Rgb| if is_open { BLACK } else { ink };
        let (name, rain) = (report.name_of(hour), report.rain_of(hour, hours));
        let label = format!("{name}, {}, feels like {}", units.temp(hour.temp), units.temp(hour.feels));
        // The picture has colours of its own, so it keeps its ground.
        let sky = weather(hour.sky, report.is_dark(hour), g.letter / 6.0);
        let sky = el().px(3.0).h_full().center().fill(BLACK.into()).child(sky);
        let line = el()
            .key(format!("hour{time}"))
            .w_full()
            .h(ROW)
            .fill(if is_open { YELLOW } else { BLACK }.into())
            .role("button")
            .label(label)
            .expanded(is_open)
            .pick(move |s, _| s.hour = if s.hour == Some(time) { None } else { Some(time) })
            .child(g.from(1.0, g.tall(name, ink(YELLOW))))
            .child(g.from(8.0, sky))
            .child(g.to(17.0, g.tall(units.temp(hour.temp), ink(WHITE))))
            .child(g.to(23.0, g.tall(units.temp(hour.feels), ink(CYAN))))
            .child(g.to(30.0, g.tall(rain, ink(CYAN))))
            .child(g.to(35.0, wind_arrow(hour.wind_from, ink(GREEN))))
            .child(g.to(39.0, g.tall(units.wind(hour.wind), ink(WHITE))));
        table = table.child(line).children(is_open.then(|| facts(g, report, hour)));
        for SunEvent { time: at, is_sunset: sets } in report.suns(time, time + HOUR) {
            let words = format!("{} {}", if sets { "Sunset" } else { "Sunrise" }, units.clock(report.zone.hour(at)));
            table = table.child(el().key(format!("sun{at}")).w_full().h(26.0).child(g.from(1.0, g.say(words, RED))));
        }
    }
    table
}

/// What a row has no room for.
fn facts(g: Grid, report: &Report, hour: &Hour) -> El {
    let fall = report.fall_in(hour);
    let what = if fall.is_snow { "snow" } else { "rain" };
    let chance = fall.chance.map_or(String::new(), |chance| format!(", {chance} chance"));
    let margin = hour.margin.map_or(String::new(), |margin| format!(", {}", report.units.margin(margin)));
    let pairs = report
        .facts_of(hour)
        .into_iter()
        .map(|(name, value)| row().w(g.x(18.0)).gap(g.letter).child(g.say(name, CYAN)).child(g.say(value, WHITE)));
    col()
        .key("details")
        .w_full()
        .px(g.letter)
        .py(10.0)
        .gap(6.0)
        .fill(BLUE.into())
        .role("button")
        .label("Close the details")
        .tap(|s, _| s.hour = None)
        .child(g.say(format!("{}{margin}", hour.sky.name()), YELLOW))
        .child(g.say(format!("{} of {what}{chance}", fall.amount_with_unit), WHITE))
        .child(row().w_full().flex_wrap().gaps(g.letter, 4.0).children(pairs))
}

fn week(g: Grid, report: &Report) -> El {
    let (units, days) = (report.units, &report.days);
    let ends = [
        days.iter().map(|day| day.low).fold(f32::MAX, f32::min),
        days.iter().map(|day| day.high).fold(f32::MIN, f32::max),
    ];
    let head = |column: f32, words: &str| g.to(column, g.say(words, GREEN));
    let titles = el().w_full().h(30.0).child(head(16.0, "Rain")).child(head(21.0, "Low")).child(head(39.0, "High"));
    let rows = days.iter().enumerate().map(|(i, day)| {
        let start = day.start;
        el().w_full()
            .h(ROW)
            .role("button")
            .label(format!("{}, {} to {}", report.day_name(i), units.temp(day.low), units.temp(day.high)))
            .tap(move |s, _| s.open_day(start))
            .child(g.from(1.0, g.tall(report.short_name(i), YELLOW)))
            .child(g.from(7.0, weather(day.sky, false, g.letter / 6.0)))
            .child(g.to(16.0, g.tall(report.rain_on(day), CYAN)))
            .child(g.to(21.0, g.tall(units.temp(day.low), CYAN)))
            .child(g.from(22.0, range(day.low, day.high, ends, [g.x(12.0), 16.0])))
            .child(g.to(39.0, g.tall(units.temp(day.high), WHITE)))
    });
    col().w_full().pt(4.0).child(titles).children(rows)
}

/// A list with dots from each name to its value.
fn details(g: Grid, details: &[Detail]) -> El {
    let rows = details.iter().map(|Detail { value, name, note }| {
        let used = name.chars().count() + value.chars().count();
        let dots = ".".repeat(26_usize.saturating_sub(used + 2));
        el().w_full()
            .h(26.0)
            .child(g.from(1.0, row().gap(g.letter).child(g.say(*name, GREEN)).child(g.say(dots, GREEN))))
            .child(g.to(27.0, g.say(value, WHITE)))
            .child(g.from(28.0, g.say(note, CYAN)))
    });
    col().w_full().py(10.0).children(rows)
}

fn waiting(s: &State, g: Grid, error: Option<&Error>) -> El {
    let help = error.map(|error| {
        col()
            .w_full()
            .gap(16.0)
            .child(g.tell(problem(error, s.settings.source), WHITE))
            .child(el().w_full().px(g.letter).child(button_that_may_help(s, error)))
    });
    let banner = el().w_full().h(48.0).fill(BLUE.into()).child(g.from(1.0, name(g, "Please stand by", YELLOW)));
    col().w_full().child(banner).child(words(g, &s.desk.script.head, &s.desk.script.tail)).children(help)
}

/// The ad break: a page nobody has bought.
fn billboard(g: Grid, head: &[String], tail: &str) -> El {
    let banner = el().w_full().h(48.0).fill(BLUE.into()).child(g.from(1.0, name(g, "Advertisement", YELLOW)));
    let sign = col()
        .w_full()
        .h(150.0)
        .center()
        .gap(6.0)
        .fill(YELLOW.into())
        .child(g.big("YOUR AD", 3.0, BLACK))
        .child(g.big("HERE", 3.0, RED));
    col().w_full().child(banner).child(words(g, head, tail)).child(el().w_full().px(g.letter).child(sign))
}

/// One of Barry's lines by itself.
pub fn line(_: &State, cx: &Cx<State>, scene: Scene, spoken: &Spoken) -> El {
    let g = Grid::new(cx.window_size().0);
    col()
        .w_full()
        .h_full()
        .fill(BLACK.into())
        .pt(cx.safe_area()[0] + 64.0)
        .child(g.band(scene.name(), 100, BLUE, YELLOW))
        .child(words(g, &spoken.head, &spoken.tail))
}

/// The page of one day, with the days to step between under its top row.
pub fn day(s: &State, cx: &Cx<State>, report: &Report, index: usize) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let g = Grid::new(cx.window_size().0);
    let day: &Day = &report.days[index];
    let units = report.units;
    let tabs = report.days.iter().enumerate().map(|(i, day)| {
        let start = day.start;
        let (ground, ink) = if i == index { (YELLOW, BLACK) } else { (BLUE, WHITE) };
        el().grow(1.0)
            .flex_basis(0.0)
            .h(44.0)
            .center()
            .fill(ground.into())
            .role("tab")
            .checked(i == index)
            .label(format!("{}, {}", report.day_name(i), report.date_of(i)))
            .pick(move |s, _| s.open_day(start))
            .child(g.say(&report.day_name(i)[..2], ink))
    });
    let back = el()
        .size(g.x(6.0), 44.0)
        .center()
        .fill(RED.into())
        .role("button")
        .label("Back to now")
        .tap(|s, _| {
            s.leave_the_day();
        })
        .child(Icon::Back.draw(20.0, WHITE));
    let title = el()
        .w_full()
        .h(48.0)
        .mt(8.0)
        .child(g.from(1.0, g.big(report.day_name(index), 2.0, YELLOW)))
        .child(g.to(39.0, g.say(report.away(index), CYAN)));
    let fact = |words: String| g.say(words, WHITE);
    let reading = row()
        .w_full()
        .h(84.0)
        .px(g.letter)
        .gap(g.letter * 2.0)
        .items_center()
        .child(weather(day.sky, false, g.letter * 0.5))
        .child(g.big(units.temp(day.high), 3.0, WHITE))
        .child(g.big(units.temp(day.low), 2.0, CYAN));
    let facts = col()
        .px(g.letter)
        .pt(6.0)
        .pb(18.0)
        .gap(4.0)
        .child(fact(report.fall_on(day)))
        .child(fact(report.wind(day.wind, day.wind_from)))
        .child(fact(report.sun_on(day)));
    let content = col()
        .key(format!("day{}", day.start))
        .w_full()
        .pb(bottom + 32.0)
        .child(title)
        .child(reading)
        .child(facts)
        .child(g.band("Hour by hour", 211 + index, BLUE, WHITE))
        .child(hours(s, g, report, report.hours_of(day)))
        .child(el().h(20.0))
        .child(g.band("The day", 221 + index, BLUE, WHITE))
        .child(details(g, &report.details_of(day)));
    let clock = (report.date_of(index), units.clock(report.zone.hour(report.time)));
    col()
        .key("day page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(BLACK.into())
        .pt(top)
        .child(header(g, 201 + index, Some(clock)))
        .child(row().w_full().gap(2.0).child(back).children(tabs))
        .child(col().key("day").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(content))
}

/// The coloured buttons of the remote control. Swiping them changes the city.
pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let bottom = cx.safe_area()[2];
    let g = Grid::new(cx.window_size().0);
    let city = s.place().map_or("City", |place| place.name.as_str());
    let button = |words: &str, label: String, ground: Rgb, ink: Rgb, press: fn(&mut State, &mut Tx)| {
        let button = el().h_full().px(g.letter).center().fill(ground.into()).role("button").label(label);
        button.tap(press).child(g.say(words, ink).shrink().truncate())
    };
    row()
        .key("bar")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(bottom + BUTTONS)
        .pb(bottom)
        .gap(2.0)
        .fill(BLACK.into())
        .claims_drag_axis(true)
        .on_drag(State::swipe_bar)
        .child(button("Settings", "Settings".into(), RED, WHITE, |s, _| s.open(Page::Settings)))
        .child(
            button(city, format!("{city}. Choose a city."), GREEN, BLACK, |s, _| s.open_cities()).grow(1.0).min_w(0.0),
        )
        .child(button("Map", "Open the map".into(), YELLOW, BLACK, |s, _| s.open_map()).w(g.x(9.0)))
}
