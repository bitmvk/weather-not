use super::bubble;
use super::chart::{
    curve_past_hours, likely_range, line_coloured_by_heat, mesh_as_a_fill_leaves_notches_in_a_tall_curve,
};
use super::marks::{DOT, GLIDE, Line, PointOnTheLine};
use super::sheet::{LIP, Sheet};
use crate::interpolation::{lerp, smoothstep};
use crate::report::{Report, SunEvent};
use crate::ui::app::State;
use crate::ui::palette::{Mood, Rgb, WATER, WHITE, heat};
use crate::ui::parts::{FeltPress, print, wind_arrow};
use crate::ui::sky;
use crate::units::{Celsius, Extent, UnixSeconds};
use crate::weather::sun::SunHeight;
use crate::weather::{HOUR, Hour};
use rune::{Drag, El, Haptic, ImpactStrength, LineCap, Phase, Shape, Transition, Tx, canvas, el, row};
use std::rc::Rc;

pub const ROW: f32 = 25.0;
const SUN_ROW: f32 = 20.0;

pub struct Strip {
    pub view: El,
    pub open_row: Option<f32>,
    pub bubble_that_reaches_past_the_hours: El,
}

pub fn view(
    s: &State,
    report: &Report,
    hours: &[Hour],
    name: &str,
    comment: Option<&str>,
    mood: Mood,
    sheet: Sheet,
) -> Strip {
    let (three_handwritten_lines, one_printed_line) = (124.0, 72.0);
    let top = if comment.is_some() { three_handwritten_lines } else { one_printed_line };
    let (start, count) = (hours[0].time, hours.len());
    let what_falls = report.what_falls_in(hours);
    let margin = |h: &Hour| h.margin.unwrap_or(0.0);
    let hours = Hours {
        s,
        report,
        hours,
        mood,
        sheet,
        rows: Rows::new(top, count, start, report.suns(start, start + count as i64 * HOUR)),
        what_falls,
        has_likely_range: hours.iter().any(|h| h.margin.is_some()),
        temps: Extent::of(hours.iter().flat_map(|h| [h.temp - margin(h), h.temp + margin(h), h.feels])),
        left_of_the_temps: 146.0,
        right_of_the_temps: sheet.width - if what_falls.is_some() { 126.0 } else { 88.0 },
    };
    hours.draw(name, comment)
}

struct Hours<'a> {
    s: &'a State,
    report: &'a Report<'a>,
    hours: &'a [Hour],
    mood: Mood,
    sheet: Sheet,
    rows: Rows,
    what_falls: Option<&'static str>,
    has_likely_range: bool,
    temps: Extent,
    left_of_the_temps: f32,
    right_of_the_temps: f32,
}

