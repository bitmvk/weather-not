//! The widget with the next 24 hours: the app's hours lying on their side. Daylight falls on them
//! from above, the temperature is a line coloured by how warm it is, and rain rises from below.

use super::strip::{calm, flow};
use super::widget::{EDGE, GAP, WARNING, around, bend, print_width, warning_row, water};
use crate::ui::face::{Face, chance, on_tap};
use crate::ui::parts::print;
use crate::ui::sky;
use crate::ui::widget::Tap;
use crate::weather::{HOUR, Hour, sun};
use rune::{El, LineCap, Shape, canvas, el, row};

/// Hours that one tap covers.
const REACH: usize = 3;

pub fn view(face: &Face) -> El {
    let [width, height] = face.size;
    let (units, ink) = (face.units(), face.chart_ink());
    let zone = face.place.zone();
    let mut hours = face.forecast.hours[face.forecast.next_day(face.widget.now)].to_vec();
    if width < 260.0 {
        hours.truncate(13);
    }
    hours[0].temp = face.now.temp;
    let hours = &hours[..];
    let start = hours[0].time;
    let wide = width / (hours.len() - 1) as f32;

    let light = || {
        let sun_at = |x: f32| {
            sun::height(face.place.lat, face.place.lon, start + ((x.clamp(0.0, width) / wide) * HOUR as f32) as i64)
        };
        let colors =
            std::array::from_fn(|i| calm(i as f32 / (sky::GROUND - 1) as f32 * width, wide, face.look.mood, sun_at));
        sky::ground(colors, true).absolute(0.0, 0.0).size(width, height)
    };

    let wet: Vec<[f32; 2]> = hours.iter().enumerate().map(|(i, h)| [i as f32 * wide, h.wetness()]).collect();
    let deep = height * 0.62;
    let mut shape = water(Shape::new(), face.size, ink, true, |x| deep * bend(&wet, x));

    // Temperature, with the pale band it is likely to end up in.
    let head = if face.is_low() { 36.0 } else { 69.0 };
    let foot = if face.is_low() { 46.0 } else { 56.0 };
    let margin = |h: &Hour| h.margin.unwrap_or(0.0);
    let coldest = hours.iter().map(|h| h.temp).fold(f32::MAX, f32::min);
    let warmest = hours.iter().map(|h| h.temp).fold(f32::MIN, f32::max);
    let (top, bottom) = (head + 20.0, height - foot);
    // A day that hardly changes should look like one.
    let spare = ((4.0 - (warmest - coldest)) / 2.0).max(0.0);
    let y = |t: f32| bottom - (t - coldest + spare) / (warmest - coldest + 2.0 * spare) * (bottom - top);
    let curve = |value: fn(&Hour) -> f32| {
        flow(&hours.iter().enumerate().map(|(i, h)| [i as f32 * wide, value(h)]).collect::<Vec<_>>(), wide)
    };
    let (temps, margins) = (curve(|h| h.temp), curve(margin));
    if hours.iter().any(|h| h.margin.is_some()) {
        let mut band = Vec::new();
        for (pair, m) in temps.windows(2).zip(margins.windows(2)) {
            let [(a, b), (c, d)] = [0, 1].map(|k| {
                let ([x, temp], [_, margin]) = (pair[k], m[k]);
                ([x, y(temp - margin)], [x, y(temp + margin)])
            });
            band.extend([a, b, d, a, d, c]);
        }
        shape = shape.triangles(band, [ink.alpha(0.13)]);
    }
    for pair in temps.windows(2) {
        let [[x0, a], [x1, b]] = [pair[0], pair[1]];
        shape = shape.line([x0, y(a)], [x1, y(b)], 3.6, LineCap::Round, face.heat((a + b) / 2.0).into());
    }

    let words = match face.warning() {
        Some(title) => print_width(title, WARNING, 700.0) + GAP,
        // The temperature matters more than his comment where there is not room for both.
        None if face.is_low() && width < 290.0 => 0.0,
        None => 116.0 + GAP,
    };
    let (reading, wide_reading) = face.reading(if face.is_low() { 26.0 } else { 34.0 }, ink, words);
    let title = title(face, [width - 2.0 * EDGE - wide_reading - GAP, head - 14.0]);

    let middle = |words: El, x: f32, top: f32| {
        let left = (x - 30.0).clamp(EDGE - 6.0, width - EDGE + 6.0 - 60.0);
        let place = row().absolute(left, top).w(60.0);
        let place = match x {
            x if x < 24.0 => place,
            x if x > width - 24.0 => place.justify_end(),
            _ => place.justify_center(),
        };
        place.child(words)
    };
    // The warmest and the coldest say how the line is to be read.
    let find = |temp: f32| hours.iter().position(|h| h.temp == temp).unwrap_or(0) as f32 * wide;
    let ends = [(warmest, true), (coldest, false)].into_iter().map(|(temp, above)| {
        let x = find(temp);
        // At the edges the label stands beside its hour.
        let (high, low) = around(&temps, x.clamp(24.0, width - 24.0));
        // Under the line after all where the name of the place is in the way.
        let above = above && (x < width - EDGE - wide_reading - 20.0 || y(high) > head + 30.0);
        middle(print(units.temp(temp), 14.0, 700.0, ink), x, if above { y(high) - 22.0 } else { y(low) + 5.0 })
    });
    // How likely the most likely rain is, down in the water, where the coldest is not in the way.
    let wettest = hours
        .iter()
        .enumerate()
        .filter(|(i, _)| (*i as f32 * wide - find(coldest)).abs() > 52.0)
        .max_by(|a, b| a.1.chance.unwrap_or(0.0).total_cmp(&b.1.chance.unwrap_or(0.0)));
    let rain = wettest.filter(|_| !face.is_low()).and_then(|(i, hour)| {
        let words = chance(hour.chance.filter(|_| hour.wetness() > 0.0))?;
        Some(middle(print(words, 12.0, 700.0, ink), i as f32 * wide, height - 41.0))
    });
    let every = if width < 330.0 { 6 } else { 4 };
    let names = hours.iter().enumerate().filter_map(|(i, hour)| {
        let clock = zone.hour(hour.time);
        let x = i as f32 * wide;
        let name = match i {
            0 => "Now".to_owned(),
            _ if (clock.round() as usize).is_multiple_of(every) && x > 66.0 && x < width - 24.0 => units.clock(clock),
            _ => return None,
        };
        Some(middle(print(name, 12.0, 400.0, ink.alpha(0.85)), x, height - 25.0))
    });

    let taps = hours.chunks(REACH).enumerate().map(|(i, part)| {
        let name = if i == 0 { "Now".to_owned() } else { units.clock(zone.hour(part[0].time)) };
        let left = (i * REACH) as f32 * wide;
        let zone = el().absolute(left, head).size((REACH as f32 * wide).min(width - left).max(0.0), height - head);
        on_tap(zone, Tap::Hour(part[0].time), format!("{name}, {}", units.temp(part[0].temp)))
    });

    face.sheet(light)
        .child(canvas(shape).absolute(0.0, 0.0).size(width, height))
        .child(reading)
        .children(title)
        .children(ends)
        .children(rain)
        .children(names)
        .children(taps)
}

/// Barry's comment on the hours, or a severe warning.
fn title(face: &Face, room: [f32; 2]) -> Option<El> {
    if room[0] < 100.0 && face.warning().is_none() {
        return None;
    }
    let ink = face.chart_ink();
    let hours = &face.widget.desk.script.hours;
    let (words, tap, label) = match face.warning() {
        Some(title) => (warning_row(title, room[0], ink), Tap::Alerts, title),
        None => (face.hand().remark(hours, room, 0.88, ink.into()), Tap::Open, hours.as_str()),
    };
    Some(on_tap(el().absolute(EDGE, 10.0).size(room[0], room[1]).child(words), tap, label.to_owned()))
}
