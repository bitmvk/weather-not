use super::card::{self, DOT, Line};
use super::{ARROW_OR_DROP, LEAST_FOR_A_FINGER, Look, LookOfTheHours, Sizes};
use crate::interpolation::curve_past_hours;
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::chart::likely_range;
use crate::ui::design::slide::{Grip, PlaceOfAnHour, RoomForABubble, Screen};
use crate::ui::palette::Rgb;
use crate::ui::parts::{sky_icon_in, sun_on_the_horizon_in};
use crate::units::{Celsius, Extent};
use crate::weather::{HOUR, Hour};
use rune::{El, LineCap, Shape, Transition, canvas, col, el, row};

const ICON: f32 = 24.0;
const GAP: f32 = 10.0;
const NARROWEST_LINE: f32 = 24.0;
const SPACE_IN_A_ROW: f32 = 12.0;
const LEAST_DEGREES_SO_A_STEADY_DAY_LOOKS_STEADY: Celsius = 6.0;

pub struct Hours {
    view: El,
    card: El,
}

pub fn hours_and_what_their_card_may_reach_over(hours: Hours, after_the_hours: El) -> El {
    col().w_full().child(hours.view).child(after_the_hours).child(hours.card)
}

pub fn hours(s: &State, look: Look, report: &Report, hours: &[Hour], screen: Screen) -> Hours {
    let columns = Columns::of(look, report, hours);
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
        let corners = look.group.corners([i, count], [0, 1]);
        let (inks, corners) = match item.what {
            What::Now => (look.hours.now, corners),
            What::AnotherHour => (look.inks, corners),
            What::Sun(_) => (look.hours.sun, look.hours.corner_of_the_sun.map_or(corners, |corner| [corner; 4])),
        };
        el().absolute(0.0, item.top)
            .size(width, item.tall)
            .corners(corners)
            .fill(inks.ground.alpha(look.strength_of_a_ground))
            .children(look.group.line_above(i, look.padding))
    });
    let suns = rows.items.iter().filter_map(|item| {
        let What::Sun(words) = &item.what else { return None };
        Some(
            row()
                .absolute(look.padding, item.top)
                .h(item.tall)
                .gap(GAP)
                .items_center()
                .child(
                    el().w(look.icon(ICON))
                        .center()
                        .child(sun_on_the_horizon_in(look.hours.icon_of_the_sun, look.icon(16.0))),
                )
                .child(look.letters.say(
                    words,
                    look.sizes.small.weighing(look.sizes.weight_of_a_name),
                    look.hours.sun.quiet,
                )),
        )
    });
    let layer_that_stays_when_empty_so_nothing_after_it_moves = |key: &str| el().key(key.to_owned()).absolute(0.0, 0.0);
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
        .child(
            layer_that_stays_when_empty_so_nothing_after_it_moves("picked layer")
                .size(width, height)
                .clip_rounded(look.group.corner_at_the_ends)
                .children(is_open.then(|| picked(s, &look, rows.tall))),
        )
        .child(columns.temperatures(hours, &rows, &line).absolute(0.0, 0.0).size(width, height))
        .child(layer_that_stays_when_empty_so_nothing_after_it_moves("marks").children(is_open.then(|| dot(s, &look))))
        .children(suns)
        .children(words);
    Hours {
        view: grip.watch_where_the_hours_are(strip),
        card: layer_that_stays_when_empty_so_nothing_after_it_moves("card")
            .children(is_open.then(|| card::view(s, look, card))),
    }
}

fn picked(s: &State, look: &Look, tall: f32) -> El {
    let LookOfTheHours { picked, around_the_picked, corner_when_picked, .. } = look.hours;
    let whole = |corner: f32, color: Rgb| el().size(look.width_of_a_group(), tall).radius(corner).fill(color.into());
    whole(0.0, around_the_picked)
        .key("picked")
        .absolute(0.0, 0.0)
        .child(whole(corner_when_picked, picked))
        .live_offset(s.grouped.picked_row.smooth_with(look.glide))
        .transition(Transition::opacity())
}

