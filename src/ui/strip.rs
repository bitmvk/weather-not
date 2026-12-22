//! The hours, running down the page. Each row sits on its own sky; the temperature is a line
//! between the columns and rain is water rising from the right edge.

use super::app::State;
use super::forecast::wind_arrow;
use super::palette::{Mood, Rgb, WATER, print_on};
use super::parts::print;
use crate::place::{Place, Zone};
use crate::weather::{Day, Forecast, HOUR, Hour, sun};
use rune::{Color, El, LineCap, Shape, ShapeGradient, Tx, canvas, el, row};

const ROW: f32 = 25.0;
/// Extra height of the row whose details are open.
const DRAWER: f32 = 50.0;
/// Height of a sunrise or sunset row.
const SUN_ROW: f32 = 24.0;
/// Where the first hour starts, below the title and the column names.
const TOP: f32 = 124.0;
const TAIL: f32 = 48.0;

/// Where things sit down the page. Positions are in hours from the first row and may fall
/// between rows, so the curve and the water stretch with the rows.
struct Rows {
    count: usize,
    /// Row index of the open hour.
    open: Option<usize>,
    /// Sunrise and sunset: position, time, and whether it is a sunset.
    suns: Vec<(f32, i64, bool)>,
}

impl Rows {
    fn y(&self, at: f32) -> f32 {
        let part = |start: f32| (at - start).clamp(0.0, 1.0);
        let open = self.open.map_or(0.0, |row| DRAWER * part(row as f32));
        let suns: f32 = self.suns.iter().map(|&(pos, ..)| SUN_ROW * part(pos.floor())).sum();
        TOP + at * ROW + open + suns
    }

    fn height(&self) -> f32 {
        self.y(self.count as f32) + TAIL
    }

    /// The part of a row that holds its numbers is at the row's top; the curve passes through
    /// the middle of that part.
    fn middle(&self, at: f32) -> f32 {
        let row = at.floor();
        let here = self.y(row) + ROW / 2.0;
        here + (at - row) * (self.y(row + 1.0) + ROW / 2.0 - here)
    }
}