impl Hours<'_> {
    fn draw(&self, name: &str, comment: Option<&str>) -> Strip {
        let (s, sheet, marks) = (self.s, self.sheet, &self.s.classic.marks);
        let (width, height) = (sheet.width, self.rows.height());
        let temps = self.curve(|h| h.temp);
        let point = |&[y, temp]: &[f32; 2]| PointOnTheLine { y, x: self.x(temp), temp };
        let points = temps.iter().map(point).collect();
        let line = Line { points, width, start_of_the_hours: sheet.start_of_the_hours };

        let time = s.hour.filter(|_| !sheet.is_covered);
        let open = time.and_then(|time| self.hours.iter().position(|hour| hour.time == time));
        if s.hour.is_none() {
            marks.blend.borrow_mut().forget_the_card();
        }
        if let Some(i) = open {
            let follows_a_finger = s.classic.held_at_scroll.is_some();
            if !follows_a_finger {
                marks.glide_or_appear_at(&line, self.rows.middle_of_the_numbers(i as f32));
            }
            marks.turn(s.classic.side_of_the_bubble);
        }
        let layer_that_stays_when_empty_so_nothing_after_it_moves =
            || el().key("marks").absolute(0.0, 0.0).live_offset(&marks.way_left_to_the_finger);
        let glow_and_dot = open.into_iter().flat_map(|_| self.glow_and_dot());

        let top_of = |(i, hour): (usize, &Hour)| TopOfAnHour { time: hour.time, y: self.rows.y(i as f32) };
        let grip = Grip { hours: self.hours.iter().enumerate().map(top_of).collect(), line, sheet };
        let rows = self.hours.iter().enumerate().map(|(i, hour)| self.hour_row(i, hour, &grip, open.is_some()));
        let view = el()
            .key("strip")
            .size(width, height)
            .child(self.ground(height))
            .child(canvas(self.curves(&temps)).absolute(0.0, 0.0).size(width, height))
            .child(self.title(name, comment))
            .children(self.column_names())
            .child(layer_that_stays_when_empty_so_nothing_after_it_moves().children(glow_and_dot))
            .children(rows)
            .children(self.rows.suns.iter().map(|sun| self.sun_row(sun)));
        Strip {
            view,
            open_row: open.map(|i| self.rows.y(i as f32)),
            bubble_that_reaches_past_the_hours: layer_that_stays_when_empty_so_nothing_after_it_moves()
                .children(open.map(|_| bubble::view(s))),
        }
    }

    fn x(&self, temp: Celsius) -> f32 {
        let part = (temp - self.temps.least) / self.temps.length().max(1.0);
        self.left_of_the_temps + part * (self.right_of_the_temps - self.left_of_the_temps)
    }

    fn curve(&self, value: fn(&Hour) -> f32) -> Vec<[f32; 2]> {
        let middle = |i: usize| self.rows.middle_of_the_numbers(i as f32);
        let points: Vec<_> = self.hours.iter().enumerate().map(|(i, hour)| [middle(i), value(hour)]).collect();
        curve_past_hours(&points, ROW)
    }

    fn ground(&self, height: f32) -> El {
        const FADES_INTO_THE_WEEK_OVER: f32 = 90.0;
        let bottom_corners_out_of_sight = LIP;
        let tall = LIP + height + bottom_corners_out_of_sight;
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

    fn curves(&self, temps: &[[f32; 2]]) -> Shape {
        let spot = |[y, temp]: [f32; 2]| [self.x(temp), y];
        let mut shape = self.rain_from_the_right();
        if self.has_likely_range {
            let margins = self.curve(|h| h.margin.unwrap_or(0.0));
            shape = shape.triangles(likely_range(temps, &margins, spot), [WHITE.alpha(0.15)]);
        }
        for &[y, feels] in self.curve(|h| h.feels).iter().step_by(2) {
            let [x, y] = spot([y, feels]);
            let end_of_a_dot = [x, y + 0.01];
            shape = shape.line([x, y], end_of_a_dot, 1.7, LineCap::Round, WHITE.alpha(0.5));
        }
        line_coloured_by_heat(shape, temps, spot, 3.2, heat)
    }

    fn rain_from_the_right(&self) -> Shape {
        const REACH_OF_THE_HEAVIEST: f32 = 120.0;
        let dry = self.sheet.width + 2.0;
        let bend = |(i, hour): (usize, &Hour)| {
            [dry - hour.wetness() * REACH_OF_THE_HEAVIEST, self.rows.middle_of_the_numbers(i as f32)]
        };
        let mut bends = vec![[dry, self.rows.y(0.0)]];
        bends.extend(self.hours.iter().enumerate().map(bend));
        bends.push([dry, self.rows.y(self.rows.count as f32)]);
        let mut surface = vec![bends[0]];
        for pair in bends.windows(2) {
            const STEPS: usize = 10;
            let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
            let part = |k: usize| k as f32 / STEPS as f32;
            surface.extend((1..=STEPS).map(|k| [lerp(x0, x1, smoothstep(part(k))), lerp(y0, y1, part(k))]));
        }
        let edge_of_the_page: Vec<[f32; 2]> = surface.iter().map(|&[_, y]| [dry, y]).collect();
        let mesh = mesh_as_a_fill_leaves_notches_in_a_tall_curve(&surface, &edge_of_the_page, |[x, _]| x < dry);
        if mesh.is_empty() {
            return Shape::new();
        }
        Shape::new().triangles(mesh, [WATER.alpha(0.16)]).stroke(surface, 1.2, WATER.alpha(0.22))
    }

    fn title(&self, name: &str, comment: Option<&str>) -> El {
        let room = [self.sheet.width - 46.0, self.rows.top - 46.0];
        let words = match comment {
            Some(comment) => self.s.hand().remark(comment, room, 1.0, WHITE.into()),
            None => print(name, 19.0, 600.0, WHITE),
        };
        el().absolute(24.0, 10.0).size(room[0], room[1]).items_end().child(words)
    }

    fn column_names(&self) -> Vec<El> {
        let (width, top) = (self.sheet.width, self.rows.top - 22.0);
        let (left, right) = (self.left_of_the_temps, self.right_of_the_temps);
        let name = |words: &str| print(words, 12.5, 400.0, WHITE.alpha(0.72));
        let mut names = vec![
            ending_at(100.0, top, name("Temp")),
            ending_at(138.0, top, name("Feels")),
            ending_at(width - 22.0, top, name(self.report.units.wind_unit())),
        ];
        names.extend(self.what_falls.map(|rain| ending_at(width - 72.0, top, name(rain))));
        if self.has_likely_range && right - left > 80.0 {
            names.push(row().absolute(left, top).w(right - left).justify_center().child(name("Likely range")));
        }
        names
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

    fn hour_row(&self, i: usize, hour: &Hour, grip: &Grip, is_bubble_open: bool) -> El {
        let (report, units, sheet) = (self.report, self.report.units, self.sheet);
        let (width, time, top) = (sheet.width, hour.time, self.rows.y(i as f32));
        let (left, right) = (self.left_of_the_temps, self.right_of_the_temps);
        let (name, temp, feels) = (report.name_of(hour), units.temp(hour.temp), units.temp(hour.feels));
        el().key(format!("hour{time}"))
            .absolute(10.0, top)
            .size(width - 20.0, ROW)
            .role("button")
            .label(report.label_of(hour))
            .pick(move |s, tx| s.pick_hour(time, top, sheet, tx))
            .child(print(name, 14.0, 400.0, WHITE.alpha(0.8)).absolute(12.0, 3.0))
            .child(ending_at(90.0, 2.0, print(temp, 16.0, 700.0, WHITE)))
            .child(ending_at(124.0, 3.0, print(feels, 14.0, 400.0, WHITE.alpha(0.72))))
            .child(ending_at(width - 82.0, 3.0, print(report.rain_of(hour, self.hours), 14.0, 600.0, WHITE)))
            .child(wind_arrow(hour.wind_from, WHITE).absolute(width - 69.0, 6.0))
            .child(ending_at(width - 32.0, 3.0, print(units.wind(hour.wind), 14.0, 400.0, WHITE)))
            .child(grip.handle(i, "handle", [left - 10.0, right - 10.0]))
            .child(grip.thread(i, is_bubble_open))
    }

    fn sun_row(&self, SunRow { hours_from_the_first, event }: &SunRow) -> El {
        let same_row_when_the_marks_come_or_go = format!("sun{}", event.time);
        row()
            .key(same_row_when_the_marks_come_or_go)
            .absolute(22.0, self.rows.y(hours_from_the_first.floor()) + ROW)
            .h(SUN_ROW)
            .gap(7.0)
            .items_center()
            .child(sun_icon(self.mood.bar()))
            .child(print(self.report.words_of(event), 13.0, 600.0, WHITE.alpha(0.8)))
    }
}

struct SunRow {
    hours_from_the_first: f32,
    event: SunEvent,
}

struct Rows {
    top: f32,
    count: usize,
    suns: Vec<SunRow>,
}

impl Rows {
    fn new(top: f32, count: usize, start: UnixSeconds, suns: Vec<SunEvent>) -> Rows {
        let row = |event: SunEvent| SunRow { hours_from_the_first: (event.time - start) as f32 / HOUR as f32, event };
        Rows { top, count, suns: suns.into_iter().map(row).collect() }
    }

    fn y(&self, at: f32) -> f32 {
        let part_that_is_above = |row: f32| (at - row).clamp(0.0, 1.0);
        let suns: f32 =
            self.suns.iter().map(|sun| SUN_ROW * part_that_is_above(sun.hours_from_the_first.floor())).sum();
        self.top + at * ROW + suns
    }

    fn height(&self) -> f32 {
        self.y(self.count as f32) + 48.0
    }

    fn middle_of_the_numbers(&self, at: f32) -> f32 {
        let row = at.floor();
        let here = self.y(row) + ROW / 2.0;
        lerp(here, self.y(row + 1.0) + ROW / 2.0, at - row)
    }

    fn hours_from_the_first(&self, y: f32) -> f32 {
        let y = y.clamp(self.y(0.0), self.y(self.count as f32));
        let row = (0..self.count).rfind(|&i| self.y(i as f32) <= y).unwrap_or(0) as f32;
        row + (y - self.y(row)) / (self.y(row + 1.0) - self.y(row))
    }
}

#[derive(Clone, Copy)]
struct TopOfAnHour {
    time: UnixSeconds,
    y: f32,
}

#[derive(Clone)]
struct Grip {
    hours: Rc<[TopOfAnHour]>,
    line: Line,
    sheet: Sheet,
}

impl Grip {
    fn find(&self, row: usize, y_in_the_row: f32) -> (f32, TopOfAnHour) {
        let hours = &self.hours;
        let middle = |hour: TopOfAnHour| hour.y + ROW / 2.0;
        let y = (hours[row].y + y_in_the_row).clamp(middle(hours[0]), middle(hours[hours.len() - 1]));
        (y, *hours.iter().rfind(|hour| hour.y <= y).unwrap_or(&hours[0]))
    }

    fn grab(&self, s: &mut State, row: usize, y: f32, feel: ImpactStrength, tx: &mut Tx) {
        let (y, hour) = self.find(row, y);
        tx.haptic(Haptic::Impact(feel));
        s.classic.marks.grab(&self.line, y, s.hour.is_some());
        s.show_hour(hour.time, hour.y, true, self.sheet, tx);
    }

    fn follow(&self, s: &mut State, row: usize, y: f32, tx: &mut Tx) {
        let (y, hour) = self.find(row, y);
        s.classic.marks.follow(&self.line, y);
        s.slide_hour(hour.time, hour.y, self.sheet, tx);
    }

    fn handle(&self, row: usize, key: &'static str, [from, to]: [f32; 2]) -> El {
        let (grip, sheet, hour) = (self.clone(), self.sheet, self.hours[row]);
        el().key(key)
            .absolute(from, 0.0)
            .size(to - from, ROW)
            .pick(move |s, tx| s.pick_hour(hour.time, hour.y, sheet, tx))
            .on_long_press_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| match drag.phase {
                Phase::Down => grip.grab(s, row, drag.y, ImpactStrength::Heavy, tx),
                Phase::Move => grip.follow(s, row, drag.y, tx),
                Phase::Up => s.release_hour(),
            })
    }

    fn thread(&self, row: usize, needs_no_long_press: bool) -> El {
        const REACH_OF_A_FINGER: f32 = 36.0;
        const STILL_MAYBE_A_TAP: f32 = 0.0;
        const DRAGGING: f32 = 1.0;
        let across = [0.0, 0.5, 1.0].map(|part| self.line.at(self.hours[row].y + part * ROW).x);
        let Extent { least, most } = Extent::of(across);
        let thread = self.handle(row, "thread", [least - REACH_OF_A_FINGER, most + REACH_OF_A_FINGER]);
        if !needs_no_long_press {
            return thread;
        }
        let grip = self.clone();
        thread.on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| match drag.phase {
            Phase::Move if drag.data == STILL_MAYBE_A_TAP => {
                drag.data = DRAGGING;
                grip.grab(s, row, drag.y, ImpactStrength::Light, tx);
            }
            Phase::Move => grip.follow(s, row, drag.y, tx),
            Phase::Up if drag.data != STILL_MAYBE_A_TAP => s.release_hour(),
            Phase::Down | Phase::Up => tx.live_only(),
        })
    }
}

