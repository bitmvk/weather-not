use super::chart::{
    AlongAndValue, flowing_past_hourly_values, likely_range, line_coloured_by_heat, span_under_a_label,
    through_every_point_and_never_beyond,
};
use super::strip::light_averaged_around;
use super::widget::{
    GAP_BESIDE_A_NAME, Surface, WARNING_SIZE, print_width, rain_rising_from_the_bottom,
    warning_that_shrinks_before_it_is_cut,
};
use crate::ui::face::{Face, SPACE_AT_THE_SIDES as EDGE, on_tap};
use crate::ui::palette::Rgb;
use crate::ui::parts::print;
use crate::ui::sky;
use crate::ui::widget::Tap;
use crate::units::{Celsius, chance_worth_saying};
use crate::weather::{HOUR, Hour};
use rune::{El, Shape, canvas, el, row};

const HOURS_WHERE_IT_IS_NARROW: usize = 13;

struct Graph<'a> {
    face: &'a Face<'a>,
    hours: &'a [Hour],
    ink: Rgb,
    hour_width: f32,
    top: f32,
    bottom: f32,
    warmest: Celsius,
    coldest: Celsius,
    temps: Vec<AlongAndValue>,
}

pub fn view(face: &Face) -> El {
    let [width, height] = face.size;
    let graph = Graph::new(face);
    let reading =
        face.reading_in_the_top_corner(if face.is_low() { 26.0 } else { 34.0 }, graph.ink, room_for_the_title(face));
    let title = title(face, [width - 2.0 * EDGE - reading.width - GAP_BESIDE_A_NAME, graph.top - 34.0]);
    face.sheet_that_opens_the_app(|| graph.daylight())
        .child(canvas(graph.curves()).absolute(0.0, 0.0).size(width, height))
        .child(reading.view)
        .children(title)
        .children(graph.warmest_and_coldest(reading.width))
        .children(graph.most_likely_rain())
        .children(graph.times())
        .children(graph.taps())
}

