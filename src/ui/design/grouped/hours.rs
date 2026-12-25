use super::card::{self, DOT, Line};
use super::{LEAST_FOR_A_FINGER, Look};
use crate::interpolation::curve_past_hours;
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::chart::likely_range;
use crate::ui::design::slide::{Grip, PlaceOfAnHour, RoomForABubble, Screen};
use crate::ui::parts::{sky_icon_in, sun_on_the_horizon};
use crate::units::{Celsius, Extent};
use crate::weather::{HOUR, Hour};
use rune::{El, LineCap, Shape, Transition, canvas, col, el, row};

const TIME: f32 = 66.0;
const TEMPERATURE: f32 = 42.0;
const RAIN_AND_WIND: f32 = 70.0;
const ICON: f32 = 24.0;
const GAP: f32 = 10.0;
const NARROWEST_LINE: f32 = 24.0;
const SPACE_IN_A_ROW: f32 = 12.0;
const LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY: Celsius = 6.0;
const THICK: f32 = 4.0;

pub struct Hours {
    view: El,
    card: El,
}

pub fn hours_and_what_their_card_may_reach_over(hours: Hours, after_the_hours: El) -> El {
    col().w_full().child(hours.view).child(after_the_hours).child(hours.card)
}

pub fn hours(s: &State, look: Look, report: &Report, hours: &[Hour], screen: Screen) -> Hours {
    let columns = Columns::of(look, hours);
    let rows = Rows::new(&look, columns.words, report, hours);
    let card = card::Size::of_a_card(&look);
    let line = rows.curve(hours, |hour| hour.temp);
    let room = RoomForABubble { above: Some(card.room_it_takes()), below: card.room_it_takes() };
    let grip = Grip {
        hours: hours.iter().zip(&rows.hours).map(|(hour, &y)| PlaceOfAnHour { time: hour.time, y, room }).collect(),
        row: rows.tall,
        marks: Line { y_and_x: line.iter().map(|&[y, temp]| [y, columns.x(temp)]).collect(), row: rows.tall, card },
        screen,
    };
    grip.settle_unless_held(s);
    let open = grip.open_row(s);
    let is_open = open.is_some();
    let (width, height) = (look.width_of_a_group(), rows.height);
    let count = rows.items.len();
    let grounds = rows.items.iter().enumerate().map(|(i, item)| {
        el().absolute(0.0, item.top)
            .size(width, item.tall)
            .corners(look.corners([i, count], [0, 1]))
            .fill(look.inks.ground.into())
            .children(look.line_above(i))
    });
    let suns =
        rows.items.iter().filter_map(|item| Some((item, item.words_of_the_sun.as_ref()?))).map(|(item, words)| {
            row()
                .absolute(look.padding, item.top)
                .h(item.tall)
                .gap(GAP)
                .items_center()
                .child(sun_on_the_horizon(look.sky.gold))
                .child(look.letters.say(words, look.sizes.small.weighing(600.0), look.inks.quiet))
        });
    let layer_that_stays_when_empty_so_nothing_after_it_moves = || el().key("marks").absolute(0.0, 0.0);
    let words = hours.iter().enumerate().map(|(i, hour)| {
        columns
            .words(report, hour, hours, grip.row_that_opens_its_hour(i, report.label_of(hour), open == Some(i)))
            .absolute(0.0, rows.hours[i])
            .size(width, rows.tall)
            .child(grip.handle(i, "handle", columns.line))
            .child(grip.thread(i, is_open))
    });
    let strip = el()
        .key("strip")
        .size(width, height)
        .mx(look.margin)
        .children(grounds)
        .child(columns.temperatures(hours, &rows, &line).absolute(0.0, 0.0).size(width, height))
        .child(
            layer_that_stays_when_empty_so_nothing_after_it_moves()
                .children(is_open.then(|| marks_of_the_open_hour(s, &look, rows.tall)).into_iter().flatten()),
        )
        .children(suns)
        .children(words);
    Hours {
        view: grip.watch_where_the_hours_are(strip),
        card: layer_that_stays_when_empty_so_nothing_after_it_moves()
            .children(is_open.then(|| card::view(s, look, card))),
    }
}

fn marks_of_the_open_hour(s: &State, look: &Look, tall: f32) -> [El; 2] {
    const STRENGTH_OF_A_STATE_ON_A_GROUND: f32 = 0.1;
    let picked = el()
        .key("picked")
        .absolute(0.0, 0.0)
        .size(look.width_of_a_group(), tall)
        .radius(look.group.corner_when_picked)
        .fill(look.inks.ink.alpha(STRENGTH_OF_A_STATE_ON_A_GROUND))
        .live_offset(s.grouped.picked_row.smooth(look.glide))
        .transition(Transition::opacity());
    let dot = el()
        .key("dot")
        .absolute(0.0, 0.0)
        .size(DOT, DOT)
        .radius(DOT / 2.0)
        .fill(look.accent.into())
        .border(3.0, look.inks.ground.into())
        .live_offset(s.grouped.dot.smooth(look.glide))
        .transition(Transition::scale(0.3).combined(Transition::opacity()));
    [picked, dot]
}

struct Item {
    top: f32,
    tall: f32,
    words_of_the_sun: Option<String>,
}

struct Rows {
    items: Vec<Item>,
    hours: Vec<f32>,
    tall: f32,
    height: f32,
}