/// The sky colour of one hour, softened with its neighbours so a passing cloud is not a stripe.
fn colors(place: &Place, hours: &[Hour]) -> Vec<Rgb> {
    let raw: Vec<Rgb> =
        hours.iter().map(|h| Mood::of(h).sky(sun::height(place.lat, place.lon, h.time + HOUR / 2))).collect();
    (0..raw.len())
        .map(|i| {
            let around = raw[i.saturating_sub(1)].mix(raw[(i + 1).min(raw.len() - 1)], 0.5);
            raw[i].mix(around, 0.5)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn view(
    s: &State,
    place: &Place,
    forecast: &Forecast,
    zone: &Zone,
    days: &[Day],
    above: Rgb,
    foot: Rgb,
    width: f32,
) -> El {
    let units = s.units();
    let day = s.day.and_then(|i| days.get(i));
    let range = day.map_or_else(|| forecast.next_day(s.now), |d| d.hours.clone());
    let hours = &forecast.hours[range.clone()];
    let count = hours.len();
    let skies = colors(place, hours);
    let start = hours[0].time;
    let end = start + count as i64 * HOUR;

    let mut suns = Vec::new();
    for midnight in [zone.midnight(start), zone.midnight(start) + 24 * HOUR] {
        if let sun::Sun::Rises { rise, set } = sun::day(place.lat, place.lon, midnight) {
            for (time, sets) in [(rise, false), (set, true)] {
                if (start..end).contains(&time) {
                    suns.push(((time - start) as f32 / HOUR as f32, time, sets));
                }
            }
        }
    }
    let open = s.hour.filter(|h| range.contains(h)).map(|h| h - range.start);
    let rows = Rows { count, open, suns };
    let height = rows.height();

    // Backdrop: a band from each hour's colour to the next. Bands overlap by a point, or the
    // page's colour shows through where they meet.
    let mut stops = vec![(0.0, above), (TOP - 40.0, skies[0])];
    stops.extend(skies.iter().enumerate().map(|(i, &sky)| (rows.middle(i as f32), sky)));
    stops.push((height, foot));
    let mut shape = stops.windows(2).fold(Shape::new(), |shape, band| {
        let ((from, upper), (to, lower)) = (band[0], band[1]);
        let colors = [(0.0, upper.into()), (1.0, lower.into())];
        let overlap = if to < height { 1.0 } else { 0.0 };
        shape.rect_gradient(
            [0.0, from, width, to - from + overlap],
            ShapeGradient::linear([0.0, from], [0.0, to], colors),
        )
    });

    // Water: comes in from the right with the chance and amount of rain. Drawn as triangles, since
    // Rune's fill leaves square notches in a curved shape this tall.
    let wet: Vec<f32> = hours.iter().map(Hour::wetness).collect();
    let dry = width + 2.0;
    let mut bends = vec![[dry, rows.y(0.0)]];
    bends.extend(wet.iter().enumerate().map(|(i, w)| [dry - w * 120.0, rows.middle(i as f32)]));
    bends.push([dry, rows.y(count as f32)]);
    let mut edge = vec![bends[0]];
    for bend in bends.windows(2) {
        let ([x0, y0], [x1, y1]) = (bend[0], bend[1]);
        edge.extend((1..=10).map(|k| {
            let t = k as f32 / 10.0;
            [x0 + (x1 - x0) * t * t * (3.0 - 2.0 * t), y0 + (y1 - y0) * t]
        }));
    }
    let mut mesh = Vec::new();
    for pair in edge.windows(2).filter(|pair| pair[0][0] < dry || pair[1][0] < dry) {
        let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
        mesh.extend([[x0, y0], [dry, y0], [dry, y1], [x0, y0], [dry, y1], [x1, y1]]);
    }
    if !mesh.is_empty() {
        let colors = vec![WATER.alpha(0.34); mesh.len()];
        shape = shape.triangles(mesh, colors).stroke(edge, 1.2, WATER.alpha(0.3));
    }

    // Temperature: a solid line, and dots for what it feels like.
    let coldest = hours.iter().map(|h| h.temp.min(h.feels)).fold(f32::MAX, f32::min);
    let warmest = hours.iter().map(|h| h.temp.max(h.feels)).fold(f32::MIN, f32::max);
    let (left, right) = (146.0, width - 126.0);
    let x = |t: f32| left + (t - coldest) / (warmest - coldest).max(1.0) * (right - left);
    let last = count as f32 - 1.0;
    let temps: Vec<f32> = hours.iter().map(|h| h.temp).collect();
    let feels: Vec<f32> = hours.iter().map(|h| h.feels).collect();
    let hidden = |at: f32| open.is_some_and(|row| at > row as f32 && at < row as f32 + 1.0);
    for i in 0..count - 1 {
        if hidden(i as f32 + 0.5) {
            continue;
        }
        let ink = print_on(skies[i]).mix(print_on(skies[i + 1]), 0.5);
        // Neighbouring hours can need opposite inks; switch cleanly instead of fading to grey.
        let ink = if ink.contrast(skies[i]) < 3.0 { print_on(skies[i]) } else { ink };
        let line: Vec<[f32; 2]> = (0..=6)
            .map(|k| (i as f32 + k as f32 / 6.0).min(last))
            .map(|at| [x(smooth(&temps, at)), rows.middle(at)])
            .collect();
        shape = shape.stroke_with_round(line, 3.0, ink.into());
        for k in 0..4 {
            let at = i as f32 + k as f32 / 4.0;
            let dot = [x(smooth(&feels, at)), rows.middle(at)];
            shape = shape.line(dot, [dot[0], dot[1] + 0.01], 1.9, LineCap::Round, ink.alpha(0.85));
        }
    }

    let has_chance = hours.iter().any(|h| h.chance.is_some());
    let snowy = hours.iter().any(|h| h.snow >= 0.1);
    let mut page = el().key("strip").size(width, height).child(canvas(shape).absolute(0.0, 0.0).size(width, height));
    page = page.child(title(s, zone, day, skies[0], width));
    let head = |words: &str| print(words, 12.5, 400.0, print_on(skies[0]).alpha(0.9));
    page = page.child(ends(head("Temp"), 100.0, TOP - 22.0)).child(ends(head("Feels"), 138.0, TOP - 22.0)).child(ends(
        head(units.wind_unit()),
        width - 22.0,
        TOP - 22.0,
    ));
    if wet.iter().any(|&w| w > 0.0) {
        let what = if snowy { "Snow" } else { "Rain" };
        page = page.child(ends(head(what), width - 72.0, TOP - 22.0));
    }

    for (i, hour) in hours.iter().enumerate() {
        let ink = print_on(skies[i]);
        let top = rows.y(i as f32);
        let is_open = open == Some(i);
        let name = if day.is_none() && i == 0 { "Now".to_owned() } else { units.clock(zone.hour(hour.time)) };
        let rain = match hour.chance {
            Some(chance) if chance >= 0.05 && hour.wetness() > 0.0 => format!("{:.0}%", chance * 100.0),
            // Without percentages the amount has to do.
            None if !has_chance && hour.water >= 0.05 => units.rain(hour.water).replace(" mm", "").replace(" in", ""),
            _ => String::new(),
        };
        // Too little to show in these units.
        let rain = if rain.contains(|c: char| matches!(c, '1'..='9')) { rain } else { String::new() };
        let label = format!("{name}, {}, feels like {}", units.temp(hour.temp), units.temp(hour.feels));
        let index = range.start + i;
        let mut line = el()
            .key(format!("hour{index}"))
            .absolute(10.0, top)
            .size(width - 20.0, if is_open { ROW + DRAWER } else { ROW })
            .radius(14.0)
            .fill(ink.alpha(if is_open { 0.15 } else { 0.0 }))
            .role("button")
            .label(label)
            .on_press(move |s: &mut State| s.pick_hour(index))
            .child(print(name, 14.0, 400.0, ink.alpha(0.88)).absolute(12.0, 3.0))
            .child(ends(print(units.temp(hour.temp), 16.0, 700.0, ink), 90.0, 2.0))
            .child(ends(print(units.temp(hour.feels), 14.0, 400.0, ink.alpha(0.85)), 124.0, 3.0))
            .child(ends(print(rain, 14.0, 600.0, ink), width - 82.0, 3.0))
            .child(wind_arrow(hour.wind_from, ink).absolute(width - 69.0, 6.0))
            .child(ends(print(units.wind(hour.wind), 14.0, 400.0, ink), width - 32.0, 3.0));
        if is_open {
            line = line.child(drawer(s, hour, ink, width - 20.0));
        }
        page = page.child(line);
    }
    for &(at, time, sets) in &rows.suns {
        let row_index = at.floor() as usize;
        let top = rows.y(at.floor()) + ROW + if open == Some(row_index) { DRAWER } else { 0.0 };
        let ink = print_on(skies[row_index]);
        let words = format!("{} {}", if sets { "Sunset" } else { "Sunrise" }, units.clock(zone.hour(time)));
        page = page.child(
            row()
                .absolute(22.0, top)
                .h(SUN_ROW)
                .gap(7.0)
                .items_center()
                .child(sun_icon(ink))
                .child(print(words, 13.0, 600.0, ink)),
        );
    }
    page
}

/// Barry's line about the next 24 hours, or a printed title for a day picked in the week.
fn title(s: &State, zone: &Zone, day: Option<&Day>, sky: Rgb, width: f32) -> El {
    let room = [width - 46.0, 78.0];
    let ink = print_on(sky);
    let Some(day) = day else {
        let words = if s.is_serious() {
            print("The next 24 hours", 19.0, 600.0, ink)
        } else {
            s.hand().remark(&s.script.hours, room, 1.0, ink.into())
        };
        return el().absolute(24.0, 10.0).size(room[0], room[1]).items_end().child(words);
    };
    let units = s.units();
    let what = if day.snow >= 1.0 {
        "snow likely"
    } else if day.is_wet() {
        "rain likely"
    } else {
        "dry"
    };
    let name = zone.weekday(day.start + 12 * HOUR);
    let words = format!("{name}, {} to {}, {what}", units.temp(day.low), units.temp(day.high));
    el().absolute(24.0, 10.0)
        .size(room[0], room[1])
        .items_end()
        .justify_between()
        .child(print(words, 19.0, 600.0, ink).wrap().w(room[0] - 76.0))
        .child(
            el().size(66.0, 44.0)
                .center()
                .radius(22.0)
                .fill(ink.alpha(0.14))
                .role("button")
                .label("Back to the next 24 hours")
                .on_press(|s: &mut State, _: &mut Tx| {
                    s.day = None;
                    s.hour = None;
                })
                .child(print("Now", 15.0, 600.0, ink)),
        )
}

/// The details of an open hour.
fn drawer(s: &State, hour: &Hour, ink: Rgb, width: f32) -> El {
    let units = s.units();
    let mut facts: Vec<(&str, String)> = Vec::new();
    if let Some(gust) = hour.gust {
        facts.push(("Gusts", format!("{} {}", units.wind(gust), units.wind_unit())));
    }
    facts.push(("Humidity", format!("{:.0}%", hour.humidity)));
    if hour.snow >= 0.05 {
        facts.push(("Snow", units.snow(hour.snow)));
    } else {
        facts.push(("Rain", units.rain(hour.water)));
    }
    if let Some(uv) = hour.uv {
        facts.push(("UV", format!("{uv:.0}")));
    } else if let Some(cloud) = hour.cloud {
        facts.push(("Cloud", format!("{:.0}%", cloud * 100.0)));
    }
    row().absolute(12.0, ROW + 2.0).w(width - 24.0).justify_between().children(facts.into_iter().map(
        |(name, value)| {
            rune::col().child(print(name, 12.5, 400.0, ink.alpha(0.88))).child(print(value, 15.0, 700.0, ink))
        },
    ))
}

/// Places an element so its right edge is at `right`.
fn ends(child: El, right: f32, top: f32) -> El {
    row().absolute(right - 80.0, top).w(80.0).justify_end().child(child)
}

fn sun_icon(ink: Rgb) -> El {
    let ink = ink.into();
    let shape = Shape::new()
        .fill_svg("M4 10A4 4 0 0 1 12 10Z", ink)
        .stroke_svg("M0.5 10.5H15.5M8 0.5V3M1.5 3.500L3 5M14.5 3.500L13 5", 1.5, LineCap::Round, ink)
        .view_box(16.0, 12.0);
    canvas(shape).size(16.0, 12.0)
}

/// A smooth curve through hourly values (Catmull-Rom).
fn smooth(values: &[f32], at: f32) -> f32 {
    let last = values.len() - 1;
    let i = (at.floor() as usize).min(last);
    let t = at - i as f32;
    let v = |k: usize| values[k.min(last)];
    let (a, b, c, d) = (values[i.saturating_sub(1)], v(i), v(i + 1), v(i + 2));
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}

/// Adds round-ended lines, which `Shape` only offers one segment at a time.
trait RoundStroke {
    fn stroke_with_round(self, points: Vec<[f32; 2]>, width: f32, color: Color) -> Shape;
}

impl RoundStroke for Shape {
    fn stroke_with_round(self, points: Vec<[f32; 2]>, width: f32, color: Color) -> Shape {
        points.windows(2).fold(self, |shape, p| shape.line(p[0], p[1], width, LineCap::Round, color))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_make_room() {
        let rows = Rows { count: 24, open: Some(3), suns: vec![(5.4, 0, false)] };
        assert_eq!(rows.y(3.0), TOP + 3.0 * ROW);
        assert_eq!(rows.y(4.0), TOP + 4.0 * ROW + DRAWER);
        assert_eq!(rows.y(6.0), TOP + 6.0 * ROW + DRAWER + SUN_ROW);
        assert!((0..240).all(|k| rows.y(k as f32 / 10.0) < rows.y((k + 1) as f32 / 10.0)));
    }

    #[test]
    fn curve_passes_through_the_hours() {
        let values = [3.0, 5.0, 4.0, 8.0];
        for (i, v) in values.iter().enumerate() {
            assert!((smooth(&values, i as f32) - v).abs() < 1e-4);
        }
    }
}
