use super::inks::Inks;
use super::picture::{bar_from_to, weather};
use super::{BLACK, BLUE, CYAN, Columns, Grid, WHITE, YELLOW};
use crate::report::{self, Detail, FactOfAnHour, Report};
use crate::shown::Fact;
use crate::ui::design::cells::{self, Cell};
use crate::ui::design::{
    button_that_closes_the_details_and_reads_them_aloud, row_that_opens_a_day, row_that_opens_an_hour,
};
use crate::ui::palette::Rgb;
use crate::ui::parts::wind_arrow;
use crate::units::UnixSeconds;
use crate::weather::forecast::temperatures_of_days;
use crate::weather::{HOUR, Hour, Sky};
use rune::{El, col, el, row};

const ROW: f32 = 34.0;
const TITLES: f32 = 30.0;
const RIGHT_EDGE: Columns = 39.0;

const BESIDE_A_PICTURE_IN_A_ROW: f32 = 3.0;
const HOUR_SKY: Columns = 8.0;
const HOUR_TEMP: Columns = 17.0;
const FROM_THE_WIND_TO_ITS_ARROW: Columns = 4.0;

fn block_of_a_small_picture(g: Grid) -> f32 {
    g.letter / 6.0
}

fn picture_in_a_row(g: Grid, inks: Inks, sky: Sky, is_dark: bool) -> El {
    let ground = inks.ground_of_a_picture.unwrap_or(inks.page);
    let picture = weather(sky, is_dark, block_of_a_small_picture(g));
    el().px(BESIDE_A_PICTURE_IN_A_ROW).h_full().center().fill(ground.into()).child(picture)
}

