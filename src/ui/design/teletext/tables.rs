use super::picture::{bar_from_to, weather};
use super::{BLACK, BLUE, CYAN, Columns, GREEN, Grid, RED, WHITE, YELLOW};
use crate::report::{Detail, Report, SunEvent};
use crate::ui::app::State;
use crate::ui::palette::Rgb;
use crate::ui::parts::{FeltPress, wind_arrow};
use crate::units::Celsius;
use crate::weather::{HOUR, Hour};
use rune::{El, col, el, row};

const ROW: f32 = 34.0;
const TITLES: f32 = 30.0;
const RIGHT_EDGE: Columns = 39.0;

fn block_of_a_small_picture(g: Grid) -> f32 {
    g.letter / 6.0
}

fn titles(g: Grid, ending_at: impl IntoIterator<Item = (Columns, &'static str)>) -> El {
    let title = |(column, words): (Columns, &str)| g.up_to(column, g.say(words, GREEN));
    el().w_full().h(TITLES).children(ending_at.into_iter().map(title))
}

pub fn hours(s: &State, g: Grid, report: &Report, hours: &[Hour]) -> El {
    let is_wet = hours.iter().any(|hour| hour.wetness() > 0.0);
    let what_falls = if hours.iter().any(Hour::is_snowy) { "Snow" } else { "Rain" };
    let titles = titles(
        g,
        [(HoursColumns::TEMP, "Temp"), (HoursColumns::FEELS, "Feels")]
            .into_iter()
            .chain(is_wet.then_some((HoursColumns::RAIN, what_falls)))
            .chain([(RIGHT_EDGE, report.units.wind_unit())]),
    );
    let mut table = col().key("strip").w_full().pt(4.0).child(titles);
    for hour in hours {
        let is_open = s.hour == Some(hour.time);
        let suns = report.suns(hour.time, hour.time + HOUR);
        table = table
            .child(row_of_an_hour(g, report, hour, report.rain_of(hour, hours), is_open))
            .children(is_open.then(|| what_a_row_has_no_room_for(g, report, hour)))
            .children(suns.into_iter().map(|sun| row_of_the_sun(g, report, sun)));
    }
    table
}

struct HoursColumns;

impl HoursColumns {
    const SKY: Columns = 8.0;
    const TEMP: Columns = 17.0;
    const FEELS: Columns = 23.0;
    const RAIN: Columns = 30.0;
    const WIND_ARROW: Columns = 35.0;
}

fn row_of_an_hour(g: Grid, report: &Report, hour: &Hour, rain: String, is_open: bool) -> El {
    let (time, units, name) = (hour.time, report.units, report.name_of(hour));
    let (temp, feels) = (units.temp(hour.temp), units.temp(hour.feels));
    let (ground, ink): (Rgb, fn(Rgb) -> Rgb) = if is_open { (YELLOW, |_| BLACK) } else { (BLACK, |ink| ink) };
    let picture = weather(hour.sky, report.is_dark(hour), block_of_a_small_picture(g));
    let picture_always_on_black = el().px(3.0).h_full().center().fill(BLACK.into()).child(picture);
    el().key(format!("hour{time}"))
        .w_full()
        .h(ROW)
        .fill(ground.into())
        .role("button")
        .label(format!("{name}, {temp}, feels like {feels}"))
        .expanded(is_open)
        .pick(move |s, _| s.hour = if s.hour == Some(time) { None } else { Some(time) })
        .child(g.from(1.0, g.tall(name, ink(YELLOW))))
        .child(g.from(HoursColumns::SKY, picture_always_on_black))
        .child(g.up_to(HoursColumns::TEMP, g.tall(temp, ink(WHITE))))
        .child(g.up_to(HoursColumns::FEELS, g.tall(feels, ink(CYAN))))
        .child(g.up_to(HoursColumns::RAIN, g.tall(rain, ink(CYAN))))
        .child(g.up_to(HoursColumns::WIND_ARROW, wind_arrow(hour.wind_from, ink(GREEN))))
        .child(g.up_to(RIGHT_EDGE, g.tall(units.wind(hour.wind), ink(WHITE))))
}

fn row_of_the_sun(g: Grid, report: &Report, SunEvent { time, is_sunset }: SunEvent) -> El {
    let what = if is_sunset { "Sunset" } else { "Sunrise" };
    let words = format!("{what} {}", report.units.clock(report.zone.hour(time)));
    el().key(format!("sun{time}")).w_full().h(26.0).child(g.from(1.0, g.say(words, RED)))
}

fn what_a_row_has_no_room_for(g: Grid, report: &Report, hour: &Hour) -> El {
    let fall = report.fall_in(hour);
    let what = if fall.is_snow { "snow" } else { "rain" };
    let chance = fall.chance.map_or(String::new(), |chance| format!(", {chance} chance"));
    let margin = hour.margin.map_or(String::new(), |margin| format!(", {}", report.units.margin(margin)));
    let fact = |(name, value): (&str, String)| {
        row().w(g.x(18.0)).gap(g.letter).child(g.say(name, CYAN)).child(g.say(value, WHITE))
    };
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
        .child(row().w_full().flex_wrap().gaps(g.letter, 4.0).children(report.facts_of(hour).into_iter().map(fact)))
}

pub fn week(g: Grid, report: &Report) -> El {
    const RAIN: Columns = 16.0;
    const LOW: Columns = 21.0;
    let (units, days) = (report.units, &report.days);
    let lowest: Celsius = days.iter().map(|day| day.low).fold(f32::MAX, f32::min);
    let highest: Celsius = days.iter().map(|day| day.high).fold(f32::MIN, f32::max);
    let rows = days.iter().enumerate().map(|(i, day)| {
        let (start, low, high) = (day.start, units.temp(day.low), units.temp(day.high));
        let bar = bar_from_to(day.low, day.high, [lowest, highest], [g.x(12.0), 16.0]);
        el().w_full()
            .h(ROW)
            .role("button")
            .label(format!("{}, {low} to {high}", report.day_name(i)))
            .tap(move |s, _| s.open_day(start))
            .child(g.from(1.0, g.tall(report.short_name(i), YELLOW)))
            .child(g.from(7.0, weather(day.sky, false, block_of_a_small_picture(g))))
            .child(g.up_to(RAIN, g.tall(report.rain_on(day), CYAN)))
            .child(g.up_to(LOW, g.tall(low, CYAN)))
            .child(g.from(LOW + 1.0, bar))
            .child(g.up_to(RIGHT_EDGE, g.tall(high, WHITE)))
    });
    let titles = titles(g, [(RAIN, "Rain"), (LOW, "Low"), (RIGHT_EDGE, "High")]);
    col().w_full().pt(4.0).child(titles).children(rows)
}

pub fn details(g: Grid, details: &[Detail]) -> El {
    const NAMES_DOTS_AND_VALUES: usize = 26;
    const SPACES: usize = 2;
    let rows = details.iter().map(|Detail { value, name, note }| {
        let written = name.chars().count() + value.chars().count() + SPACES;
        let dots = ".".repeat(NAMES_DOTS_AND_VALUES.saturating_sub(written));
        let name = row().gap(g.letter).child(g.say(*name, GREEN)).child(g.say(dots, GREEN));
        el().w_full()
            .h(26.0)
            .child(g.from(1.0, name))
            .child(g.up_to(1.0 + NAMES_DOTS_AND_VALUES as f32, g.say(value, WHITE)))
            .child(g.from(28.0, g.say(note, CYAN)))
    });
    col().w_full().py(10.0).children(rows)
}
