use super::chart::LEAST_DEGREES_IN_THE_HOURS;
use super::details_read_aloud;
use super::floating_card::{self, FROM_THE_ROW, Line, room_for_a_card};
use super::grouped::{LEAST_FOR_A_FINGER, Letters, Size};
use super::rows_of_hours::Rows;
use super::slide::{Grip, PlaceOfAnHour, RoomForABubble, Screen, height_that_cuts_no_number};
use super::wrapping::starting_with_a_capital;
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::palette::Rgb;
use crate::ui::parts::{Icon, sun_on_the_horizon_in};
use crate::ui::tide::Side;
use crate::units::{Celsius, Extent};
use crate::weather::Hour;
use rune::{Curve, El, col, el, row};

#[derive(Clone, Copy)]
pub struct Print {
    pub letters: Letters,
    pub size: Size,
}

impl Print {
    pub fn new(letters: Letters, size: Size) -> Print {
        Print { letters, size }
    }

    pub fn say(self, words: impl Into<String>, ink: Rgb) -> El {
        self.letters.say(words, self.size, ink)
    }

    pub fn widest(self, words: impl IntoIterator<Item = String>) -> f32 {
        self.letters.widest(words, self.size)
    }

    pub fn height(self) -> f32 {
        self.letters.height(self.size)
    }
}

#[derive(Clone, Copy)]
pub struct InksOfARow {
    pub ink: Rgb,
    pub quiet: Rgb,
    pub rain: Rgb,
    pub wind: Rgb,
}

pub struct CardOfAnHour {
    pub look: El,
    pub inks: [Rgb; 2],
    pub words: WordsOfACard,
}

#[derive(Clone, Copy)]
pub struct WordsOfACard {
    pub title: Print,
    pub name: Print,
    pub value: Print,
}

pub struct Look<'a> {
    pub width: f32,
    pub left: f32,
    pub right: f32,
    pub time: Print,
    pub temperature: Print,
    pub time_and_temperature_that_stand_out: [Print; 2],
    pub small: Print,
    pub rain: Print,
    pub head: Print,
    pub inks_of_the_heads: InksOfARow,
    pub inks: &'a dyn Fn(&Hour) -> InksOfARow,
    pub above_the_rows: f32,
    pub below_the_rows: f32,
    pub glide: Curve,
    pub picked: &'a dyn Fn([f32; 2], &Hour) -> El,
    pub dot: &'a dyn Fn(&Hour) -> El,
    pub size_of_the_dot: f32,
    pub card: CardOfAnHour,
}

pub struct Hours<'a> {
    pub hours: &'a [Hour],
    pub after_the_hours: El,
    pub screen: Screen,
}

pub struct Drawn<'a> {
    pub columns: &'a Columns,
    pub rows: &'a Rows,
    pub line: Vec<[f32; 2]>,
    pub likely: Vec<[f32; 2]>,
    pub above_the_rows: f32,
}

