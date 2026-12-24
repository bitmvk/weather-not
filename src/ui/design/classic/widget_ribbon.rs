//! The widgets with the week and with the next hours: the sky of each, melting into the next, and the
//! temperatures as one ribbon that runs through them. It goes from each day's low to its high, and
//! under the hours it fades away.

use super::widget::{EDGE, GAP, NAME, SIGN, WARNING, across, around, bend, print_width, warning_row, water};
use crate::barry::Scene;
use crate::ui::face::{Face, NARROW, Part, chance, on_tap};
use crate::ui::palette::Rgb;
use crate::ui::parts::{print, sky_icon};
use crate::ui::sky::{self, Look};
use crate::ui::widget::Tap;
use crate::weather::{HOUR, sun};
use rune::{El, LineCap, Shape, canvas, col, el, row};

/// The least room a day or an hour takes, in points.
const COLUMN: f32 = 44.0;
/// The least height with room for his comment.
const ROOMY: f32 = 215.0;

pub fn week(face: &Face) -> El {
    let light = |i: usize| {
        let day = &face.forecast.days(&face.place.zone(), face.widget.now)[i];
        let noon = sun::height(face.place.lat, face.place.lon, day.start + 12 * HOUR);
        Look::of_day(face.place, face.forecast, day).mood.ground(noon)
    };
    ribbon(face, face.week(), light, &face.widget.desk.script.week)
}

pub fn hours(face: &Face) -> El {
    let light = |i: usize| {
        let hour = &face.ahead()[i];
        let sun = sun::height(face.place.lat, face.place.lon, hour.time + HOUR / 2);
        let scene = Scene::read(hour, std::slice::from_ref(hour), sun.0 < -3.0);
        Look::of(hour, scene, sun).mood.ground(sun)
    };
    ribbon(face, face.hours(), light, &face.widget.desk.script.hours)
}

/// As many of the parts as there is room for. `light` is what the sky of one looks like, and `comment`
/// is what Barry says about them.
fn ribbon(face: &Face, mut parts: Vec<Part>, light: impl Fn(usize) -> [Rgb; 2], comment: &str) -> El {
    let [width, height] = face.size;
    let (units, ink) = (face.units(), face.chart_ink());
    parts.truncate(((width / COLUMN) as usize).max(2));
    let count = parts.len();
    let wide = width / count as f32;
    let center = |i: usize| (i as f32 + 0.5) * wide;

    let skies = || {
        let colors: Vec<[Rgb; 2]> = (0..count).map(light).collect();
        sky::ground(
            std::array::from_fn(|k| {
                let at = (k as f32 / (sky::GROUND - 1) as f32 * count as f32 - 0.5).clamp(0.0, (count - 1) as f32);
                let (i, t) = (at.floor() as usize, at.fract());
                let next = colors[(i + 1).min(count - 1)];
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
        _ if is_roomy => title(face, comment, [EDGE, 12.0 + sign], [most, 38.0]),
        Some((_, wide)) => title(face, comment, [EDGE + wide + GAP, 10.0], [most - wide - GAP, SIGN]),
        None => title(face, comment, [EDGE, 10.0], [most, SIGN]),
    };
    let head = match title {
        Some(_) if is_roomy => sign + 48.0,
        Some(_) => SIGN + 3.0,
        None => sign,
    };
    let is_wet = !is_low && parts.iter().any(|part| chance(part.chance).is_some());
    // Without lows there is room for the skies in a low one too.
    let has_lows = parts.iter().any(|part| part.low.is_some());
    let has_skies = !is_low || (!has_lows && head == 0.0);
    let top = head + if has_skies { 74.0 } else { 46.0 };
    let bottom = height - if is_wet { 28.0 } else { 8.0 } - if has_lows { 20.0 } else { 0.0 };

    let mut shape = Shape::new();
    if is_wet {
        let deep = height * 0.5;
        let bends: Vec<[f32; 2]> =
            parts.iter().enumerate().map(|(i, part)| [center(i), part.chance.unwrap_or(0.0) * deep]).collect();
        shape = water(shape, face.size, ink, false, |x| bend(&bends, x));
    }

    // The ribbon.
    let warmest = parts.iter().map(|part| part.high).fold(f32::MIN, f32::max);
    let coldest = parts.iter().map(|part| part.low.unwrap_or(part.high)).fold(f32::MAX, f32::min);
    // Under the coldest hour there is still something to see.
    let coldest = if has_lows { coldest } else { coldest - ((warmest - coldest) * 0.5).max(2.0) };
    let y = |t: f32| bottom - (t - coldest) / (warmest - coldest).max(4.0) * (bottom - top);
    let line = |value: &dyn Fn(&Part) -> f32| -> Vec<[f32; 2]> {
        let points: Vec<[f32; 2]> = parts.iter().enumerate().map(|(i, part)| [center(i), value(part)]).collect();
        across(width).map(|x| [x, bend(&points, x)]).collect()
    };
    let (lows, highs) = (line(&|part| part.low.unwrap_or(coldest)), line(&|part| part.high));
    let faintest = if has_lows { 0.22 } else { 0.0 };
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
            let color =
                face.heat(low[0][1] + (high[0][1] - low[0][1]) * share).alpha(faintest + (0.96 - faintest) * share);
            colors.extend([color, color]);
        }
    }
    shape = shape.triangles(mesh, colors);
    // The line at the edge that numbers stand on, or the only one there is.
    for pair in if has_lows { &lows } else { &highs }.windows(2) {
        let [[x0, a], [x1, b]] = [pair[0], pair[1]];
        shape = shape.line([x0, y(a)], [x1, y(b)], 2.0, LineCap::Round, face.heat((a + b) / 2.0).into());
    }

    let columns = parts.into_iter().enumerate().map(|(i, part)| {
        let at = |top: f32, child: El| row().absolute(0.0, top).w(wide).justify_center().child(child);
        let mut column = el()
            .absolute(wide * i as f32, head)
            .size(wide, height - head)
            .child(at(12.0, print(part.name, 12.5, if i == 0 { 700.0 } else { 400.0 }, ink)))
            .child(at(y(around(&highs, center(i)).0) - head - 20.0, print(units.temp(part.high), 15.0, 700.0, ink)));
        if let Some(low) = part.low {
            column =
                column.child(at(y(around(&lows, center(i)).1) - head + 3.0, print(units.temp(low), 13.5, 400.0, ink)));
        }
        if has_skies {
            column = column.child(at(30.0, sky_icon(part.sky, part.is_dark, 21.0, ink)));
        }
        if is_wet {
            let rain = chance(part.chance).unwrap_or_default();
            column = column.child(at(height - head - 23.0, print(rain, 11.5, 600.0, ink)));
        }
        on_tap(column, part.tap, part.label)
    });
    face.sheet(skies)
        .child(canvas(shape).absolute(0.0, 0.0).size(width, height))
        .children(title)
        .children(name.map(|(name, _)| name.absolute(EDGE, 10.0)))
        .children(columns)
}

/// Barry's comment where there is room, or a severe warning, which is always there.
fn title(face: &Face, comment: &str, [left, top]: [f32; 2], room: [f32; 2]) -> Option<El> {
    let ink = face.chart_ink();
    let (words, tap, label) = match face.warning() {
        Some(title) => (warning_row(title, room[0], ink), Tap::Alerts, title),
        None if face.size[1] < ROOMY || face.size[0] < NARROW => return None,
        None => (face.hand().remark(comment, room, 0.92, ink.into()), Tap::Open, comment),
    };
    let part = col().absolute(left, top).size(room[0], room[1]).child(words);
    Some(on_tap(part, tap, label.to_owned()))
}
