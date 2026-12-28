use super::chart::LEAST_DEGREES_IN_THE_HOURS;
use super::floating_card::{self, FROM_THE_ROW, Line, room_for_a_card};
use super::grouped::{LEAST_FOR_A_FINGER, Letters, Size};
use super::rows_of_hours::{FactInALine, Rows, two_in_a_line_where_they_fit};
use super::slide::{Grip, PlaceOfAnHour, RoomForABubble, Screen, height_that_cuts_no_number};
use super::wrapping::starting_with_a_capital;
use crate::report::{self, Report};
use crate::shown::Fact;
use crate::ui::app::State;
use crate::ui::palette::Rgb;
use crate::ui::parts::{Icon, sun_on_the_horizon_in};
use crate::ui::tide::Side;
use crate::units::{Celsius, Extent};
use crate::weather::Hour;
use rune::{Curve, El, Transition, col, el, row};
use std::ops::Range;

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
    pub picked: &'a dyn Fn([f32; 2]) -> El,
    pub dot: El,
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
    pub end_of_the_suns: f32,
    pub words_of_the_facts_in_a_row: Vec<WordsInARow>,
}

pub struct BehindTheHours {
    pub picture: El,
    pub marks_on_it: Box<dyn Fn(Marks) -> El>,
}

pub struct Marks {
    pub el: El,
    pub left: f32,
    pub are_on_the_line: bool,
}