pub fn view(
    s: &State,
    look: Look,
    report: &Report,
    Hours { hours, after_the_hours, screen }: Hours,
    behind_the_hours: impl FnOnce(Drawn) -> El,
) -> El {
    let columns = Columns::of(&look, report, hours);
    let above_the_rows = look.above_the_rows - if columns.are_stacked { look.head.height() } else { 0.0 };
    let (small, large) = (look.small.height(), look.temperature.height());
    let lines = if columns.are_stacked { vec![large, small, small] } else { vec![large] };
    let rows = Rows::new(
        report,
        hours,
        (lines.iter().sum::<f32>() + 2.0 * FROM_THE_ROW).max(LEAST_FOR_A_FINGER),
        small + 14.0,
    );
    let line = rows.curve(hours, |hour| hour.temp);
    let size = SizeOfACard::of(&look, report, hours, &columns, &rows);
    let numbers = rows.top_and_bottom_of_every_line(&lines);
    let tall_of_the_card_beside = |y: f32, side: Side| {
        let from = match side {
            Side::Above => y - FROM_THE_ROW,
            Side::Below => y + rows.tall + FROM_THE_ROW,
        };
        height_that_cuts_no_number(size.tall, from, side, numbers.iter().copied())
    };
    let room_that_leaves_the_heads_uncovered = |y: f32| {
        let [above, below] = [Side::Above, Side::Below].map(|side| room_for_a_card(tall_of_the_card_beside(y, side)));
        RoomForABubble { above: (y >= above).then_some(above), below }
    };
    let grip = Grip {
        hours: hours
            .iter()
            .zip(&rows.hours)
            .map(|(hour, &y)| PlaceOfAnHour { time: hour.time, y, room: room_that_leaves_the_heads_uncovered(y) })
            .collect(),
        row: rows.tall,
        marks: Line {
            y_and_x: line.iter().map(|&[y, temp]| [y, columns.x(temp)]).collect(),
            row: rows.tall,
            height_of_the_card: size.tall,
        },
        screen,
    };
    grip.settle_unless_held(s);
    let open = grip.open_row(s);
    let is_open = open.is_some();
    let open_hour = open.map(|i| &hours[i]);
    let layer_that_stays_when_empty_so_nothing_after_it_moves = |key: &str| el().key(key.to_owned()).absolute(0.0, 0.0);
    let words = hours.iter().enumerate().map(|(i, hour)| {
        let row = grip.row_that_opens_its_hour(i, report.label_of(hour), open == Some(i));
        columns
            .words(&look, report, hour, hours, row, open == Some(i))
            .absolute(0.0, rows.hours[i])
            .size(look.width, rows.tall)
            .child(grip.handle(i, "handle", columns.line))
            .child(grip.thread(i, is_open))
    });
    let words: Vec<_> = words.collect();
    let suns = rows.suns.iter().map(|sun| {
        let hour_before = rows.hours.partition_point(|&top| top < sun.top).saturating_sub(1);
        let ink = (look.inks)(&hours[hour_before]).ink;
        row()
            .absolute(look.left, sun.top)
            .h(small + 14.0)
            .gap(BESIDE_THE_SUN)
            .items_center()
            .child(sun_on_the_horizon_in(ink, SUN))
            .child(look.small.say(&sun.words, ink))
    });
    let edge = |margins: &[[f32; 2]]| {
        let points = line.iter().zip(margins);
        points.map(|(&[y, temp], &[_, margin])| [y, columns.x(temp + margin)]).collect()
    };
    let likely = edge(&rows.likely_margins(hours));
    let line = line.iter().map(|&[y, temp]| [y, columns.x(temp)]).collect();
    let behind = behind_the_hours(Drawn { columns: &columns, rows: &rows, line, likely, above_the_rows });
    let picked =
        open_hour.map(|hour| floating_card::picked_row(s, (look.picked)([look.width, rows.tall], hour), look.glide));
    let heads = columns.heads(&look);
    let dot = open_hour.map(|hour| floating_card::dot(s, (look.dot)(hour), look.size_of_the_dot, look.glide));
    let strip = el()
        .key("strip")
        .size(look.width, rows.height)
        .child(behind.absolute(0.0, -above_the_rows))
        .child(heads.absolute(0.0, -look.head.height() - 2.0))
        .child(layer_that_stays_when_empty_so_nothing_after_it_moves("picked layer").children(picked))
        .children(suns)
        .children(words)
        .child(layer_that_stays_when_empty_so_nothing_after_it_moves("marks").children(dot));
    let CardOfAnHour { look: look_of_the_card, inks, words } = look.card;
    let card = open.map(|i| {
        let side = s.bubble.side_of_the_row;
        let more = tall_of_the_card_beside(rows.hours[i], side) - size.tall;
        let place = floating_card::Card {
            look: look_of_the_card,
            left: size.left,
            size: [size.wide, size.tall],
            more_away_from_the_row: if side == Side::Above { [more, 0.0] } else { [0.0, more] },
            glide: look.glide,
        };
        floating_card::card(s, place, move |report, hour| words.view(inks, report, hour, size.wide))
    });
    let hours_and_what_their_card_may_reach_over = col()
        .w_full()
        .child(grip.watch_where_the_hours_are(strip))
        .child(el().h(look.below_the_rows))
        .child(after_the_hours)
        .child(layer_that_stays_when_empty_so_nothing_after_it_moves("card").children(card));
    col().w_full().child(el().h(above_the_rows)).child(hours_and_what_their_card_may_reach_over)
}

pub struct Columns {
    pub are_stacked: bool,
    pub line: [f32; 2],
    pub ends_of_the_rain_and_the_wind: [f32; 2],
    pub widths_of_the_rain_and_the_wind: [f32; 2],
    end_of_the_temperature: f32,
    end_of_the_feeling: f32,
    temps: Extent,
    wind_unit: &'static str,
}

