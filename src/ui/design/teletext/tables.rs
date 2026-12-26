use super::picture::{bar_from_to, weather};
use super::{BLACK, BLUE, CYAN, Columns, GREEN, Grid, RED, WHITE, YELLOW};
use crate::report::{Detail, FactOfAnHour, Report};
use crate::ui::app::State;
use crate::ui::design::{button_that_closes_the_details, row_that_opens_a_day, row_that_opens_an_hour};
use crate::ui::palette::Rgb;
use crate::ui::parts::wind_arrow;
use crate::weather::forecast::temperatures_of_days;
use crate::weather::{HOUR, Hour};
use rune::{El, col, el, row};

const ROW: f32 = 34.0;
const TITLES: f32 = 30.0;
const RIGHT_EDGE: Columns = 39.0;

const HOUR_SKY: Columns = 8.0;
const HOUR_TEMP: Columns = 17.0;
const HOUR_FEELS: Columns = 23.0;
const HOUR_RAIN: Columns = 30.0;
const HOUR_WIND_ARROW: Columns = 35.0;

fn block_of_a_small_picture(g: Grid) -> f32 {
    g.letter / 6.0
}

fn titles(g: Grid, ending_at: impl IntoIterator<Item = (Columns, &'static str)>) -> El {
    let title = |(column, words): (Columns, &str)| g.up_to(column, g.say(words, GREEN));
    el().w_full().h(TITLES).children(ending_at.into_iter().map(title))
}

pub fn hours(s: &State, g: Grid, report: &Report, hours: &[Hour]) -> El {
    let titles = titles(
        g,
        [(HOUR_TEMP, "Temp"), (HOUR_FEELS, "Feels")]
            .into_iter()
            .chain(report.what_falls_in(hours).map(|rain| (HOUR_RAIN, rain)))
            .chain([(RIGHT_EDGE, report.units.wind_unit())]),
    );
    let mut table = col().key("strip").w_full().pt(4.0).child(titles);
    for hour in hours {
        let is_open = s.hour == Some(hour.time);
        let suns = report.suns(hour.time, hour.time + HOUR).into_iter().map(|sun| {
            let words = g.say(report.words_of(&sun), RED);
            el().key(format!("sun{}", sun.time)).w_full().h(26.0).child(g.from(1.0, words))
        });
        table = table
            .child(row_of_an_hour(g, report, hour, report.rain_of(hour, hours), is_open))
            .children(is_open.then(|| what_a_row_has_no_room_for(g, report, hour)))
            .children(suns);
    }
    table
}

fn row_of_an_hour(g: Grid, report: &Report, hour: &Hour, rain: String, is_open: bool) -> El {
    let (units, name) = (report.units, report.name_of(hour));
    let (temp, feels) = (units.temp(hour.temp), units.temp(hour.feels));
    let (ground, ink): (Rgb, fn(Rgb) -> Rgb) = if is_open { (YELLOW, |_| BLACK) } else { (BLACK, |ink| ink) };
    let picture = weather(hour.sky, report.is_dark(hour), block_of_a_small_picture(g));
    let picture_always_on_black = el().px(3.0).h_full().center().fill(BLACK.into()).child(picture);
    row_that_opens_an_hour(report, hour, is_open)
        .w_full()
        .h(ROW)
        .fill(ground.into())
        .child(g.from(1.0, g.tall(name, ink(YELLOW))))
        .child(g.from(HOUR_SKY, picture_always_on_black))
        .child(g.up_to(HOUR_TEMP, g.tall(temp, ink(WHITE))))
        .child(g.up_to(HOUR_FEELS, g.tall(feels, ink(CYAN))))
        .child(g.up_to(HOUR_RAIN, g.tall(rain, ink(CYAN))))
        .child(g.up_to(HOUR_WIND_ARROW, wind_arrow(hour.wind_from, ink(GREEN))))
        .child(g.up_to(RIGHT_EDGE, g.tall(units.wind(hour.wind), ink(WHITE))))
}

fn what_a_row_has_no_room_for(g: Grid, report: &Report, hour: &Hour) -> El {
    let [sky, fall] = report.sky_and_fall_of(hour);
    let fact = |fact: FactOfAnHour| {
        row().w(g.x(18.0)).gap(g.letter).child(g.say(fact.name_in_short, CYAN)).child(g.say(fact.value, WHITE))
    };
    button_that_closes_the_details()
        .key("details")
        .w_full()
        .px(g.letter)
        .py(10.0)
        .gap(6.0)
        .fill(BLUE.into())
        .child(g.say(sky, YELLOW))
        .child(g.say(fall, WHITE))
        .child(row().w_full().flex_wrap().gaps(g.letter, 4.0).children(report.facts_of(hour).into_iter().map(fact)))
}

pub fn week(g: Grid, report: &Report) -> El {
    const RAIN: Columns = 16.0;
    const LOW: Columns = 21.0;
    let (units, days) = (report.units, &report.days);
    let span = temperatures_of_days(days);
    let rows = days.iter().enumerate().map(|(i, day)| {
        let (low, high) = (units.temp(day.low), units.temp(day.high));
        let bar = bar_from_to(day.low, day.high, span, [g.x(12.0), 16.0]);
        row_that_opens_a_day(report, i)
            .w_full()
            .h(ROW)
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
    let rows = details.iter().map(|Detail { subject, value, note, .. }| {
        let name = subject.name();
        let written = name.chars().count() + value.chars().count() + SPACES;
        let dots = ".".repeat(NAMES_DOTS_AND_VALUES.saturating_sub(written));
        let name = row().gap(g.letter).child(g.say(name, GREEN)).child(g.say(dots, GREEN));
        el().w_full()
            .h(26.0)
            .child(g.from(1.0, name))
            .child(g.up_to(1.0 + NAMES_DOTS_AND_VALUES as f32, g.say(value, WHITE)))
            .child(g.from(28.0, g.say(note, CYAN)))
    });
    col().w_full().py(10.0).children(rows)
}
