use super::card;
use super::{ARROW_OR_DROP, LEAST_FOR_A_FINGER, Look, Pair, Sizes};
use crate::report::{self, Report};
use crate::shown::Fact;
use crate::ui::app::State;
use crate::ui::design::chart::{LEAST_DEGREES_IN_THE_HOURS, likely_range};
use crate::ui::design::floating_card::{self, Line, room_for_a_card};
use crate::ui::design::rows_of_hours::{FactInALine, Rows, two_in_a_line_where_they_fit};
use crate::ui::design::slide::{Grip, PlaceOfAnHour, RoomForABubble, Screen};
use crate::ui::palette::Rgb;
use crate::ui::parts::{sky_icon_in, sun_on_the_horizon_in};
use crate::units::{Celsius, Extent};
use crate::weather::{HOUR, Hour};
use rune::{El, LineCap, Shape, canvas, col, el, row};
use std::ops::Range;

const ICON: f32 = 24.0;
const GAP: f32 = 10.0;
const NARROWEST_LINE: f32 = 24.0;
const SPACE_IN_A_ROW: f32 = 12.0;
const BELOW_THE_LAST_ROW: f32 = 8.0;

pub struct HoursInABlock<'a> {
    pub title: El,
    pub hours: &'a [Hour],
    pub after_the_block: El,
    pub screen: Screen,
}

pub fn hours_in_a_block(s: &State, look: Look, report: &Report, block: HoursInABlock) -> El {
    let HoursInABlock { title, hours, after_the_block, screen } = block;
    let columns = Columns::of(look, report, hours);
    let [tall, tall_for_the_sun] = columns.heights_of_rows();
    let rows = Rows::new(report, hours, tall, tall_for_the_sun);
    let card = card::Size::of_a_card(&look, report, hours);
    let line = rows.curve(hours, |hour| hour.temp);
    let room = room_for_a_card(card.tall);
    let place = |(hour, &y): (&Hour, &f32)| {
        let room = RoomForABubble::below_the_title(y, room, room);
        PlaceOfAnHour { time: hour.time, y, room }
    };
    let grip = Grip {
        hours: hours.iter().zip(&rows.hours).map(place).collect(),
        row: rows.tall,
        marks: Line {
            y_and_x: line.iter().map(|&[y, temp]| [y, columns.x(temp)]).collect(),
            row: rows.tall,
            height_of_the_card: card.tall,
            height_of_the_heads: 0.0,
        },
        screen,
    };
    grip.settle_unless_held(s);
    let open = grip.open_row(s);
    let is_open = open.is_some();
    let (width, height) = (look.width_of_a_group(), rows.height);
    let now = hours.iter().position(|hour| report.is_now(hour)).zip(look.hours.now);
    let now = now.map(|(i, now)| highlighted_row(&look, rows.tall, now.ground).absolute(0.0, rows.hours[i]));
    let suns = rows.suns.iter().map(|sun| {
        let icon = sun_on_the_horizon_in(look.hours.icon_of_the_sun, look.icon(16.0));
        let words =
            look.letters.say(&sun.words, look.sizes.small.weighing(look.sizes.weight_of_a_name), look.inks.quiet);
        row()
            .absolute(look.padding, sun.top)
            .h(tall_for_the_sun)
            .gap(GAP)
            .items_center()
            .child(el().w(look.icon(ICON)).center().child(icon))
            .child(words)
    });
    let layer_that_stays_when_empty_so_nothing_after_it_moves = |key: &str| el().key(key.to_owned()).absolute(0.0, 0.0);
    let words = hours.iter().enumerate().map(|(i, hour)| {
        columns
            .words(report, hour, i, grip.row_that_opens_its_hour(i, report.label_of(hour), open == Some(i)))
            .absolute(0.0, rows.hours[i])
            .size(width, rows.tall)
            .child(grip.handle(i, "handle", columns.line))
            .child(grip.thread(i, is_open))
    });
    let part_of_the_block =
        |corners: [f32; 4]| el().w(width).mx(look.margin).corners(corners).fill(look.ground_of_a_block());
    let strip = part_of_the_block([0.0, 0.0, look.corner, look.corner])
        .key("strip")
        .h(height + BELOW_THE_LAST_ROW)
        .children(now)
        .child(layer_that_stays_when_empty_so_nothing_after_it_moves("picked layer").size(width, height).children(
            is_open.then(|| {
                floating_card::picked_row(s, highlighted_row(&look, rows.tall, look.hours.picked), look.glide)
            }),
        ))
        .child(columns.temperatures(hours, &rows, &line).absolute(0.0, 0.0).size(width, height))
        .child(layer_that_stays_when_empty_so_nothing_after_it_moves("marks").children(is_open.then(|| {
            const DOT: f32 = 16.0;
            let look_of_the_dot = el().fill(look.accent.into()).border(3.0, look.card.inks.ground.into());
            floating_card::dot(s, look_of_the_dot, DOT, look.glide)
        })))
        .children(suns)
        .children(words);
    let card = layer_that_stays_when_empty_so_nothing_after_it_moves("card")
        .children(is_open.then(|| card::view(s, look, card)));
    let hours_and_what_their_card_may_reach_over =
        col().w_full().child(grip.watch_where_the_hours_are(strip)).child(after_the_block).child(card);
    col()
        .w_full()
        .child(part_of_the_block([look.corner, look.corner, 0.0, 0.0]).child(title))
        .child(hours_and_what_their_card_may_reach_over)
}