impl Columns {
    fn of(look: &Look, report: &Report, hours: &[Hour]) -> Columns {
        const GAP: f32 = 12.0;
        const NARROWEST_LINE: f32 = 34.0;
        const BESIDE_THE_EDGE: f32 = 14.0;
        const LINE_BESIDE_STACKED_WORDS: f32 = 44.0;
        let units = report.units;
        let head = |words: &str| look.head.widest([words.to_owned()]);
        let time = look.time_and_temperature_that_stand_out[0].widest(hours.iter().map(|hour| report.name_of(hour)));
        let temperature =
            look.time_and_temperature_that_stand_out[1].widest(hours.iter().map(|hour| units.temp(hour.temp)));
        let feeling = look.small.widest(hours.iter().map(|hour| units.temp(hour.feels)));
        let rain = look.rain.widest(hours.iter().map(|hour| report.rain_of(hour, hours)));
        let wind = look.small.widest(hours.iter().map(|hour| units.wind(hour.wind)));
        let end_of_the_temperature = look.left + time.max(head("Time")) + GAP + temperature.max(head("Temp"));
        let end_of_the_feeling = end_of_the_temperature + GAP + feeling.max(head("Feels"));
        let end_of_the_wind = look.width - look.right;
        let end_of_the_rain = end_of_the_wind - wind.max(head(units.wind_unit())) - GAP;
        let line = [end_of_the_feeling + BESIDE_THE_EDGE, end_of_the_rain - rain.max(head("Rain")) - BESIDE_THE_EDGE];
        let are_stacked = line[1] - line[0] < NARROWEST_LINE;
        let end = look.width - BESIDE_THE_EDGE;
        let line = if are_stacked { [end - LINE_BESIDE_STACKED_WORDS, end] } else { line };
        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
        Columns {
            are_stacked,
            line,
            ends_of_the_rain_and_the_wind: [end_of_the_rain, end_of_the_wind],
            widths_of_the_rain_and_the_wind: [rain, wind],
            end_of_the_temperature,
            end_of_the_feeling,
            temps,
            wind_unit: units.wind_unit(),
        }
    }

    fn x(&self, temp: Celsius) -> f32 {
        let [from, to] = self.line;
        let degrees = self.temps.length().max(LEAST_DEGREES_IN_THE_HOURS);
        let unused = (degrees - self.temps.length()) / 2.0;
        from + (temp - self.temps.least + unused) / degrees * (to - from)
    }

    fn heads(&self, look: &Look) -> El {
        let place = el().size(look.width, look.head.height());
        if self.are_stacked {
            return place;
        }
        let inks = look.inks_of_the_heads;
        let [rain, wind] = self.ends_of_the_rain_and_the_wind;
        place
            .child(look.head.say("Time", inks.quiet).absolute(look.left, 0.0))
            .child(ending_at(self.end_of_the_temperature, look.head.say("Temp", inks.quiet)))
            .child(ending_at(self.end_of_the_feeling, look.head.say("Feels", inks.quiet)))
            .child(ending_at(rain, look.head.say("Rain", inks.wind)))
            .child(ending_at(wind, look.head.say(self.wind_unit, inks.wind)))
    }

    fn words(
        &self,
        look: &Look,
        report: &Report,
        hour: &Hour,
        hours: &[Hour],
        row_of_the_hour: El,
        is_open: bool,
    ) -> El {
        let (units, inks) = (report.units, (look.inks)(hour));
        let [time, temperature] = if is_open || report.is_now(hour) {
            look.time_and_temperature_that_stand_out
        } else {
            [look.time, look.temperature]
        };
        let time = time.say(report.name_of(hour), inks.ink);
        let temperature = temperature.say(units.temp(hour.temp), inks.ink);
        let rain = report.rain_of(hour, hours);
        if self.are_stacked {
            let small = look.small;
            let feels = small.say(format!("Feels {}", units.temp(hour.feels)), inks.ink);
            let wind = small.say(units.wind_with_unit(hour.wind), inks.quiet);
            let is_wet = !rain.is_empty();
            let drop = is_wet.then(|| Icon::Drop.draw(small.size.letters * small.letters.times * 0.7, inks.quiet));
            let rain = row().gap(6.0).items_center().children(drop).child(small.say(rain, inks.quiet));
            let across = |left: El, right: El| row().w_full().items_center().justify_between().child(left).child(right);
            let words = col()
                .absolute(0.0, 0.0)
                .w(self.line[0] - 10.0)
                .h_full()
                .pl(look.left)
                .justify_center()
                .child(across(time, temperature))
                .child(across(feels, rain))
                .child(wind);
            return row_of_the_hour.child(words);
        }
        let [end_of_the_rain, end_of_the_wind] = self.ends_of_the_rain_and_the_wind;
        row_of_the_hour
            .child(row().absolute(look.left, 0.0).h_full().items_center().child(time))
            .child(ending_at(self.end_of_the_temperature, temperature))
            .child(ending_at(self.end_of_the_feeling, look.small.say(units.temp(hour.feels), inks.ink)))
            .child(ending_at(end_of_the_rain, look.rain.say(rain, inks.rain)))
            .child(ending_at(end_of_the_wind, look.small.say(units.wind(hour.wind), inks.wind)))
    }
}

