mod bubble;
mod grip;
mod rows;

pub use rows::ROW;

use super::chart::{
    AlongAndValue, Point, flowing_past_hourly_values, likely_range, line_coloured_by_heat, mesh_between,
};
use super::marks::{DOT, GLIDE, Line, PointOnTheLine};
use super::sheet::{LIP, Sheet};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::interpolation::{lerp, smoothstep};
use crate::ui::palette::{Mood, Rgb, WATER, WHITE, heat};
use crate::ui::parts::{FeltPress, print, wind_arrow};
use crate::ui::sky::{self, LightAndGround};
use crate::units::Celsius;
use crate::weather::sun::SunHeight;
use crate::weather::{Day, HOUR, Hour};
use grip::{Grip, TopOfAnHour};
use rows::{Rows, SUN_ROW, SunRow};
use rune::{El, LineCap, Shape, Transition, canvas, el, row};

const LEFT_END_OF_THE_TEMPERATURES: f32 = 146.0;

pub struct Strip {
    pub view: El,
    pub open_row_down_the_page: Option<f32>,
    pub bubble_that_reaches_past_the_hours: El,
}

pub fn next_24_hours(s: &State, report: &Report, mood: Mood, sheet: Sheet) -> Strip {
    let title = match report.about_hours() {
        Some(comment) => Title::Barrys(comment),
        None => Title::Printed("The next 24 hours"),
    };
    Hours::new(s, report, &report.ahead, title, mood, sheet).view()
}

pub fn hours_of_a_day(s: &State, report: &Report, day: &Day, mood: Mood, sheet: Sheet) -> Strip {
    Hours::new(s, report, report.hours_of(day), Title::Printed("Hour by hour"), mood, sheet).view()
}

#[derive(Clone, Copy)]
enum Title<'a> {
    Barrys(&'a str),
    Printed(&'static str),
}

impl Title<'_> {
    fn height_with_the_column_names(self) -> f32 {
        let (three_handwritten_lines, one_printed_line) = (124.0, 72.0);
        if matches!(self, Title::Barrys(_)) { three_handwritten_lines } else { one_printed_line }
    }
}

struct Hours<'a> {
    s: &'a State,
    report: &'a Report<'a>,
    hours: &'a [Hour],
    title: Title<'a>,
    mood: Mood,
    sheet: Sheet,
    rows: Rows,
    is_wet: bool,
    has_likely_range: bool,
    temperatures: Scale,
}

struct Scale {
    left: f32,
    right: f32,
    coldest: Celsius,
    warmest: Celsius,
}

impl Scale {
    fn new(hours: &[Hour], left: f32, right: f32) -> Scale {
        let margin = |h: &Hour| h.margin.unwrap_or(0.0);
        let coldest = hours.iter().map(|h| (h.temp - margin(h)).min(h.feels)).fold(f32::MAX, f32::min);
        let warmest = hours.iter().map(|h| (h.temp + margin(h)).max(h.feels)).fold(f32::MIN, f32::max);
        Scale { left, right, coldest, warmest }
    }

    fn x(&self, temp: Celsius) -> f32 {
        self.left + (temp - self.coldest) / (self.warmest - self.coldest).max(1.0) * (self.right - self.left)
    }
}