fn titles(g: Grid, inks: Inks, ending_at: impl IntoIterator<Item = (Columns, &'static str)>) -> El {
    let title = |(column, words): (Columns, &str)| g.up_to(column, g.say(words, inks.green));
    el().w_full().h(TITLES).children(ending_at.into_iter().map(title))
}

struct Column {
    is_beside_the_temperature: bool,
    wide: usize,
    ends_at: Columns,
    says: report::Column,
}

impl Column {
    fn not_placed_yet(says: report::Column) -> Column {
        const SPACE: usize = 1;
        let longest = says.values.iter().map(|value| value.chars().count()).max().unwrap_or(0);
        let wide = match says.fact {
            Fact::FeelsLike => 6,
            Fact::ChanceOfRain => 7,
            Fact::Wind => 9,
            _ => longest.max(says.head.chars().count()) + SPACE,
        };
        Column { is_beside_the_temperature: says.fact.sits_beside_the_temperature(), wide, ends_at: RIGHT_EDGE, says }
    }

    fn colour(&self, inks: Inks) -> Rgb {
        if self.is_beside_the_temperature || self.says.fact.is_about_water() { inks.cyan } else { inks.words }
    }
}

struct ColumnsOfTheHours {
    in_the_row: Vec<Column>,
    below_the_row: Vec<Column>,
}

impl ColumnsOfTheHours {
    fn of(report: &Report, hours: &[Hour]) -> ColumnsOfTheHours {
        let mut columns: Vec<Column> = report.columns(hours).into_iter().map(Column::not_placed_yet).collect();
        let (beside, at_the_edge): (Vec<usize>, Vec<usize>) =
            (0..columns.len()).partition(|&i| columns[i].is_beside_the_temperature);
        let room_between = (None, Cell::of(0).taking_the_room_left());
        let cell_of = |i: usize| (Some(i), Cell::of(columns[i].wide));
        let line: Vec<_> =
            beside.into_iter().map(cell_of).chain([room_between]).chain(at_the_edge.into_iter().map(cell_of)).collect();
        let room = (RIGHT_EDGE - HOUR_TEMP) as usize;
        let the_room_between_first = |column: Option<usize>| column;
        let shown = cells::most_by_rank(&line, the_room_between_first, room, 0).shown;
        for (column, [_, end]) in cells::side_by_side(&shown, [0, room]) {
            if let Some(i) = column {
                columns[i].ends_at = HOUR_TEMP + end as Columns;
            }
        }
        let below_the_row = columns.split_off(shown.iter().filter(|(column, _)| column.is_some()).count());
        ColumnsOfTheHours { in_the_row: columns, below_the_row }
    }

    fn titles(&self) -> impl Iterator<Item = (Columns, &'static str)> {
        let columns = self.in_the_row.iter().filter(|column| !column.says.has_nothing_to_say());
        std::iter::once((HOUR_TEMP, "Temp")).chain(columns.map(|column| (column.ends_at, column.says.head)))
    }
}

pub fn hours(open: Option<UnixSeconds>, g: Grid, inks: Inks, report: &Report, hours: &[Hour]) -> El {
    let columns = ColumnsOfTheHours::of(report, hours);
    let mut table = col().key("strip").w_full().pt(4.0).child(titles(g, inks, columns.titles()));
    for (i, hour) in hours.iter().enumerate() {
        let is_open = open == Some(hour.time);
        let suns = report.suns(hour.time, hour.time + HOUR).into_iter().map(|sun| {
            let words = g.say(report.words_of(&sun), inks.red);
            el().key(format!("sun{}", sun.time)).w_full().h(26.0).child(g.from(1.0, words))
        });
        table = table
            .child(row_of_an_hour(g, inks, report, hour, &columns, i, is_open))
            .children(is_open.then(|| what_a_row_has_no_room_for(g, report, hour)))
            .children(suns);
    }
    table
}

fn row_of_an_hour(
    g: Grid,
    inks: Inks,
    report: &Report,
    hour: &Hour,
    columns: &ColumnsOfTheHours,
    i: usize,
    is_open: bool,
) -> El {
    const LINE_BELOW: f32 = 24.0;
    let (name, temp) = (report.name_of(hour), report.units.temp(hour.temp));
    let (ground, ink): (Rgb, fn(Rgb) -> Rgb) = if is_open { (YELLOW, |_| BLACK) } else { (inks.page, |ink| ink) };
    let cells = columns.in_the_row.iter().flat_map(|column| {
        let value = g.up_to(column.ends_at, g.tall(&column.says.values[i], ink(column.colour(inks))));
        let arrow = || {
            let arrow = wind_arrow(hour.wind_from, ink(inks.green));
            g.up_to(column.ends_at - FROM_THE_WIND_TO_ITS_ARROW, arrow)
        };
        std::iter::once(value).chain((column.says.fact == Fact::Wind).then(arrow))
    });
    let row = el()
        .w_full()
        .h(ROW)
        .child(g.from(1.0, g.tall(name, ink(inks.yellow))))
        .child(g.from(HOUR_SKY, picture_in_a_row(g, inks, hour.sky, report.is_dark(hour))))
        .child(g.up_to(HOUR_TEMP, g.tall(temp, ink(inks.words))))
        .children(cells);
    let below = columns.below_the_row.iter().map(|column| {
        let words = g.say(column.says.value_that_needs_no_head(i), ink(column.colour(inks)));
        el().w_full().h(LINE_BELOW).child(g.from(HOUR_SKY, words))
    });
    row_that_opens_an_hour(report, hour, is_open).w_full().flex_wrap().fill(ground.into()).child(row).children(below)
}

fn what_a_row_has_no_room_for(g: Grid, report: &Report, hour: &Hour) -> El {
    let [sky, fall] = report.sky_and_fall_of(hour);
    let fact = |fact: FactOfAnHour| {
        row().w(g.x(18.0)).gap(g.letter).child(g.say(fact.name_in_short, CYAN)).child(g.say(fact.value, WHITE))
    };
    button_that_closes_the_details_and_reads_them_aloud(report, hour)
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

pub fn week(g: Grid, inks: Inks, report: &Report) -> El {
    const RAIN: Columns = 16.0;
    const LOW: Columns = 21.0;
    let (units, days) = (report.units, &report.days);
    let span = temperatures_of_days(days);
    let rows = days.iter().enumerate().map(|(i, day)| {
        let (low, high) = (units.temp(day.low), units.temp(day.high));
        let bar = bar_from_to(inks, day.low, day.high, span, [g.x(12.0), 16.0]);
        row_that_opens_a_day(report, i)
            .w_full()
            .h(ROW)
            .child(g.from(1.0, g.tall(report.short_name(i), inks.yellow)))
            .child(g.from(7.0, picture_in_a_row(g, inks, day.sky, false).ml(-BESIDE_A_PICTURE_IN_A_ROW)))
            .child(g.up_to(RAIN, g.tall(report.rain_on(day), inks.cyan)))
            .child(g.up_to(LOW, g.tall(low, inks.cyan)))
            .child(g.from(LOW + 1.0, bar))
            .child(g.up_to(RIGHT_EDGE, g.tall(high, inks.words)))
    });
    let titles = titles(g, inks, [(RAIN, "Rain"), (LOW, "Low"), (RIGHT_EDGE, "High")]);
    col().w_full().pt(4.0).child(titles).children(rows)
}

pub fn details(g: Grid, inks: Inks, band: El, details: &[Detail]) -> El {
    if details.is_empty() {
        return el();
    }
    const NAMES_DOTS_AND_VALUES: usize = 26;
    const SPACES: usize = 2;
    let rows = details.iter().map(|Detail { subject, value, note, .. }| {
        let name = subject.name();
        let written = name.chars().count() + value.chars().count() + SPACES;
        let dots = ".".repeat(NAMES_DOTS_AND_VALUES.saturating_sub(written));
        let name = row().gap(g.letter).child(g.say(name, inks.green)).child(g.say(dots, inks.green));
        el().w_full()
            .h(26.0)
            .child(g.from(1.0, name))
            .child(g.up_to(1.0 + NAMES_DOTS_AND_VALUES as f32, g.say(value, inks.words)))
            .child(g.from(28.0, g.say(note, inks.cyan)))
    });
    col().w_full().child(band).child(col().w_full().py(10.0).children(rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shown::FactsToShow;
    use crate::store::Settings;
    use crate::ui::demo::scene;

    type Placed = (Vec<(&'static str, Columns)>, Vec<&'static str>);

    fn placed_in_the_rain(facts: Vec<Fact>) -> Placed {
        let mut state = scene("rain").expect("a scene of rain").state(Settings::default());
        state.settings.shown.in_the_hours = FactsToShow::Chosen(facts);
        let report = state.report().expect("a report");
        let columns = ColumnsOfTheHours::of(&report, &report.ahead);
        let in_the_row = columns.in_the_row.iter().map(|column| (column.says.head, column.ends_at)).collect();
        (in_the_row, columns.below_the_row.iter().map(|column| column.says.head).collect())
    }

    #[test]
    fn the_columns_of_the_hours_stay_where_they_are_whatever_facts_are_chosen() {
        use Fact::*;
        let placed =
            |in_the_row: &[(&'static str, Columns)], below: &[&'static str]| (in_the_row.to_vec(), below.to_vec());
        let feels_rain_and_wind = placed(&[("Feels", 23.0), ("Rain", 30.0), ("km/h", 39.0)], &[]);
        assert_eq!(placed_in_the_rain(vec![FeelsLike, ChanceOfRain, Wind]), feels_rain_and_wind);
        let feels_after_the_others = placed(&[("km/h", 33.0), ("Gusts", 39.0), ("Feels", 23.0)], &[]);
        assert_eq!(placed_in_the_rain(vec![Wind, Gusts, FeelsLike]), feels_after_the_others);
        assert_eq!(placed_in_the_rain(vec![Humidity, Pressure]), placed(&[("Hum", 35.0), ("hPa", 39.0)], &[]));
        assert_eq!(placed_in_the_rain(vec![FeelsLike]), placed(&[("Feels", 23.0)], &[]));
        let one_below = placed(&[("km/h", 32.0), ("Likely", 39.0)], &["Rain"]);
        assert_eq!(placed_in_the_rain(vec![Wind, LikelyRange, ChanceOfRain]), one_below);
    }
}