fn ending_at(x: f32, words: El) -> El {
    row().absolute(0.0, 0.0).w(x.max(1.0)).h_full().justify_end().items_center().child(words)
}

pub const SUN: f32 = 18.0;
pub const BESIDE_THE_SUN: f32 = 10.0;
const PADDING: f32 = 14.0;
const BELOW_THE_TITLE: f32 = 6.0;

#[derive(Clone, Copy)]
struct SizeOfACard {
    left: f32,
    wide: f32,
    tall: f32,
}

impl SizeOfACard {
    fn of(look: &Look, report: &Report, hours: &[Hour], columns: &Columns, rows: &Rows) -> SizeOfACard {
        const FROM_THE_EDGE: f32 = 12.0;
        const BESIDE_THE_NUMBERS: f32 = 8.0;
        const WIDEST: f32 = 250.0;
        let words = look.card.words;
        let suns = look.small.widest(rows.suns.iter().map(|sun| sun.words.clone()));
        let end_of_the_suns = look.left + SUN + BESIDE_THE_SUN + suns;
        let end = look.width - FROM_THE_EDGE;
        let beside_the_numbers = end - columns.end_of_the_feeling.max(end_of_the_suns) - BESIDE_THE_NUMBERS;
        let has_room = !columns.are_stacked && hours.iter().all(|hour| words.fit(report, hour, beside_the_numbers));
        let wide = if has_room { beside_the_numbers.min(WIDEST) } else { end - FROM_THE_EDGE };
        let facts = hours.iter().map(|hour| words.of(report, hour, wide).facts.len()).max().unwrap_or(0) as f32;
        let tall = 2.0 * PADDING + words.title.height() + BELOW_THE_TITLE + facts * words.value.height();
        SizeOfACard { left: end - wide, wide, tall }
    }
}

struct TitleAndFacts {
    title: String,
    facts: Vec<(String, String)>,
}

impl WordsOfACard {
    fn fit_in_a_line(&self, name: &str, value: &str, wide: f32) -> bool {
        const BETWEEN: f32 = 12.0;
        let names = self.name.widest([name.to_owned()]);
        names + BETWEEN + self.value.widest([value.to_owned()]) <= wide - 2.0 * PADDING
    }

    fn title_fits(&self, title: &str, wide: f32) -> bool {
        self.title.widest([title.to_owned()]) <= wide - 2.0 * PADDING
    }

    fn fit(&self, report: &Report, hour: &Hour, wide: f32) -> bool {
        let TitleAndFacts { title, facts } = self.of(report, hour, wide);
        self.title_fits(&title, wide) && facts.iter().all(|(name, value)| self.fit_in_a_line(name, value, wide))
    }

    fn of(&self, report: &Report, hour: &Hour, wide: f32) -> TitleAndFacts {
        let (sky, amount) = report.sky_and_amount(hour);
        let whole_title = amount.as_ref().map(|amount| format!("{sky}, {amount}"));
        let (title, amount_below_the_title) = match whole_title.filter(|title| self.title_fits(title, wide)) {
            Some(title) => (title, None),
            None => (sky.to_owned(), amount),
        };
        let fall = amount_below_the_title.map(|amount| (starting_with_a_capital(report.fall_in(hour).name()), amount));
        let facts = report.facts_of(hour).into_iter().map(|fact| {
            let (name, value) = (fact.name.to_owned(), fact.value_with_unit());
            if self.fit_in_a_line(&name, &value, wide) { (name, value) } else { (name, fact.value) }
        });
        let likely = report.likely_from_and_to(hour).map(|[least, most]| {
            let from_and_to = format!("{least} to {most}");
            let is_short = self.fit_in_a_line("Likely", &from_and_to, wide);
            let value = if is_short { from_and_to } else { report.units.margin(hour.margin.unwrap_or(0.0)) };
            ("Likely".to_owned(), value)
        });
        TitleAndFacts { title, facts: fall.into_iter().chain(facts).chain(likely).collect() }
    }

    fn view(&self, [ink, quiet]: [Rgb; 2], report: &Report, hour: &Hour, wide: f32) -> El {
        let TitleAndFacts { title, facts } = self.of(report, hour, wide);
        let facts = facts.into_iter().map(|(name, value)| {
            row()
                .w_full()
                .h(self.value.height())
                .items_center()
                .justify_between()
                .child(self.name.say(name, quiet))
                .child(self.value.say(value, ink))
        });
        col()
            .w_full()
            .px(PADDING)
            .py(PADDING)
            .child(details_read_aloud(report, hour))
            .child(self.title.say(title, ink).truncate())
            .child(el().h(BELOW_THE_TITLE))
            .children(facts)
    }
}