impl<'a> Hours<'a> {
    fn new(
        s: &'a State,
        report: &'a Report<'a>,
        hours: &'a [Hour],
        title: Title<'a>,
        mood: Mood,
        sheet: Sheet,
    ) -> Hours<'a> {
        let (start, count) = (hours[0].time, hours.len());
        let suns = report.suns(start, start + count as i64 * HOUR);
        let is_wet = hours.iter().any(|hour| hour.wetness() > 0.0);
        let right = sheet.width - if is_wet { 126.0 } else { 88.0 };
        Hours {
            s,
            report,
            hours,
            title,
            mood,
            sheet,
            rows: Rows::new(title.height_with_the_column_names(), count, start, suns),
            is_wet,
            has_likely_range: hours.iter().any(|h| h.margin.is_some()),
            temperatures: Scale::new(hours, LEFT_END_OF_THE_TEMPERATURES, right),
        }
    }

    fn view(&self) -> Strip {
        if self.s.hour.is_none() {
            self.s.classic.marks.blend.borrow_mut().forget_the_card();
        }
        let (width, height) = (self.sheet.width, self.rows.height());
        let open = self.open_row();
        let temps = self.curve(|h| h.temp);
        let line = self.line_for_a_finger(&temps);
        let marks_that_come_and_go_without_moving_what_follows =
            || el().key("marks").absolute(0.0, 0.0).live_offset(&self.s.classic.marks.way_left_to_the_finger);
        let marks = marks_that_come_and_go_without_moving_what_follows();
        let bubble = marks_that_come_and_go_without_moving_what_follows();
        if let Some(row) = open {
            self.move_the_marks_to(row, &line);
        }
        let view = el()
            .key("strip")
            .size(width, height)
            .child(self.ground(height))
            .child(canvas(self.curves(&temps)).absolute(0.0, 0.0).size(width, height))
            .child(self.title([width - 46.0, self.rows.top - 46.0]))
            .children(self.column_names())
            .child(marks.children(open.map(|_| self.glow_and_dot()).into_iter().flatten()))
            .children(self.hour_rows(line, open.is_some()))
            .children(self.rows.suns.iter().map(|sun| self.sun_row(sun)));
        Strip {
            view,
            open_row_down_the_page: open.map(|row| self.sheet.start + self.rows.y(row as f32)),
            bubble_that_reaches_past_the_hours: bubble.children(open.map(|_| bubble::view(self.s))),
        }
    }

    fn open_row(&self) -> Option<usize> {
        let time = self.s.hour.filter(|_| !self.sheet.covered)?;
        self.hours.iter().position(|hour| hour.time == time)
    }

    fn curve(&self, value: fn(&Hour) -> f32) -> Vec<AlongAndValue> {
        let middle = |i: usize| self.rows.middle_of_the_numbers(i as f32);
        let points: Vec<_> = self.hours.iter().enumerate().map(|(i, hour)| [middle(i), value(hour)]).collect();
        flowing_past_hourly_values(&points, ROW)
    }

    fn ground(&self, height: f32) -> El {
        const FADES_INTO_THE_WEEK_OVER: f32 = 90.0;
        let bottom_corners_stay_under_what_follows = LIP;
        let tall = LIP + height + bottom_corners_stay_under_what_follows;
        let (start, foot) = (self.hours[0].time, self.mood.foot());
        let sun_at = |y: f32| {
            let seconds = (self.rows.hours_from_the_first(y) * HOUR as f32) as i64;
            self.report.place.sun_at(start + seconds)
        };
        let color_at = |part: f32| {
            let y = part * tall - LIP;
            let left = ((height - y) / FADES_INTO_THE_WEEK_OVER).clamp(0.0, 1.0);
            light_averaged_around(y, ROW, self.mood, sun_at).map(|color| foot.mix(color, smoothstep(left)))
        };
        sky::ground_running_down(color_at).absolute(0.0, -LIP).size(self.sheet.width, tall)
    }

    fn curves(&self, temps: &[AlongAndValue]) -> Shape {
        let spot = |[y, temp]: AlongAndValue| [self.temperatures.x(temp), y];
        let mut shape = self.rain_from_the_right(Shape::new());
        if self.has_likely_range {
            let margins = self.curve(|h| h.margin.unwrap_or(0.0));
            shape = shape.triangles(likely_range(temps, &margins, spot), [WHITE.alpha(0.15)]);
        }
        for &[y, feels] in self.curve(|h| h.feels).iter().step_by(2) {
            let [x, y] = spot([y, feels]);
            let almost_no_length_makes_a_dot = y + 0.01;
            let ends = ([x, y], [x, almost_no_length_makes_a_dot]);
            shape = shape.line(ends.0, ends.1, 1.7, LineCap::Round, WHITE.alpha(0.5));
        }
        line_coloured_by_heat(shape, temps, spot, 3.2, heat)
    }

    fn rain_from_the_right(&self, shape: Shape) -> Shape {
        const REACH_OF_THE_HEAVIEST: f32 = 120.0;
        let dry = self.sheet.width + 2.0;
        let bend = |(i, hour): (usize, &Hour)| {
            [dry - hour.wetness() * REACH_OF_THE_HEAVIEST, self.rows.middle_of_the_numbers(i as f32)]
        };
        let mut bends = vec![[dry, self.rows.y(0.0)]];
        bends.extend(self.hours.iter().enumerate().map(bend));
        bends.push([dry, self.rows.y(self.rows.count as f32)]);
        let surface = rounded(&bends);
        let edge_of_the_page: Vec<Point> = surface.iter().map(|&[_, y]| [dry, y]).collect();
        let mesh = mesh_between(&surface, &edge_of_the_page, |[x, _]| x < dry);
        if mesh.is_empty() {
            return shape;
        }
        shape.triangles(mesh, [WATER.alpha(0.16)]).stroke(surface, 1.2, WATER.alpha(0.22))
    }

    fn title(&self, room: [f32; 2]) -> El {
        let words = match self.title {
            Title::Barrys(comment) => self.s.hand().remark(comment, room, 1.0, WHITE.into()),
            Title::Printed(words) => print(words, 19.0, 600.0, WHITE),
        };
        el().absolute(24.0, 10.0).size(room[0], room[1]).items_end().child(words)
    }

    fn column_names(&self) -> Vec<El> {
        const LEAST_ROOM_FOR_ITS_NAME: f32 = 80.0;
        let (width, top) = (self.sheet.width, self.rows.top - 22.0);
        let Scale { left, right, .. } = self.temperatures;
        let name = |words: &str| print(words, 12.5, 400.0, WHITE.alpha(0.72));
        let rain = if self.hours.iter().any(Hour::is_snowy) { "Snow" } else { "Rain" };
        let mut names = vec![
            ending_at(100.0, top, name("Temp")),
            ending_at(138.0, top, name("Feels")),
            ending_at(width - 22.0, top, name(self.report.units.wind_unit())),
        ];
        names.extend(self.is_wet.then(|| ending_at(width - 72.0, top, name(rain))));
        if self.has_likely_range && right - left > LEAST_ROOM_FOR_ITS_NAME {
            names.push(row().absolute(left, top).w(right - left).justify_center().child(name("Likely range")));
        }
        names
    }

    fn line_for_a_finger(&self, temps: &[AlongAndValue]) -> Line {
        let point = |&[y, temp]: &AlongAndValue| PointOnTheLine { y, x: self.temperatures.x(temp), temp };
        Line { points: temps.iter().map(point).collect(), width: self.sheet.width, start: self.sheet.start }
    }

    fn move_the_marks_to(&self, row: usize, line: &Line) {
        let own = &self.s.classic;
        let follows_a_finger = own.held.is_some();
        if !follows_a_finger {
            own.marks.glide_or_appear_at(line, self.rows.middle_of_the_numbers(row as f32));
        }
        own.marks.turn(own.above);
    }

    fn glow_and_dot(&self) -> [El; 2] {
        let marks = &self.s.classic.marks;
        let glow = el()
            .key("picked")
            .absolute(0.0, 0.0)
            .size(self.sheet.width - 20.0, ROW)
            .radius(ROW / 2.0)
            .shadow(0.0, 26.0, WHITE.alpha(0.27))
            .live_offset(marks.glow.smooth(GLIDE))
            .transition(Transition::opacity());
        let dot = el()
            .key("dot")
            .absolute(0.0, 0.0)
            .size(DOT, DOT)
            .radius(DOT / 2.0)
            .fill(WHITE.into())
            .border(2.6, WHITE.into())
            .live_border(&marks.rim_of_the_dot)
            .live_offset(marks.dot.smooth(GLIDE))
            .transition(Transition::scale(0.3).combined(Transition::opacity()));
        [glow, dot]
    }

    fn hour_rows(&self, line: Line, is_bubble_open: bool) -> Vec<El> {
        let top = |(i, hour): (usize, &Hour)| TopOfAnHour { time: hour.time, y: self.rows.y(i as f32) };
        let grip = Grip { hours: self.hours.iter().enumerate().map(top).collect(), line, sheet: self.sheet };
        self.hours.iter().enumerate().map(|(i, hour)| self.hour_row(i, hour, &grip, is_bubble_open)).collect()
    }

    fn hour_row(&self, i: usize, hour: &Hour, grip: &Grip, is_bubble_open: bool) -> El {
        let (report, units, sheet) = (self.report, self.report.units, self.sheet);
        let (width, time, top) = (sheet.width, hour.time, self.rows.y(i as f32));
        let Scale { left, right, .. } = self.temperatures;
        let (name, temp, feels) = (report.name_of(hour), units.temp(hour.temp), units.temp(hour.feels));
        el().key(format!("hour{time}"))
            .absolute(10.0, top)
            .size(width - 20.0, ROW)
            .role("button")
            .label(format!("{name}, {temp}, feels like {feels}"))
            .pick(move |s, tx| s.pick_hour(time, sheet.start + top, sheet, tx))
            .child(print(name, 14.0, 400.0, WHITE.alpha(0.8)).absolute(12.0, 3.0))
            .child(ending_at(90.0, 2.0, print(temp, 16.0, 700.0, WHITE)))
            .child(ending_at(124.0, 3.0, print(feels, 14.0, 400.0, WHITE.alpha(0.72))))
            .child(ending_at(width - 82.0, 3.0, print(report.rain_of(hour, self.hours), 14.0, 600.0, WHITE)))
            .child(wind_arrow(hour.wind_from, WHITE).absolute(width - 69.0, 6.0))
            .child(ending_at(width - 32.0, 3.0, print(units.wind(hour.wind), 14.0, 400.0, WHITE)))
            .child(grip.takes_the_bubble_along_when_held(i, "handle", [left - 10.0, right - 10.0]))
            .child(grip.around_the_line(i, is_bubble_open))
    }

    fn sun_row(&self, SunRow { at, event }: &SunRow) -> El {
        let what = if event.is_sunset { "Sunset" } else { "Sunrise" };
        let clock = self.report.units.clock(self.report.zone.hour(event.time));
        let stays_the_same_row_when_the_marks_come_or_go = format!("sun{}", event.time);
        row()
            .key(stays_the_same_row_when_the_marks_come_or_go)
            .absolute(22.0, self.rows.y(at.floor()) + ROW)
            .h(SUN_ROW)
            .gap(7.0)
            .items_center()
            .child(sun_icon(self.mood.bar()))
            .child(print(format!("{what} {clock}"), 13.0, 600.0, WHITE.alpha(0.8)))
    }
}

