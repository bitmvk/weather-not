//! The widget with the week: the sky of every day, melting into the next, and the temperatures as
//! one ribbon that runs through them from each day's low to its high.

use super::widget::{EDGE, GAP, NAME, SIGN, WARNING, across, around, bend, print_width, warning_row, water};
use crate::ui::face::{Face, NARROW, chance, on_tap};
use crate::ui::palette::Rgb;
use crate::ui::parts::{print, sky_icon};
use crate::ui::sky::{self, Look};
use crate::ui::widget::Tap;
use crate::weather::{Day, HOUR, sun};
use rune::{El, LineCap, Shape, canvas, col, el, row};

/// The least room a day takes, in points.
const COLUMN: f32 = 44.0;
/// The least height with room for his comment.
const ROOMY: f32 = 215.0;

pub fn view(face: &Face) -> El {
    let [width, height] = face.size;
    let (units, ink) = (face.units(), face.chart_ink());
    let zone = face.place.zone();
    let mut days = face.forecast.days(&zone, face.widget.now);
    days.truncate(((width / COLUMN) as usize).max(2));
    let wide = width / days.len() as f32;
    let center = |i: usize| (i as f32 + 0.5) * wide;

    let skies = || {
        let of_day = |day: &Day| {
            let noon = sun::height(face.place.lat, face.place.lon, day.start + 12 * HOUR);
            Look::of_day(face.place, face.forecast, day).mood.ground(noon)
        };
        let colors: Vec<[Rgb; 2]> = days.iter().map(of_day).collect();
        sky::ground(
            std::array::from_fn(|k| {
                let at =
                    (k as f32 / (sky::GROUND - 1) as f32 * days.len() as f32 - 0.5).clamp(0.0, (days.len() - 1) as f32);
                let (i, t) = (at.floor() as usize, at.fract());
                let next = colors[(i + 1).min(days.len() - 1)];
                [0, 1].map(|part| colors[i][part].mix(next[part], t * t * (3.0 - 2.0 * t)))
            }),
            true,
        )
        .absolute(0.0, 0.0)
        .size(width, height)
    };

    // From the top: his comment if it fits, the names, the skies, the ribbon and the chance of rain.
    let is_low = face.is_low();
    // The name of a chosen place, with his comment under it or a warning beside it.
    let most = width - 2.0 * EDGE;
    let is_roomy = height >= ROOMY;
    let room =
        face.warning().filter(|_| !is_roomy).map_or(most, |title| most - print_width(title, WARNING, 700.0) - GAP);
    let name = face.sign(room.max(NAME), ink);
    let sign = if name.is_some() { SIGN + 3.0 } else { 0.0 };
    let title = match &name {
        _ if is_roomy => title(face, [EDGE, 12.0 + sign], [most, 38.0]),
        Some((_, wide)) => title(face, [EDGE + wide + GAP, 10.0], [most - wide - GAP, SIGN]),
        None => title(face, [EDGE, 10.0], [most, SIGN]),
    };
    let head = match title {
        Some(_) if is_roomy => sign + 48.0,
        Some(_) => SIGN + 3.0,
        None => sign,
    };
    let is_wet = !is_low && days.iter().any(|day| chance(day.chance).is_some());
    let top = head + if is_low { 46.0 } else { 74.0 };
    let bottom = height - if is_wet { 48.0 } else { 28.0 };

    let mut shape = Shape::new();
    if is_wet {
        let deep = height * 0.5;
        let bends: Vec<[f32; 2]> =
            days.iter().enumerate().map(|(i, d)| [center(i), d.chance.unwrap_or(0.0) * deep]).collect();
        shape = water(shape, face.size, ink, false, |x| bend(&bends, x));
    }

    // The ribbon.
    let coldest = days.iter().map(|d| d.low).fold(f32::MAX, f32::min);
    let warmest = days.iter().map(|d| d.high).fold(f32::MIN, f32::max);
    let y = |t: f32| bottom - (t - coldest) / (warmest - coldest).max(4.0) * (bottom - top);
    let line = |value: fn(&Day) -> f32| -> Vec<[f32; 2]> {
        let points: Vec<[f32; 2]> = days.iter().enumerate().map(|(i, d)| [center(i), value(d)]).collect();
        across(width).map(|x| [x, bend(&points, x)]).collect()
    };
    let (lows, highs) = (line(|d| d.low), line(|d| d.high));
    const BANDS: usize = 36;
    let (mut mesh, mut colors) = (Vec::new(), Vec::new());
    for (low, high) in lows.windows(2).zip(highs.windows(2)) {
        for k in 0..BANDS {
            let at = |side: usize, k: usize| {
                let t = low[side][1] + (high[side][1] - low[side][1]) * k as f32 / BANDS as f32;
                [low[side][0], y(t)]
            };
            let (a, b, c, d) = (at(0, k), at(0, k + 1), at(1, k), at(1, k + 1));
            mesh.extend([a, b, d, a, d, c]);
            let share = (k as f32 + 0.5) / BANDS as f32;
            // It glows at the high and lets the sky through towards the low.
            let color = face.heat(low[0][1] + (high[0][1] - low[0][1]) * share).alpha(0.22 + 0.74 * share);
            colors.extend([color, color]);
        }
    }
    shape = shape.triangles(mesh, colors);
    for pair in lows.windows(2) {
        let [[x0, a], [x1, b]] = [pair[0], pair[1]];
        shape = shape.line([x0, y(a)], [x1, y(b)], 2.0, LineCap::Round, face.heat((a + b) / 2.0).into());
    }

    let columns = days.iter().enumerate().map(|(i, day)| {
        let noon = day.start + 12 * HOUR;
        let name = if i == 0 { "Today" } else { &zone.weekday(noon)[..3] };
        let (high, low, rain) = (units.temp(day.high), units.temp(day.low), chance(day.chance));
        let at = |top: f32, child: El| row().absolute(0.0, top).w(wide).justify_center().child(child);
        let mut label = format!("{}, {low} to {high}", zone.weekday(noon));
        if let Some(rain) = &rain {
            label += &format!(", {rain} chance of rain");
        }
        let mut column = el()
            .absolute(wide * i as f32, head)
            .size(wide, height - head)
            .child(at(12.0, print(name, 12.5, if i == 0 { 700.0 } else { 400.0 }, ink)))
            .child(at(y(around(&highs, center(i)).0) - head - 20.0, print(high, 15.0, 700.0, ink)))
            .child(at(y(around(&lows, center(i)).1) - head + 3.0, print(low, 13.5, 400.0, ink)));
        if !is_low {
            column = column.child(at(30.0, sky_icon(day.sky, false, 21.0, ink)));
        }
        if is_wet {
            column = column.child(at(height - head - 23.0, print(rain.unwrap_or_default(), 11.5, 600.0, ink)));
        }
        on_tap(column, Tap::Day(day.start), label)
    });
    face.sheet(skies)
        .child(canvas(shape).absolute(0.0, 0.0).size(width, height))
        .children(title)
        .children(name.map(|(name, _)| name.absolute(EDGE, 10.0)))
        .children(columns)
}

/// Barry's comment on the week where there is room, or a severe warning, which is always there.
fn title(face: &Face, [left, top]: [f32; 2], room: [f32; 2]) -> Option<El> {
    let ink = face.chart_ink();
    let week = &face.widget.desk.script.week;
    let (words, tap, label) = match face.warning() {
        Some(title) => (warning_row(title, room[0], ink), Tap::Alerts, title),
        None if face.size[1] < ROOMY || face.size[0] < NARROW => return None,
        None => (face.hand().remark(week, room, 0.92, ink.into()), Tap::Open, week.as_str()),
    };
    let part = col().absolute(left, top).size(room[0], room[1]).child(words);
    Some(on_tap(part, tap, label.to_owned()))
}