fn highlighted_row(look: &Look, tall: f32, color: Rgb) -> El {
    const FROM_THE_SIDES_OF_THE_BLOCK: f32 = 6.0;
    el().size(look.width_of_a_group(), tall)
        .px(FROM_THE_SIDES_OF_THE_BLOCK)
        .child(el().w_full().h_full().radius(look.hours.corner_of_a_row).fill(color.into()))
}

enum Words {
    BesideTheLine { under_the_time: Vec<report::Column>, at_the_end: Vec<report::Column> },
    StackedSoLargeLettersFit { facts: Vec<report::Column>, lines: Vec<Range<usize>> },
}

const BETWEEN_FACTS: f32 = 8.0;

fn width_of_a_fact(look: &Look, column: &report::Column) -> f32 {
    let Look { letters, sizes, .. } = look;
    let every_row = 0..column.values.len();
    let words = every_row.map(|i| column.value_that_needs_no_head(i));
    match column.fact {
        Fact::ChanceOfRain => {
            letters.widest(column.values.iter().cloned(), sizes.small.weighing(700.0)) + ARROW_OR_DROP
        }
        Fact::Wind => letters.widest(words, sizes.small) + ARROW_OR_DROP,
        _ => letters.widest(words, sizes.small),
    }
}

struct Columns {
    look: Look,
    words: Words,
    words_end: f32,
    line: [f32; 2],
    temps: Extent,
}

impl Columns {
    fn of(look: Look, report: &Report, hours: &[Hour]) -> Columns {
        let Look { letters, sizes: Sizes { weight_of_a_name, body, small, .. }, .. } = look;
        let units = report.units;
        let names = letters.widest(hours.iter().map(|hour| report.name_of(hour)), body.weighing(weight_of_a_name));
        const FACTS_AT_THE_END: usize = 2;
        let width_of = |facts: &report::Column| width_of_a_fact(&look, facts);
        let (feels, mut at_the_end): (Vec<_>, Vec<_>) =
            report.columns(hours).into_iter().partition(|column| column.fact.sits_beside_the_temperature());
        let left_over = at_the_end.split_off(at_the_end.len().min(FACTS_AT_THE_END));
        let under_the_time: Vec<_> = feels.into_iter().chain(left_over).collect();
        let gaps = BETWEEN_FACTS * under_the_time.len().saturating_sub(1) as f32;
        let facts = under_the_time.iter().map(width_of).sum::<f32>() + gaps;
        let suns = hours.iter().flat_map(|hour| report.suns(hour.time, hour.time + HOUR));
        let suns = letters.widest(suns.map(|sun| report.words_of(&sun)), small.weighing(weight_of_a_name));
        let time = names.max(facts).max(suns);
        let temperature = letters.widest(hours.iter().map(|hour| units.temp(hour.temp)), body.weighing(700.0));
        let room_at_the_end = at_the_end.iter().map(|column| width_of(column) + GAP).fold(0.0, f32::max);
        let icon = look.icon(ICON);
        let end = look.width_of_a_group() - look.padding;
        let line_starts = look.padding + icon + GAP + time + GAP;
        let words_end = end - room_at_the_end;
        let line_ends = words_end - temperature - GAP;
        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
        if line_ends - line_starts >= NARROWEST_LINE {
            let words = Words::BesideTheLine { under_the_time, at_the_end };
            Columns { look, words, words_end, line: [line_starts, line_ends], temps }
        } else {
            let line = [end - NARROWEST_LINE, end];
            let words_end = line[0] - GAP;
            let facts = report.columns(hours);
            let widths: Vec<_> = facts
                .iter()
                .map(|fact| FactInALine { wide: width_of(fact), starts_with_a_drop: fact.fact == Fact::ChanceOfRain })
                .collect();
            let lines = two_in_a_line_where_they_fit(&widths, words_end - look.padding);
            Columns { look, words: Words::StackedSoLargeLettersFit { facts, lines }, words_end, line, temps }
        }
    }