pub fn view(
    s: &State,
    look: Look,
    report: &Report,
    Hours { hours, after_the_hours, screen }: Hours,
    behind_the_hours: impl FnOnce(Drawn) -> BehindTheHours,
) -> El {
    const FROM_THE_HEADS_TO_THE_ROWS: f32 = 2.0;
    let columns = Columns::of(&look, report, hours);
    let height_of_the_heads = if columns.are_stacked() { 0.0 } else { look.head.height() + FROM_THE_HEADS_TO_THE_ROWS };
    let above_the_rows = look.above_the_rows - if columns.are_stacked() { look.head.height() } else { 0.0 };
    let (small, large) = (look.small.height(), look.temperature.height());
    let lines: Vec<f32> = std::iter::once(large).chain(columns.lines_of_facts_below().map(|_| small)).collect();
    let rows = Rows::new(
        report,
        hours,
        (lines.iter().sum::<f32>() + 2.0 * FROM_THE_ROW).max(LEAST_FOR_A_FINGER),
        small + 14.0,
    );
    let line = rows.curve(hours, |hour| hour.temp);
    let words_of_the_suns = look.small.widest(rows.suns.iter().map(|sun| sun.words.clone()));
    let end_of_the_suns = look.left + SUN + BESIDE_THE_SUN + words_of_the_suns;
    let size = SizeOfACard::of(&look, report, hours, &columns, end_of_the_suns);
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
        RoomForABubble::below_the_title(y, above, below)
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
            height_of_the_heads,
        },
        screen,
    };
    grip.settle_unless_held(s);
    let open = grip.open_row(s);
    let is_open = open.is_some();
    let layer_that_stays_when_empty_so_nothing_after_it_moves = |key: &str| el().key(key.to_owned()).absolute(0.0, 0.0);
    let words = hours.iter().enumerate().map(|(i, hour)| {
        let row = grip.row_that_opens_its_hour(i, report.label_of(hour), open == Some(i));
        columns
            .words(&look, report, hour, i, row, open == Some(i))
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
    let line: Vec<[f32; 2]> = line.iter().map(|&[y, temp]| [y, columns.x(temp)]).collect();
    let left_and_right_of_a_dot_on_the_line = {
        let xs = || line.iter().map(|&[_, x]| x);
        let half = look.size_of_the_dot / 2.0;
        [(xs().fold(f32::MAX, f32::min) - half).floor(), (xs().fold(f32::MIN, f32::max) + half).ceil()]
    };
    let BehindTheHours { picture, marks_on_it } = behind_the_hours(Drawn {
        columns: &columns,
        rows: &rows,
        line,
        likely,
        above_the_rows,
        end_of_the_suns,
        words_of_the_facts_in_a_row: columns.words_of_the_facts(&rows.top_and_bottom_of_the_lines_in_a_row(&lines)),
    });
    let heads = columns.heads(&look);
    let on_the_picture = |mark: El, [left, right]: [f32; 2], are_on_the_line: bool| {
        open.map(|_| {
            let part = el().key("on the picture").absolute(left, 0.0).size(right - left, rows.height).inert();
            let el = part.child(el().absolute(-left, 0.0).child(mark));
            marks_on_it(Marks { el, left, are_on_the_line }).transition(Transition::opacity())
        })
    };
    let picked = floating_card::picked_row(s, (look.picked)([look.width, rows.tall]), look.glide);
    let picked = on_the_picture(picked, [0.0, look.width], false);
    let dot = floating_card::dot(s, look.dot, look.size_of_the_dot, look.glide);
    let dot = on_the_picture(dot, left_and_right_of_a_dot_on_the_line, true);
    let strip = el()
        .key("strip")
        .size(look.width, rows.height)
        .child(picture.absolute(0.0, -above_the_rows))
        .child(heads.absolute(0.0, -height_of_the_heads))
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

#[derive(Clone, Debug, PartialEq)]
pub struct WordsInARow {
    pub from_left_to_right: [f32; 2],
    pub from_top_to_foot: [f32; 2],
}

pub struct AtTheRight {
    pub column: report::Column,
    pub ends_at: f32,
    pub wide: f32,
}

pub struct Columns {
    pub line: [f32; 2],
    pub feels: Option<report::Column>,
    pub at_the_right: Vec<AtTheRight>,
    below: FactsBelow,
    end_of_the_temperature: f32,
    end_of_the_feeling: f32,
    temps: Extent,
}

struct FactsBelow {
    are_all: bool,
    facts: Vec<report::Column>,
    widths: Vec<f32>,
    from_left_to_right: [f32; 2],
    lines: Vec<Range<usize>>,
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
        let print_of = |column: &report::Column| if column.fact == Fact::ChanceOfRain { look.rain } else { look.small };
        let width_of = |column: &report::Column| print_of(column).widest(column.values.iter().cloned());
        let all = report.columns(hours);
        let (feels, mut others): (Vec<_>, Vec<_>) =
            all.iter().cloned().partition(|column| column.fact.sits_beside_the_temperature());
        let mut feels = feels.into_iter().next();
        let end_of_the_temperature = look.left + time.max(head("Time")) + GAP + temperature.max(head("Temp"));
        let end_of_the_feeling = feels.as_ref().map_or(end_of_the_temperature, |feels| {
            end_of_the_temperature + GAP + width_of(feels).max(head(feels.head))
        });
        let room = |column: &report::Column| width_of(column).max(head(column.head));
        let line_starts = end_of_the_feeling + BESIDE_THE_EDGE;
        let line_beside = |others: &[report::Column]| {
            let gaps = GAP * others.len().saturating_sub(1) as f32;
            let taken = others.iter().map(room).sum::<f32>() + gaps;
            [line_starts, look.width - look.right - taken - BESIDE_THE_EDGE]
        };
        let fits = |others: &[report::Column]| {
            let [from, to] = line_beside(others);
            to - from >= NARROWEST_LINE
        };
        let are_stacked = !fits(&others[..others.len().min(LEAST_BESIDE_THE_LINE)]);
        let mut below = Vec::new();
        if are_stacked {
            (feels, others, below) = (None, Vec::new(), all);
        }
        while !others.is_empty() && !fits(&others) {
            below.insert(0, others.remove(others.len() - 1));
        }
        let line_ends = line_beside(&others)[1];
        let end = look.width - BESIDE_THE_EDGE;
        let line = if are_stacked { [end - LINE_BESIDE_STACKED_WORDS, end] } else { [line_starts, line_ends] };
        let room_below = if are_stacked { line[0] - BESIDE_STACKED_WORDS - look.left } else { end - look.left };
        let widths: Vec<_> = below
            .iter()
            .map(|column| FactInALine {
                wide: width_with_its_name(look, column),
                starts_with_a_drop: column.fact == Fact::ChanceOfRain,
            })
            .collect();
        let lines = two_in_a_line_where_they_fit(&widths, room_below);
        let mut start = line_ends + BESIDE_THE_EDGE;
        let at_the_right = others.into_iter().map(|column| {
            let (wide, ends_at) = (width_of(&column), start + room(&column));
            start = ends_at + GAP;
            AtTheRight { column, ends_at, wide }
        });
        let at_the_right = at_the_right.collect();
        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
        Columns {
            line,
            feels,
            at_the_right,
            below: FactsBelow {
                are_all: are_stacked,
                facts: below,
                widths: widths.iter().map(|fact| fact.wide).collect(),
                from_left_to_right: [look.left, look.left + room_below],
                lines,
            },
            end_of_the_temperature,
            end_of_the_feeling,
            temps,
        }
    }

    fn are_stacked(&self) -> bool {
        self.below.are_all
    }

    fn words_of_the_facts(&self, lines_in_a_row: &[[f32; 2]]) -> Vec<WordsInARow> {
        let below = &self.below;
        let at_the_right = self.at_the_right.iter().map(|AtTheRight { ends_at, wide, .. }| WordsInARow {
            from_left_to_right: [ends_at - wide, *ends_at],
            from_top_to_foot: lines_in_a_row[0],
        });
        let words_below = below.lines.iter().zip(&lines_in_a_row[1..]).flat_map(|(line, &from_top_to_foot)| {
            line.clone().map(move |i| {
                let [left, right] = below.from_left_to_right;
                let wide = below.widths[i];
                let is_the_first = i == line.start;
                let from_left_to_right = if is_the_first { [left, left + wide] } else { [right - wide, right] };
                WordsInARow { from_left_to_right, from_top_to_foot }
            })
        });
        at_the_right.chain(words_below).collect()
    }

    fn lines_of_facts_below(&self) -> impl Iterator<Item = &[report::Column]> {
        self.below.lines.iter().map(|line| &self.below.facts[line.clone()])
    }

    fn x(&self, temp: Celsius) -> f32 {
        let [from, to] = self.line;
        let degrees = self.temps.length().max(LEAST_DEGREES_IN_THE_HOURS);
        let unused = (degrees - self.temps.length()) / 2.0;
        from + (temp - self.temps.least + unused) / degrees * (to - from)
    }

    fn heads(&self, look: &Look) -> El {
        let place = el().size(look.width, look.head.height());
        if self.are_stacked() {
            return place;
        }
        let inks = look.inks_of_the_heads;
        let feels = self.feels.iter().map(|feels| (self.end_of_the_feeling, feels.head, inks.quiet));
        let others = self.at_the_right.iter().map(|other| (other.ends_at, other.column.head, inks.wind));
        let heads = feels.chain(others).map(|(end, head, ink)| ending_at(end, 0.0, look.head.say(head, ink)));
        place
            .child(look.head.say("Time", inks.quiet).absolute(look.left, 0.0))
            .child(ending_at(self.end_of_the_temperature, 0.0, look.head.say("Temp", inks.quiet)))
            .children(heads)
    }

    fn words(&self, look: &Look, report: &Report, hour: &Hour, i: usize, row_of_the_hour: El, is_open: bool) -> El {
        let (units, inks) = (report.units, (look.inks)(hour));
        let [time, temperature] = if is_open || report.is_now(hour) {
            look.time_and_temperature_that_stand_out
        } else {
            [look.time, look.temperature]
        };
        let time = time.say(report.name_of(hour), inks.ink);
        let temperature = temperature.say(units.temp(hour.temp), inks.ink);
        let lines_below = self.lines_of_facts_below().map(|facts| {
            let facts = facts.iter().map(|column| {
                let ink = if column.fact.sits_beside_the_temperature() { inks.ink } else { inks.quiet };
                fact_with_its_name(look, column, i, ink)
            });
            row().w_full().items_center().justify_between().children(facts)
        });
        if self.are_stacked() {
            let words = col()
                .absolute(0.0, 0.0)
                .w(self.line[0] - BESIDE_STACKED_WORDS)
                .h_full()
                .pl(look.left)
                .justify_center()
                .child(row().w_full().items_center().justify_between().child(time).child(temperature))
                .children(lines_below);
            return row_of_the_hour.child(words);
        }
        let tall_of_the_lines_below = self.below.lines.len() as f32 * look.small.height();
        let number_ending_at = |x: f32, number: El| ending_at(x, tall_of_the_lines_below, number);
        let feels = self
            .feels
            .iter()
            .map(|feels| number_ending_at(self.end_of_the_feeling, look.small.say(&feels.values[i], inks.ink)));
        let others = self.at_the_right.iter().map(|AtTheRight { column, ends_at, .. }| {
            let value = &column.values[i];
            let is_rain = column.fact == Fact::ChanceOfRain;
            let value = if is_rain { look.rain.say(value, inks.rain) } else { look.small.say(value, inks.wind) };
            number_ending_at(*ends_at, value)
        });
        let from_edge_to_edge_below_the_numbers = || {
            let tall_of_the_numbers = look.temperature.height();
            col().pin(Some(0.0), Some(tall_of_the_numbers), Some(0.0), Some(0.0)).px(look.left).justify_center()
        };
        let has_lines_below = !self.below.lines.is_empty();
        row_of_the_hour
            .child(
                row().pin(Some(look.left), Some(0.0), None, Some(tall_of_the_lines_below)).items_center().child(time),
            )
            .child(number_ending_at(self.end_of_the_temperature, temperature))
            .children(feels)
            .children(others)
            .children(has_lines_below.then(|| from_edge_to_edge_below_the_numbers().children(lines_below)))
    }
}

fn width_with_its_name(look: &Look, column: &report::Column) -> f32 {
    let words = (0..column.values.len()).map(|i| words_with_their_name(column, i));
    look.small.widest(words) + width_of_a_drop(look, column.fact)
}

fn words_with_their_name(column: &report::Column, i: usize) -> String {
    let has_a_drop_for_a_name = column.fact == Fact::ChanceOfRain;
    if has_a_drop_for_a_name { column.values[i].clone() } else { column.value_that_needs_no_head(i) }
}

fn width_of_a_drop(look: &Look, fact: Fact) -> f32 {
    if fact == Fact::ChanceOfRain { size_of_a_drop(look) + BESIDE_A_DROP } else { 0.0 }
}

fn size_of_a_drop(look: &Look) -> f32 {
    look.small.size.letters * look.small.letters.times * 0.7
}

fn fact_with_its_name(look: &Look, column: &report::Column, i: usize, ink: Rgb) -> El {
    let words = words_with_their_name(column, i);
    let has_a_drop = column.fact == Fact::ChanceOfRain && !words.is_empty();
    let drop = has_a_drop.then(|| Icon::Drop.draw(size_of_a_drop(look), ink));
    row().gap(BESIDE_A_DROP).items_center().children(drop).child(look.small.say(words, ink))
}

const LEAST_BESIDE_THE_LINE: usize = 2;
const BESIDE_STACKED_WORDS: f32 = 10.0;
const BESIDE_A_DROP: f32 = 6.0;

fn ending_at(x: f32, room_left_below: f32, words: El) -> El {
    row().pin(Some(0.0), Some(0.0), None, Some(room_left_below)).w(x.max(1.0)).justify_end().items_center().child(words)
}

const SUN: f32 = 18.0;
const BESIDE_THE_SUN: f32 = 10.0;
const PADDING: f32 = 14.0;
const BELOW_THE_TITLE: f32 = 6.0;

#[derive(Clone, Copy)]
struct SizeOfACard {
    left: f32,
    wide: f32,
    tall: f32,
}

impl SizeOfACard {
    fn of(look: &Look, report: &Report, hours: &[Hour], columns: &Columns, end_of_the_suns: f32) -> SizeOfACard {
        const FROM_THE_EDGE: f32 = 12.0;
        const BESIDE_THE_NUMBERS: f32 = 8.0;
        const WIDEST: f32 = 250.0;
        let words = look.card.words;
        let end = look.width - FROM_THE_EDGE;
        let beside_the_numbers = end - columns.end_of_the_feeling.max(end_of_the_suns) - BESIDE_THE_NUMBERS;
        let has_room = !columns.are_stacked() && hours.iter().all(|hour| words.fit(report, hour, beside_the_numbers));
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
            .child(self.title.say(title, ink).truncate())
            .child(el().h(BELOW_THE_TITLE))
            .children(facts)
    }
}
