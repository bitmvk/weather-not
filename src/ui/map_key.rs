//! What the colours of the map mean, at the top right. A tap unfolds what else is on the map, and
//! where all of it comes from.

use super::app::State;
use super::map::{Map, Panel};
use super::parts::{FeltPress, Icon, Slides};
use super::theme::Theme;
use crate::map::paint;
use crate::map::{By, Kind, Style};
use crate::units::Units;
use crate::weather::HOUR;
use rune::{Edge, El, LineCap, Shape, canvas, col, el, row};

/// As long as it is folded.
pub const TALL: f32 = 40.0;
const WIDE: f32 = 176.0;
const UNFOLDED: f32 = 252.0;

pub fn view(s: &State) -> El {
    let t = s.theme();
    let map = &s.map;
    let is_open = map.open == Some(Panel::Key);
    let width = if is_open { UNFOLDED } else { WIDE };
    let (kind, time) = map.key(s.now);
    let is_ready = map.playing.is_some() || map.is_current(s.now);
    let what = match map.index.last_seen(kind) {
        _ if !is_ready => "Loading",
        Some(last) if time <= last => "Satellite",
        None if time < s.now - HOUR => "Estimate",
        _ => "Forecast",
    };
    let head = row()
        .key("Key and sources")
        .w_full()
        .h(TALL)
        .pl(12.0)
        .pr(9.0)
        .gap(9.0)
        .items_center()
        .role("button")
        .label("Key and sources")
        .expanded(is_open)
        .tap(|s, _| s.toggle_panel(Panel::Key))
        .child(scale(&t, kind, map.style, s.units(), what, width - 12.0 - 9.0 - 9.0 - 18.0))
        .child(if is_open { Icon::Close } else { Icon::Info }.draw(18.0, t.soft_ink(0.85)));
    t.panel().key("key").w(width).child(head).children(is_open.then(|| more(s).slides(Edge::Top)))
}

/// The colours, with what is at their ends and whether it was seen under them.
fn scale(t: &Theme, kind: Kind, style: Style, units: Units, what: &str, wide: f32) -> El {
    const PARTS: usize = 48;
    let (range, names) = match kind {
        Kind::Rain => ([0.15, 1.0], ["Light".into(), "Heavy".into()]),
        Kind::Clouds => ([0.1, 1.0], ["Thin".into(), "Thick".into()]),
        Kind::Temperature | Kind::FeelsLike => {
            ([-20.0, 45.0].map(paint::heat_part), [units.temp(-20.0), units.temp(45.0)])
        }
        // Air never holds more water than that.
        Kind::DewPoint => ([-20.0, 30.0].map(paint::heat_part), [units.temp(-20.0), units.temp(30.0)]),
        Kind::Wind | Kind::Gusts => {
            ([0.0, 120.0].map(paint::wind_part), ["0".into(), format!("{} {}", units.wind(120.0), units.wind_unit())])
        }
        Kind::Humidity => ([0.2, 1.0], ["20%".into(), "100%".into()]),
    };
    let colors = paint::legend(kind, style);
    let bar = (0..PARTS).fold(Shape::new(), |shape, i| {
        let part = |i: usize| i as f32 / PARTS as f32;
        let color = colors(range[0] + (range[1] - range[0]) * part(i));
        // A little overlap leaves no gaps.
        shape.line([part(i) * wide, 3.0], [(part(i + 1) * wide + 0.5).min(wide), 3.0], 6.0, LineCap::Butt, color.into())
    });
    let [least, most] = names.map(|name: String| t.print(name, 11.0, 650.0, t.ink));
    let bar = el().size(wide, 6.0).clip_rounded(3.0).child(canvas(bar).size(wide, 6.0));
    let words = row().w_full().justify_between().items_center().child(least).child(t.smallest_print(what)).child(most);
    col().w(wide).gap(3.0).child(bar).child(words)
}

/// Whose all of this is, in one line.
fn sources(map: &Map, now: i64) -> String {
    let key = map.key(now);
    let mut by = [("NOAA", Vec::new()), ("DWD", Vec::new()), ("ECMWF", Vec::new())];
    let word = |kind: Kind| match kind {
        Kind::Rain => "rain",
        Kind::Clouds => "clouds",
        Kind::Temperature if key.0 != kind => "city temps",
        Kind::Temperature => "temp",
        Kind::FeelsLike => "feels like",
        Kind::Wind if key.0 != kind => "wind lines",
        Kind::Wind => "wind",
        Kind::Gusts => "gusts",
        Kind::Humidity => "humidity",
        Kind::DewPoint => "dew point",
    };
    for (kind, time) in [key].into_iter().chain(map.extras(key)) {
        let owners: &[usize] = match map.index.source(kind, time) {
            Some(By::Noaa) => &[0],
            Some(By::Dwd) => &[1],
            Some(By::Ecmwf) => &[2],
            Some(By::Both) => &[1, 2],
            None => &[],
        };
        owners.iter().for_each(|&i| by[i].1.push(word(kind)));
    }
    if map.layers.tropical && !map.index.storms.is_empty() {
        by[0].1.push("tropical");
    }
    if map.picked().is_some_and(|storm| !storm.ahead.is_empty()) {
        by[2].1.push("track");
    }
    let said =
        by.into_iter().filter(|(_, what)| !what.is_empty()).map(|(who, what)| format!("{who} {}", what.join(", ")));
    said.collect::<Vec<_>>().join(" · ")
}

/// What the marks on the map mean, whose the weather on it is, and every source.
fn more(s: &State) -> El {
    let t = s.theme();
    let map = &s.map;
    let night = map.layers.night.then(|| {
        let line = el().size(20.0, 2.0).fill(paint::dusk(map.style).into());
        row().gap(8.0).items_center().child(line).child(t.smallest_print("Sunrise or sunset. Night is the dark side."))
    });
    let worked_out = match map.kind {
        Kind::FeelsLike => Some("Feels like is worked out from temperature, humidity and wind, in the shade."),
        Kind::DewPoint => Some("Dew point is worked out from temperature and humidity."),
        Kind::Gusts => Some("The strongest gust of the three hours before."),
        _ => None,
    };
    let fact = |what: &str, who: &str| {
        row().w_full().justify_between().gap(8.0).child(t.smallest_print(what)).child(t.print(who, 11.0, 650.0, t.ink))
    };
    col()
        .w_full()
        .px(12.0)
        .pb(12.0)
        .gap(5.0)
        .pt(4.0)
        .child(t.print(format!("Now on: {}", sources(map, s.now)), 11.0, 650.0, t.ink).wrap().w_full())
        .children(night)
        .children(worked_out.map(|words| t.smallest_print(words).wrap().w_full()))
        .child(fact("Rain and clouds until now", "NOAA"))
        .child(fact("Rain and clouds for 3 days", "DWD ICON"))
        .child(fact("After that, and at the poles", "ECMWF"))
        .child(fact("Temp, wind, gusts, humidity", "ECMWF"))
        .child(fact("Storms until now", "NOAA"))
        .child(fact("Storms expected", "ECMWF"))
        .child(fact("Dark map, its towns", "Natural Earth"))
        .child(fact("Street map", "OpenStreetMap"))
        .child(fact("Satellite map", "VersaTiles"))
}