    fn heights_of_rows(&self) -> [f32; 2] {
        let Look { letters, sizes, .. } = self.look;
        let lines_of_small_words = match &self.words {
            Words::BesideTheLine { .. } => 1,
            Words::StackedSoLargeLettersFit { lines, .. } => lines.len(),
        };
        let small = letters.height(sizes.small);
        let lines = letters.height(sizes.body) + lines_of_small_words as f32 * small;
        [(lines + SPACE_IN_A_ROW).max(LEAST_FOR_A_FINGER), small + SPACE_IN_A_ROW]
    }

    fn fact(&self, column: &report::Column, i: usize, hour: &Hour, inks: Pair) -> Option<El> {
        let words = column.value_that_needs_no_head(i);
        match column.fact {
            Fact::ChanceOfRain => self.look.rain(column.values[i].clone(), inks.ink),
            Fact::Wind => Some(self.look.wind(words, hour.wind_from, inks.quiet)),
            _ => (!words.is_empty()).then(|| self.look.letters.say(words, self.look.sizes.small, inks.quiet)),
        }
    }

    fn x(&self, temp: Celsius) -> f32 {
        let [from, to] = self.line;
        let degrees = self.temps.length().max(LEAST_DEGREES_IN_THE_HOURS);
        from + (temp - self.temps.least) / degrees * (to - from)
    }

    fn temperatures(&self, hours: &[Hour], rows: &Rows, line: &[[f32; 2]]) -> El {
        let spot = |[y, temp]: [f32; 2]| [self.x(temp), y];
        let margins = with_round_ends(rows.likely_margins(hours));
        let points: Vec<_> = line.iter().map(|&point| spot(point)).collect();
        let shape = points.windows(2).fold(
            Shape::new().triangles(likely_range(line, &margins, spot), [self.look.track.into()]),
            |shape, pair| {
                shape.line(
                    pair[0],
                    pair[1],
                    self.look.hours.thickness_of_the_line,
                    LineCap::Round,
                    self.look.accent.into(),
                )
            },
        );
        canvas(shape)
    }

    fn words(&self, report: &Report, hour: &Hour, i: usize, row_of_the_hour: El) -> El {
        let Look { letters, sizes, .. } = self.look;
        let inks = match self.look.hours.now {
            Some(now) if report.is_now(hour) => Pair { ground: now.ground, ink: now.ink, quiet: now.ink },
            _ => self.look.inks,
        };
        let units = report.units;
        let icon = sky_icon_in(self.look.sky, hour.sky, report.is_dark(hour), self.look.icon(ICON));
        let time = letters.say(report.name_of(hour), sizes.body.weighing(sizes.weight_of_a_name), inks.ink);
        let temperature = letters.say(units.temp(hour.temp), sizes.body.weighing(700.0), inks.ink);
        let fact = |column: &report::Column| self.fact(column, i, hour, inks);
        let in_the_middle = |wide: f32| col().absolute(0.0, 0.0).w(wide.max(1.0)).h_full().justify_center();
        match &self.words {
            Words::BesideTheLine { under_the_time, at_the_end } => row_of_the_hour
                .child(in_the_middle(self.look.padding + self.look.icon(ICON)).items_end().child(icon))
                .child(
                    in_the_middle(self.line[0] - GAP)
                        .pl(self.look.padding + self.look.icon(ICON) + GAP)
                        .child(time)
                        .child(row().gap(BETWEEN_FACTS).children(under_the_time.iter().filter_map(fact))),
                )
                .child(in_the_middle(self.words_end).items_end().child(temperature))
                .child(
                    in_the_middle(self.look.width_of_a_group() - self.look.padding)
                        .items_end()
                        .children(at_the_end.iter().filter_map(fact)),
                ),
            Words::StackedSoLargeLettersFit { facts, lines } => {
                let from_edge_to_edge = || row().w_full().items_center().justify_between();
                let tall_of_a_line = letters.height(sizes.small);
                let icon_and_time = row().gap(GAP).items_center().child(icon).child(time);
                row_of_the_hour.child(
                    in_the_middle(self.words_end)
                        .pl(self.look.padding)
                        .child(from_edge_to_edge().child(icon_and_time).child(temperature))
                        .children(lines.iter().map(|line| {
                            from_edge_to_edge().h(tall_of_a_line).children(facts[line.clone()].iter().filter_map(fact))
                        })),
                )
            }
        }
    }
}

fn with_round_ends(margins: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    const TALL: f32 = 14.0;
    let (first, last) = (margins[0][0], margins[margins.len() - 1][0]);
    let share_of_an_ellipse = |y: f32| {
        let from_an_end = ((y - first).min(last - y) / TALL).min(1.0);
        (1.0 - (1.0 - from_an_end).powi(2)).max(0.0).sqrt()
    };
    margins.into_iter().map(|[y, margin]| [y, margin * share_of_an_ellipse(y)]).collect()
}