impl<'a> Graph<'a> {
    fn new(face: &'a Face<'a>) -> Graph<'a> {
        let [width, height] = face.size;
        let shown = if width < 260.0 { HOURS_WHERE_IT_IS_NARROW } else { usize::MAX };
        let ahead = &face.report.ahead;
        let hours = &ahead[..ahead.len().min(shown)];
        let hour_width = width / (hours.len() - 1) as f32;
        let (head, foot) = if face.is_low() { (36.0, 46.0) } else { (69.0, 56.0) };
        Graph {
            face,
            hours,
            ink: face.ink_on_a_chart(),
            hour_width,
            top: head + 20.0,
            bottom: height - foot,
            warmest: hours.iter().map(|h| h.temp).fold(f32::MIN, f32::max),
            coldest: hours.iter().map(|h| h.temp).fold(f32::MAX, f32::min),
            temps: flowing_past_hourly_values(&hourly(hours, hour_width, |h| h.temp), hour_width),
        }
    }

    fn y(&self, temp: Celsius) -> f32 {
        const DEGREES_THAT_KEEP_A_STEADY_DAY_LEVEL: Celsius = 4.0;
        let degrees = self.warmest - self.coldest;
        let spare = ((DEGREES_THAT_KEEP_A_STEADY_DAY_LEVEL - degrees) / 2.0).max(0.0);
        let from_the_bottom = (temp - self.coldest + spare) / (degrees + 2.0 * spare);
        self.bottom - from_the_bottom * (self.bottom - self.top)
    }

    fn x_where_it_is(&self, temp: Celsius) -> f32 {
        self.hours.iter().position(|h| h.temp == temp).unwrap_or(0) as f32 * self.hour_width
    }

    fn daylight(&self) -> El {
        let ([width, height], report, hour_width) = (self.face.size, &self.face.report, self.hour_width);
        let start = self.hours[0].time;
        let sun_at = |x: f32| {
            let hours_from_the_start = x.clamp(0.0, width) / hour_width;
            report.place.sun_at(start + (hours_from_the_start * HOUR as f32) as i64)
        };
        let light = |x: f32| light_averaged_around(x, hour_width, self.face.look.mood, sun_at);
        sky::ground_running_right(|part| light(part * width)).absolute(0.0, 0.0).size(width, height)
    }

    fn curves(&self) -> Shape {
        let height = self.face.size[1];
        let deep = height * 0.62;
        let wet = hourly(self.hours, self.hour_width, Hour::wetness);
        let level = |x: f32| deep * through_every_point_and_never_beyond(&wet, x);
        let spot = |[x, temp]: AlongAndValue| [x, self.y(temp)];
        let mut shape = rain_rising_from_the_bottom(Shape::new(), self.face.size, self.ink, Surface::Drawn, level);
        if self.hours.iter().any(|h| h.margin.is_some()) {
            let margins = hourly(self.hours, self.hour_width, |h| h.margin.unwrap_or(0.0));
            let margins = flowing_past_hourly_values(&margins, self.hour_width);
            shape = shape.triangles(likely_range(&self.temps, &margins, spot), [self.ink.alpha(0.13)]);
        }
        line_coloured_by_heat(shape, &self.temps, spot, 3.6, |temp| self.face.heat(temp))
    }

    fn label(&self, words: El, x: f32, top: f32) -> El {
        const WIDTH: f32 = 60.0;
        const NEAR_AN_EDGE: f32 = 24.0;
        let width = self.face.size[0];
        let left = (x - WIDTH / 2.0).clamp(EDGE - 6.0, width - EDGE + 6.0 - WIDTH);
        let place = row().absolute(left, top).w(WIDTH);
        let place = match x {
            x if x < NEAR_AN_EDGE => place,
            x if x > width - NEAR_AN_EDGE => place.justify_end(),
            _ => place.justify_center(),
        };
        place.child(words)
    }

    fn warmest_and_coldest(&self, width_of_the_reading: f32) -> Vec<El> {
        const LABELS_AT_AN_EDGE_STAND_BESIDE_THEIR_HOUR: f32 = 24.0;
        let width = self.face.size[0];
        let ends = [(self.warmest, true), (self.coldest, false)].into_iter().map(|(temp, would_be_above)| {
            let x = self.x_where_it_is(temp);
            let beside = LABELS_AT_AN_EDGE_STAND_BESIDE_THEIR_HOUR;
            let line = span_under_a_label(&self.temps, x.clamp(beside, width - beside));
            let is_clear_of_the_reading =
                x < width - EDGE - width_of_the_reading - 20.0 || self.y(line.highest) > self.top + 10.0;
            let is_above = would_be_above && is_clear_of_the_reading;
            let top = if is_above { self.y(line.highest) - 22.0 } else { self.y(line.lowest) + 5.0 };
            self.label(print(self.face.report.units.temp(temp), 14.0, 700.0, self.ink), x, top)
        });
        ends.collect()
    }

    fn most_likely_rain(&self) -> Option<El> {
        const CLEAR_OF_THE_COLDEST: f32 = 52.0;
        if self.face.is_low() {
            return None;
        }
        let coldest = self.x_where_it_is(self.coldest);
        let along = self.hours.iter().enumerate().map(|(i, hour)| (i as f32 * self.hour_width, hour));
        let (x, hour) = along
            .filter(|(x, _)| (x - coldest).abs() > CLEAR_OF_THE_COLDEST)
            .max_by(|(_, a), (_, b)| a.chance.unwrap_or(0.0).total_cmp(&b.chance.unwrap_or(0.0)))?;
        let words = chance_worth_saying(hour.chance.filter(|_| hour.wetness() > 0.0))?;
        Some(self.label(print(words, 12.0, 700.0, self.ink), x, self.face.size[1] - 41.0))
    }

    fn times(&self) -> Vec<El> {
        const CLEAR_OF_NOW: f32 = 66.0;
        const CLEAR_OF_THE_END: f32 = 24.0;
        let [width, height] = self.face.size;
        let report = &self.face.report;
        let every = if width < 330.0 { 6 } else { 4 };
        let is_named = |(i, hour): &(usize, &Hour)| {
            let x = *i as f32 * self.hour_width;
            let is_round = (report.zone.hour(hour.time).round() as usize).is_multiple_of(every);
            *i == 0 || (is_round && x > CLEAR_OF_NOW && x < width - CLEAR_OF_THE_END)
        };
        let name = |(i, hour): (usize, &Hour)| {
            let words = print(report.name_of(hour), 12.0, 400.0, self.ink.alpha(0.85));
            self.label(words, i as f32 * self.hour_width, height - 25.0)
        };
        self.hours.iter().enumerate().filter(is_named).map(name).collect()
    }

    fn taps(&self) -> Vec<El> {
        let ([width, height], head) = (self.face.size, self.top - 20.0);
        self.face.taps_on_three_hours_each(self.hours, |hours| {
            const HOURS_TOGETHER: f32 = 3.0;
            let left = hours.start as f32 * self.hour_width;
            let wide = (HOURS_TOGETHER * self.hour_width).min(width - left).max(0.0);
            el().absolute(left, head).size(wide, height - head)
        })
    }
}

fn hourly(hours: &[Hour], hour_width: f32, value: impl Fn(&Hour) -> f32) -> Vec<AlongAndValue> {
    hours.iter().enumerate().map(|(i, hour)| [i as f32 * hour_width, value(hour)]).collect()
}

fn room_for_the_title(face: &Face) -> f32 {
    const COMMENT: f32 = 116.0;
    let has_no_room_for_both_a_comment_and_the_temperature = face.is_low() && face.size[0] < 290.0;
    match face.warning() {
        Some(title) => print_width(title, WARNING_SIZE, 700.0) + GAP_BESIDE_A_NAME,
        None if has_no_room_for_both_a_comment_and_the_temperature => 0.0,
        None => COMMENT + GAP_BESIDE_A_NAME,
    }
}

fn title(face: &Face, room: [f32; 2]) -> Option<El> {
    const LEAST_WIDTH_OF_A_COMMENT: f32 = 100.0;
    let ink = face.ink_on_a_chart();
    let (words, tap, label) = match (face.warning(), face.report.about_hours()) {
        (Some(title), _) => (warning_that_shrinks_before_it_is_cut(title, room[0], ink), Tap::Alerts, title),
        (None, Some(comment)) if room[0] >= LEAST_WIDTH_OF_A_COMMENT => {
            (face.widget.hand().remark(comment, room, 0.88, ink.into()), Tap::Open, comment)
        }
        (None, _) => return None,
    };
    Some(on_tap(el().absolute(EDGE, 10.0).size(room[0], room[1]).child(words), tap, label.to_owned()))
}