pub fn light_averaged_around(
    along: f32,
    length_of_an_hour: f32,
    mood: Mood,
    sun: impl Fn(f32) -> SunHeight,
) -> [Rgb; 2] {
    const STEPS_EACH_WAY: i32 = 8;
    const STEPS_PER_SPREAD: f32 = 4.0;
    let spread_that_calms_a_tropical_sunset = 2.0 * length_of_an_hour;
    let (mut sums, mut total) = ([[0.0; 3]; 2], 0.0);
    for step in -STEPS_EACH_WAY..=STEPS_EACH_WAY {
        let far = step as f32 / STEPS_PER_SPREAD;
        let weight = (-0.5 * far * far).exp();
        let sun = sun(along + far * spread_that_calms_a_tropical_sunset);
        for (sum, color) in sums.iter_mut().zip(mood.light_and_ground_under_the_hours(sun)) {
            *sum = std::array::from_fn(|i| sum[i] + color.0[i] * weight);
        }
        total += weight;
    }
    sums.map(|sum| Rgb(sum.map(|v| v / total)))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_make_room_for_the_sun() {
        let sunrise = SunEvent { time: 5 * HOUR + 24 * 60, is_sunset: false };
        let rows = Rows::new(100.0, 24, 0, vec![sunrise]);
        assert_eq!(rows.y(3.0), 100.0 + 3.0 * ROW);
        assert_eq!(rows.y(6.0), 100.0 + 6.0 * ROW + SUN_ROW);
        assert!((0..240).all(|k| rows.y(k as f32 / 10.0) < rows.y((k + 1) as f32 / 10.0)));
        for at in [0.0, 3.5, 5.7, 23.9] {
            assert!((rows.hours_from_the_first(rows.y(at)) - at).abs() < 0.001, "{at}");
        }
    }
}