pub fn light_averaged_around(
    along: f32,
    length_of_an_hour: f32,
    mood: Mood,
    sun: impl Fn(f32) -> SunHeight,
) -> LightAndGround {
    const STEPS_EACH_WAY: i32 = 8;
    const STEPS_PER_SPREAD: f32 = 4.0;
    let spread_that_calms_even_a_tropical_sunset = 2.0 * length_of_an_hour;
    let (mut sums, mut total) = ([[0.0; 3]; 2], 0.0);
    for step in -STEPS_EACH_WAY..=STEPS_EACH_WAY {
        let far = step as f32 / STEPS_PER_SPREAD;
        let weight = (-0.5 * far * far).exp();
        let sun = sun(along + far * spread_that_calms_even_a_tropical_sunset);
        for (sum, color) in sums.iter_mut().zip(mood.light_and_ground_under_the_hours(sun)) {
            *sum = std::array::from_fn(|i| sum[i] + color.0[i] * weight);
        }
        total += weight;
    }
    sums.map(|sum| Rgb(sum.map(|v| v / total)))
}

fn rounded(bends: &[Point]) -> Vec<Point> {
    const STEPS: usize = 10;
    let mut curve = vec![bends[0]];
    for pair in bends.windows(2) {
        let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
        let part = |k: usize| k as f32 / STEPS as f32;
        curve.extend((1..=STEPS).map(|k| [lerp(x0, x1, smoothstep(part(k))), lerp(y0, y1, part(k))]));
    }
    curve
}

fn ending_at(right: f32, top: f32, child: El) -> El {
    const WIDTH: f32 = 80.0;
    row().absolute(right - WIDTH, top).w(WIDTH).justify_end().child(child)
}

fn sun_icon(ink: Rgb) -> El {
    let ink = ink.into();
    let shape = Shape::new()
        .fill_svg("M4 10A4 4 0 0 1 12 10Z", ink)
        .stroke_svg("M0.5 10.5H15.5M8 0.5V3M1.5 3.500L3 5M14.5 3.500L13 5", 1.5, LineCap::Round, ink)
        .view_box(16.0, 12.0);
    canvas(shape).size(16.0, 12.0)
}