fn dot(s: &State, look: &Look) -> El {
    el().key("dot")
        .absolute(0.0, 0.0)
        .size(DOT, DOT)
        .radius(DOT / 2.0)
        .fill(look.accent.into())
        .border(3.0, look.inks.ground.into())
        .live_offset(s.grouped.dot.smooth_with(look.glide))
        .transition(Transition::scale(0.3).combined(Transition::opacity()))
}

fn feels_like(report: &Report, hour: &Hour) -> String {
    format!("Feels {}", report.units.temp(hour.feels))
}

enum What {
    Now,
    AnotherHour,
    Sun(String),
}

struct Item {
    top: f32,
    tall: f32,
    what: What,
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
            let hour = (tall, if report.is_now(hour) { What::Now } else { What::AnotherHour });
            for (tall, what) in
                [hour].into_iter().chain(suns.into_iter().map(|words| (tall_for_the_sun, What::Sun(words))))
            {
                items.push(Item { top, tall, what });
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
    fn of(look: Look, report: &Report, hours: &[Hour]) -> Columns {
        let Look { letters, sizes: Sizes { weight_of_a_name, body, small, .. }, .. } = look;
        let units = report.units;
        let names = letters.widest(hours.iter().map(|hour| report.name_of(hour)), body.weighing(weight_of_a_name));
        let feels = letters.widest(hours.iter().map(|hour| feels_like(report, hour)), small);
        let suns = hours.iter().flat_map(|hour| report.suns(hour.time, hour.time + HOUR));
        let suns = letters.widest(suns.map(|sun| report.words_of(&sun)), small.weighing(weight_of_a_name));
        let time = names.max(feels).max(suns);
        let temperature = letters.widest(hours.iter().map(|hour| units.temp(hour.temp)), body.weighing(700.0));
        let rain_and_wind = letters.widest(hours.iter().map(|hour| units.wind_with_unit(hour.wind)), small);
        let icon = look.icon(ICON);
        let end = look.width_of_a_group() - look.padding;
        let line_starts = look.padding + icon + GAP + time + GAP;
        let words_end = end - rain_and_wind - ARROW_OR_DROP - GAP;
        let line_ends = words_end - temperature - GAP;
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
        let margins = with_round_ends(rows.curve(hours, |hour| hour.margin.unwrap_or(0.0)));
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

    fn words(&self, report: &Report, hour: &Hour, hours: &[Hour], row_of_the_hour: El) -> El {
        let Look { letters, sizes, .. } = self.look;
        let inks = if report.is_now(hour) { self.look.hours.now } else { self.look.inks };
        let units = report.units;
        let feels = letters.say(feels_like(report, hour), sizes.small, inks.quiet);
        let icon = sky_icon_in(self.look.sky, hour.sky, report.is_dark(hour), self.look.icon(ICON));
        let time = letters.say(report.name_of(hour), sizes.body.weighing(sizes.weight_of_a_name), inks.ink);
        let temperature = letters.say(units.temp(hour.temp), sizes.body.weighing(700.0), inks.ink);
        let rain = self.look.rain(report.rain_of(hour, hours), inks.ink);
        let wind = self.look.wind(units.wind_with_unit(hour.wind), hour.wind_from, inks.quiet);
        let in_the_middle = |wide: f32| col().absolute(0.0, 0.0).w(wide.max(1.0)).h_full().justify_center();
        match self.words {
            Words::BesideTheLine => row_of_the_hour
                .child(in_the_middle(self.look.padding + self.look.icon(ICON)).items_end().child(icon))
                .child(
                    in_the_middle(self.line[0] - GAP)
                        .pl(self.look.padding + self.look.icon(ICON) + GAP)
                        .child(time)
                        .child(feels),
                )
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

fn with_round_ends(margins: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    const TALL: f32 = 14.0;
    let (first, last) = (margins[0][0], margins[margins.len() - 1][0]);
    let share_of_an_ellipse = |y: f32| {
        let from_an_end = ((y - first).min(last - y) / TALL).min(1.0);
        (1.0 - (1.0 - from_an_end).powi(2)).max(0.0).sqrt()
    };
    margins.into_iter().map(|[y, margin]| [y, margin * share_of_an_ellipse(y)]).collect()
}