impl Rows {
    fn new(look: &Look, words: Words, report: &Report, hours: &[Hour]) -> Rows {
        let height = |size| look.letters.height(size);
        let lines_of_small_words = match words {
            Words::BesideTheLine => 1.0,
            Words::StackedSoLargeLettersFit => 2.0,
        };
        let lines = height(look.sizes.body) + lines_of_small_words * height(look.sizes.small);
        let tall = (lines + SPACE_IN_A_ROW).max(LEAST_FOR_A_FINGER);
        let tall_for_the_sun = height(look.sizes.small) + 2.0 * SPACE_IN_A_ROW;
        let (mut items, mut tops) = (Vec::new(), Vec::new());
        let mut top = 0.0;
        for hour in hours {
            tops.push(top);
            let suns =
                report.suns(hour.time, hour.time + HOUR).iter().map(|sun| report.words_of(sun)).collect::<Vec<_>>();
            let hour = (tall, None);
            for (tall, words_of_the_sun) in
                [hour].into_iter().chain(suns.into_iter().map(|words| (tall_for_the_sun, Some(words))))
            {
                items.push(Item { top, tall, words_of_the_sun });
                top += tall + look.group.gap;
            }
        }
        Rows { items, hours: tops, tall, height: top - look.group.gap }
    }

    fn curve(&self, hours: &[Hour], value: fn(&Hour) -> f32) -> Vec<[f32; 2]> {
        let points: Vec<_> =
            self.hours.iter().zip(hours).map(|(top, hour)| [top + self.tall / 2.0, value(hour)]).collect();
        curve_past_hours(&points, self.tall)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Words {
    BesideTheLine,
    StackedSoLargeLettersFit,
}

struct Columns {
    look: Look,
    words: Words,
    words_end: f32,
    line: [f32; 2],
    temps: Extent,
}

impl Columns {
    fn of(look: Look, hours: &[Hour]) -> Columns {
        let times = look.letters.times;
        let end = look.width_of_a_group() - look.padding;
        let line_starts = look.padding + ICON + GAP + TIME * times;
        let words_end = end - RAIN_AND_WIND * times - GAP;
        let line_ends = words_end - TEMPERATURE * times - GAP;
        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let temps = Extent::of(hours.iter().flat_map(|hour| [hour.temp - margin(hour), hour.temp + margin(hour)]));
        if line_ends - line_starts >= NARROWEST_LINE {
            Columns { look, words: Words::BesideTheLine, words_end, line: [line_starts, line_ends], temps }
        } else {
            let line = [end - NARROWEST_LINE, end];
            Columns { look, words: Words::StackedSoLargeLettersFit, words_end: line[0] - GAP, line, temps }
        }
    }

    fn x(&self, temp: Celsius) -> f32 {
        let [from, to] = self.line;
        let degrees = self.temps.length().max(LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY);
        from + (temp - self.temps.least) / degrees * (to - from)
    }

    fn temperatures(&self, hours: &[Hour], rows: &Rows, line: &[[f32; 2]]) -> El {
        let spot = |[y, temp]: [f32; 2]| [self.x(temp), y];
        let margins = rows.curve(hours, |hour| hour.margin.unwrap_or(0.0));
        let points: Vec<_> = line.iter().map(|&point| spot(point)).collect();
        let shape = points.windows(2).fold(
            Shape::new().triangles(likely_range(line, &margins, spot), [self.look.track.into()]),
            |shape, pair| shape.line(pair[0], pair[1], THICK, LineCap::Round, self.look.accent.into()),
        );
        canvas(shape)
    }

    fn words(&self, report: &Report, hour: &Hour, hours: &[Hour], row_of_the_hour: El) -> El {
        let Look { letters, sizes, inks, .. } = self.look;
        let units = report.units;
        let feels = letters.say(format!("Feels {}", units.temp(hour.feels)), sizes.small, inks.quiet);
        let icon = sky_icon_in(self.look.sky, hour.sky, report.is_dark(hour), ICON);
        let time = letters.say(report.name_of(hour), sizes.body.weighing(600.0), inks.ink);
        let temperature = letters.say(units.temp(hour.temp), sizes.body.weighing(700.0), inks.ink);
        let rain = self.look.rain(report.rain_of(hour, hours));
        let wind = self.look.wind(units.wind_with_unit(hour.wind), hour.wind_from, inks.quiet);
        let in_the_middle = |wide: f32| col().absolute(0.0, 0.0).w(wide.max(1.0)).h_full().justify_center();
        match self.words {
            Words::BesideTheLine => row_of_the_hour
                .child(in_the_middle(self.look.padding + ICON).items_end().child(icon))
                .child(in_the_middle(self.line[0]).pl(self.look.padding + ICON + GAP).child(time).child(feels))
                .child(in_the_middle(self.words_end).items_end().child(temperature))
                .child(
                    in_the_middle(self.look.width_of_a_group() - self.look.padding)
                        .items_end()
                        .children(rain)
                        .child(wind),
                ),
            Words::StackedSoLargeLettersFit => {
                let from_edge_to_edge = || row().w_full().items_center().justify_between();
                let icon_and_time = row().gap(GAP).items_center().child(icon).child(time);
                row_of_the_hour.child(
                    in_the_middle(self.words_end)
                        .pl(self.look.padding)
                        .child(from_edge_to_edge().child(icon_and_time).child(temperature))
                        .child(from_edge_to_edge().child(feels).children(rain))
                        .child(wind),
                )
            }
        }
    }
}
