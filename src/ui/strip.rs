//! The hours, running down the page. They share one calm ground that is a little lighter by day;
//! the temperature is a line between the columns and rain is water rising from the right edge.

use super::app::State;
use super::forecast::wind_arrow;
use super::palette::{Mood, Rgb, WATER, WHITE, heat};
use super::parts::print;
use crate::place::{Place, Zone};
use crate::weather::{Day, Forecast, HOUR, Hour, sun};
use rune::{El, LineCap, Shape, ShapeGradient, Spring, Transition, Tx, canvas, el, row};

const ROW: f32 = 25.0;
/// Height of a sunrise or sunset row.
const SUN_ROW: f32 = 20.0;
const TAIL: f32 = 48.0;
/// How the marks of the picked hour move.
const GLIDE: Spring = Spring::new(0.32, 0.0);

/// Where things sit down the page. Positions are in hours from the first row and may fall
/// between rows, so the curve and the water stretch with the rows.
struct Rows {
    /// Where the first hour starts, below the title and the column names.
    top: f32,
    count: usize,
    /// Sunrise and sunset: position, time, and whether it is a sunset.
    suns: Vec<(f32, i64, bool)>,
}

impl Rows {
    fn y(&self, at: f32) -> f32 {
        let part = |start: f32| (at - start).clamp(0.0, 1.0);
        let suns: f32 = self.suns.iter().map(|&(pos, ..)| SUN_ROW * part(pos.floor())).sum();
        self.top + at * ROW + suns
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

/// The ground at a time of day.
pub fn ground(place: &Place, time: i64, mood: Mood) -> Rgb {
    let (height, _) = sun::height(place.lat, place.lon, time);
    mood.ground(((height + 6.0) / 12.0).clamp(0.0, 1.0))
}

/// `covered` is how much of the screen's bottom the bar takes when an hour's details are open.
pub fn view(
    s: &State,
    place: &Place,
    forecast: &Forecast,
    zone: &Zone,
    days: &[Day],
    mood: Mood,
    [width, covered]: [f32; 2],
) -> El {
    let units = s.units();
    let day = s.day.and_then(|i| days.get(i));
    let range = day.map_or_else(|| forecast.next_day(s.now), |d| d.hours.clone());
    let hours = &forecast.hours[range.clone()];
    let count = hours.len();
    let grounds: Vec<Rgb> = hours.iter().map(|hour| ground(place, hour.time + HOUR / 2, mood)).collect();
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
    // Barry can need three lines; a printed title only one.
    let top = if day.is_some() || s.is_serious() { 90.0 } else { 124.0 };
    let rows = Rows { top, count, suns };
    let height = rows.height();

    // A band from each hour's colour to the next. Bands overlap by a point, or the page's colour
    // shows through where they meet.
    let mut stops = vec![(0.0, ground(place, s.now, mood)), (top - 40.0, grounds[0])];
    stops.extend(grounds.iter().enumerate().map(|(i, &color)| (rows.middle(i as f32), color)));
    stops.push((height, mood.foot()));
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
        let colors = vec![WATER.alpha(0.16); mesh.len()];
        shape = shape.triangles(mesh, colors).stroke(edge, 1.2, WATER.alpha(0.22));
    }

    // Temperature: a line coloured by how warm it is, a glow around it for where it is likely to
    // end up, and dots for what it feels like.
    let is_wet = wet.iter().any(|&w| w > 0.0);
    let margin = |h: &Hour| h.margin.unwrap_or(0.0);
    let coldest = hours.iter().map(|h| (h.temp - margin(h)).min(h.feels)).fold(f32::MAX, f32::min);
    let warmest = hours.iter().map(|h| (h.temp + margin(h)).max(h.feels)).fold(f32::MIN, f32::max);
    let (left, right) = (146.0, width - if is_wet { 126.0 } else { 88.0 });
    let x = |t: f32| left + (t - coldest) / (warmest - coldest).max(1.0) * (right - left);
    let curve = |value: fn(&Hour) -> f32| {
        flow(&hours.iter().enumerate().map(|(i, h)| [rows.middle(i as f32), value(h)]).collect::<Vec<_>>())
    };
    let (temps, feels, margins) = (curve(|h| h.temp), curve(|h| h.feels), curve(margin));
    let has_margin = hours.iter().any(|h| h.margin.is_some());
    if has_margin {
        // Rings inside each other add up, so it is strongest along the line and fades outwards.
        const RINGS: usize = 9;
        for ring in 1..=RINGS {
            let part = ring as f32 / RINGS as f32;
            let (mut mesh, mut colors) = (Vec::new(), Vec::new());
            for (pair, m) in temps.windows(2).zip(margins.windows(2)) {
                let [(a, b), (c, d)] = [0, 1].map(|k| {
                    let ([y, temp], reach) = (pair[k], m[k][1] * part);
                    ([x(temp - reach), y], [x(temp + reach), y])
                });
                mesh.extend([a, b, d, a, d, c]);
                colors.extend([heat(pair[0][1]).alpha(0.045); 2]);
            }
            shape = shape.triangles(mesh, colors);
        }
    }
    for &[y, feels] in feels.iter().step_by(2) {
        shape = shape.line([x(feels), y], [x(feels), y + 0.01], 1.7, LineCap::Round, WHITE.alpha(0.5));
    }
    for pair in temps.windows(2) {
        let [[y0, a], [y1, b]] = [pair[0], pair[1]];
        shape = shape.line([x(a), y0], [x(b), y1], 3.2, LineCap::Round, heat((a + b) / 2.0).into());
    }

    let has_chance = hours.iter().any(|h| h.chance.is_some());
    let snowy = hours.iter().any(|h| h.snow >= 0.1);
    let mut page = el().key("strip").size(width, height).child(canvas(shape).absolute(0.0, 0.0).size(width, height));
    page = page.child(title(s, zone, day, [width - 46.0, top - 46.0]));
    let head = |words: &str| print(words, 12.5, 400.0, WHITE.alpha(0.72));
    page = page.child(ends(head("Temp"), 100.0, top - 22.0)).child(ends(head("Feels"), 138.0, top - 22.0)).child(ends(
        head(units.wind_unit()),
        width - 22.0,
        top - 22.0,
    ));
    if is_wet {
        let what = if snowy { "Snow" } else { "Rain" };
        page = page.child(ends(head(what), width - 72.0, top - 22.0));
    }

    if has_margin && right - left > 80.0 {
        page =
            page.child(row().absolute(left, top - 22.0).w(right - left).justify_center().child(head("Likely range")));
    }

    if let Some(i) = open {
        // These two keep their keys, so they glide when another hour is picked.
        let top = rows.y(i as f32);
        page = page
            .child(
                el().key("picked")
                    .absolute(10.0, top)
                    .size(width - 20.0, ROW)
                    .radius(ROW / 2.0)
                    .fill(WHITE.alpha(0.13))
                    .motion(GLIDE)
                    .transition(Transition::opacity()),
            )
            .child({
                let temp = temps.iter().find(|p| p[0] >= top + ROW / 2.0).map_or(hours[i].temp, |p| p[1]);
                el().key("dot")
                    .absolute(x(temp) - 6.0, top + ROW / 2.0 - 6.0)
                    .size(12.0, 12.0)
                    .radius(6.0)
                    .fill(WHITE.into())
                    .border(2.6, heat(temp).into())
                    .motion(GLIDE)
                    .transition(Transition::scale(0.3).combined(Transition::opacity()))
            })
            // Marks what has to stay in sight once the bar has grown.
            .child(el().key("reach").absolute(0.0, top).size(1.0, ROW + covered));
    }

    for (i, hour) in hours.iter().enumerate() {
        let top = rows.y(i as f32);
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
        let line = el()
            .key(format!("hour{index}"))
            .absolute(10.0, top)
            .size(width - 20.0, ROW)
            .role("button")
            .label(label)
            .on_press(move |s: &mut State, tx: &mut Tx| s.pick_hour(index, tx))
            .child(print(name, 14.0, 400.0, WHITE.alpha(0.8)).absolute(12.0, 3.0))
            .child(ends(print(units.temp(hour.temp), 16.0, 700.0, WHITE), 90.0, 2.0))
            .child(ends(print(units.temp(hour.feels), 14.0, 400.0, WHITE.alpha(0.72)), 124.0, 3.0))
            .child(ends(print(rain, 14.0, 600.0, WHITE), width - 82.0, 3.0))
            .child(wind_arrow(hour.wind_from, WHITE).absolute(width - 69.0, 6.0))
            .child(ends(print(units.wind(hour.wind), 14.0, 400.0, WHITE), width - 32.0, 3.0));
        page = page.child(line);
    }
    for &(at, time, sets) in &rows.suns {
        let top = rows.y(at.floor()) + ROW;
        let words = format!("{} {}", if sets { "Sunset" } else { "Sunrise" }, units.clock(zone.hour(time)));
        page = page.child(
            row().absolute(22.0, top).h(SUN_ROW).gap(7.0).items_center().child(sun_icon(mood.bar())).child(print(
                words,
                13.0,
                600.0,
                WHITE.alpha(0.8),
            )),
        );
    }
    page
}

/// Barry's line about the next 24 hours, or a printed title for a day picked in the week.
fn title(s: &State, zone: &Zone, day: Option<&Day>, room: [f32; 2]) -> El {
    let Some(day) = day else {
        let words = if s.is_serious() {
            print("The next 24 hours", 19.0, 600.0, WHITE)
        } else {
            s.hand().remark(&s.script.hours, room, 1.0, WHITE.into())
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
        .child(print(words, 19.0, 600.0, WHITE).wrap().w(room[0] - 76.0))
        .child(
            el().size(66.0, 44.0)
                .center()
                .radius(22.0)
                .fill(WHITE.alpha(0.14))
                .role("button")
                .label("Back to the next 24 hours")
                .on_press(|s: &mut State, _: &mut Tx| {
                    s.day = None;
                    s.hour = None;
                })
                .child(print("Now", 15.0, 600.0, WHITE)),
        )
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

/// A flowing curve along hourly values, given and returned as `[y, value]`. It rounds off the small
/// steps between hours, so it can pass a fraction of a degree beside one.
fn flow(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    /// How far down the page an hour has its say, in points.
    const REACH: f32 = 1.5 * ROW;
    const STEP: f32 = 4.0;
    let (first, last) = (points[0][0], points[points.len() - 1][0]);
    let steps = ((last - first) / STEP).ceil();
    (0..=steps as usize)
        .map(|k| {
            let y = first + (last - first) * k as f32 / steps;
            // A straight line fitted to the hours nearby, the nearest counting most.
            let [mut w, mut wd, mut wdd, mut wv, mut wdv] = [0.0_f32; 5];
            for &[at, value] in points {
                let d = at - y;
                let weight = (-0.5 * (d / REACH).powi(2)).exp();
                w += weight;
                wd += weight * d;
                wdd += weight * d * d;
                wv += weight * value;
                wdv += weight * d * value;
            }
            [y, (wdd * wv - wd * wdv) / (wdd * w - wd * wd)]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_make_room_for_the_sun() {
        let rows = Rows { top: 100.0, count: 24, suns: vec![(5.4, 0, false)] };
        assert_eq!(rows.y(3.0), 100.0 + 3.0 * ROW);
        assert_eq!(rows.y(6.0), 100.0 + 6.0 * ROW + SUN_ROW);
        assert!((0..240).all(|k| rows.y(k as f32 / 10.0) < rows.y((k + 1) as f32 / 10.0)));
    }

    #[test]
    fn curve_stays_close_to_the_hours() {
        let hours: Vec<[f32; 2]> =
            (0..24).map(|i| [i as f32 * ROW, 24.0 + 6.0 * (i as f32 / 24.0 * std::f32::consts::TAU).cos()]).collect();
        let curve = flow(&hours);
        for [y, value] in hours {
            let near = curve.iter().min_by(|a, b| (a[0] - y).abs().total_cmp(&(b[0] - y).abs())).unwrap();
            assert!((near[1] - value).abs() < 0.7, "{} for {value}", near[1]);
        }
    }
}
