use super::Panel;
use crate::map::scale::{heat_part, wind_part};
use crate::map::{By, Element, Kind, Layer, Style, legend};
use crate::ui::app::State;
use crate::ui::parts::{FeltPress, Icon, Slides};
use crate::ui::theme::Theme;
use crate::units::{Celsius, KilometresPerHour, Units, UnixSeconds};
use crate::weather::HOUR;
use rune::{Edge, El, LineCap, Shape, canvas, col, el, row};
use std::ops::Range;

pub const HEIGHT: f32 = 40.0;
const WIDTH: f32 = 176.0;
const WIDTH_WHEN_OPEN: f32 = 252.0;

pub fn view(s: &State) -> El {
    const LEFT: f32 = 12.0;
    const RIGHT: f32 = 9.0;
    const GAP: f32 = 9.0;
    const ICON: f32 = 18.0;
    let t = s.theme();
    let is_open = s.map.open == Some(Panel::Key);
    let width = if is_open { WIDTH_WHEN_OPEN } else { WIDTH };
    let head = row()
        .key("Key and sources")
        .w_full()
        .h(HEIGHT)
        .pl(LEFT)
        .pr(RIGHT)
        .gap(GAP)
        .items_center()
        .role("button")
        .label("Key and sources")
        .expanded(is_open)
        .tap(|s, _| s.toggle_panel(Panel::Key))
        .child(scale(s, &t, width - LEFT - GAP - RIGHT - ICON))
        .child(if is_open { Icon::Close } else { Icon::Info }.draw(ICON, t.soft_ink(0.85)));
    let more = is_open.then(|| more(s, &t).slides(Edge::Top));
    t.panel().key("key").w(width).child(head).children(more)
}

fn how_it_is_known(s: &State) -> &'static str {
    let map = &s.map;
    let time = map.time_shown(s.now);
    let is_ready = map.tape.is_playing() || map.is_picture_of_the_time_shown(s.map_choice());
    match map.times().last_seen {
        _ if !is_ready => "Loading",
        Some(last) if time <= last => "Satellite",
        None if time < s.now - HOUR => "Estimate",
        _ => "Forecast",
    }
}

struct Scale {
    parts: Range<f32>,
    least: String,
    most: String,
}

impl Scale {
    fn of(kind: Kind, units: Units) -> Scale {
        const COLDEST: Celsius = -20.0;
        const HOTTEST: Celsius = 45.0;
        const DEW_POINT_OF_THE_MOST_HUMID_AIR: Celsius = 30.0;
        const STORM: KilometresPerHour = 120.0;
        let up_to = |most: Celsius| Scale {
            parts: heat_part(COLDEST)..heat_part(most),
            least: units.temp(COLDEST),
            most: units.temp(most),
        };
        match kind {
            Kind::Rain => Scale { parts: 0.15..1.0, least: "Light".into(), most: "Heavy".into() },
            Kind::Temperature | Kind::FeelsLike => up_to(HOTTEST),
            Kind::DewPoint => up_to(DEW_POINT_OF_THE_MOST_HUMID_AIR),
            Kind::Wind | Kind::Gusts => {
                Scale { parts: 0.0..wind_part(STORM), least: "0".into(), most: units.wind_with_unit(STORM) }
            }
            Kind::Humidity => Scale { parts: 0.2..1.0, least: "20%".into(), most: "100%".into() },
        }
    }
}

fn scale(s: &State, t: &Theme, width: f32) -> El {
    let Scale { parts, least, most } = Scale::of(s.map.kind, s.units());
    let end = |words: String| t.print(words, 11.0, 650.0, t.ink);
    let words = row().w_full().justify_between().items_center();
    let words = words.child(end(least)).child(t.smallest_print(how_it_is_known(s))).child(end(most));
    col().w(width).gap(3.0).child(colors(s.map.kind, s.settings.map_style, parts, width)).child(words)
}

fn colors(kind: Kind, style: Style, parts: Range<f32>, width: f32) -> El {
    const STEPS: usize = 48;
    const HEIGHT: f32 = 6.0;
    const OVERLAP_TO_LEAVE_NO_GAPS: f32 = 0.5;
    let color = legend(kind, style);
    let step = |shape: Shape, i: usize| {
        let [from, to] = [i, i + 1].map(|i| i as f32 / STEPS as f32);
        let color = color(parts.start + (parts.end - parts.start) * from);
        let end = (to * width + OVERLAP_TO_LEAVE_NO_GAPS).min(width);
        shape.line([from * width, HEIGHT / 2.0], [end, HEIGHT / 2.0], HEIGHT, LineCap::Butt, color.into())
    };
    let shape = (0..STEPS).fold(Shape::new(), step);
    el().size(width, HEIGHT).clip_rounded(HEIGHT / 2.0).child(canvas(shape).size(width, HEIGHT))
}

#[derive(Clone, Copy, PartialEq)]
enum Owner {
    Noaa,
    Dwd,
    Ecmwf,
}

impl Owner {
    const ALL: [Owner; 3] = [Owner::Noaa, Owner::Dwd, Owner::Ecmwf];

    fn name(self) -> &'static str {
        match self {
            Owner::Noaa => "NOAA",
            Owner::Dwd => "DWD",
            Owner::Ecmwf => "ECMWF",
        }
    }

    fn who_made(by: By) -> &'static [Owner] {
        match by {
            By::Noaa => &[Owner::Noaa],
            By::Dwd => &[Owner::Dwd],
            By::Ecmwf => &[Owner::Ecmwf],
            By::DwdIntoEcmwf => &[Owner::Dwd, Owner::Ecmwf],
        }
    }
}

fn map_in_words(kind: Kind) -> &'static str {
    match kind {
        Kind::Rain => "rain",
        Kind::Temperature => "temp",
        Kind::FeelsLike => "feels like",
        Kind::Wind => "wind",
        Kind::Gusts => "gusts",
        Kind::Humidity => "humidity",
        Kind::DewPoint => "dew point",
    }
}

fn layer_in_words(element: Element) -> &'static str {
    match element {
        Element::Temperature => "city temps",
        Element::Wind => "wind lines",
        Element::Clouds | Element::Rain | Element::Gusts | Element::Humidity => element.name_on_server(),
    }
}

fn owners_of_what_is_on(s: &State) -> String {
    let map = &s.map;
    let layers = s.settings.map_layers;
    let time = map.time_shown(s.now);
    let mut owned: Vec<(Owner, &str)> = Vec::new();
    let mut add = |element: Element, time: UnixSeconds, words: &'static str| {
        let by = map.stock.index.times(element).by(time);
        owned.extend(by.map_or(&[][..], Owner::who_made).iter().map(|&owner| (owner, words)));
    };
    add(map.kind.timed_by(), time, map_in_words(map.kind));
    for (element, time) in map.extras(layers, time) {
        add(element, time, layer_in_words(element));
    }
    if layers.has(Layer::Tropical, map.kind.topic()) && !map.stock.index.storms.is_empty() {
        owned.push((Owner::Noaa, "tropical"));
    }
    if map.storm_on_card().is_some_and(|storm| !storm.expected.is_empty()) {
        owned.push((Owner::Ecmwf, "track"));
    }
    let all_of = |owner: Owner| {
        let what: Vec<&str> = owned.iter().filter(|(by, _)| *by == owner).map(|(_, words)| *words).collect();
        (!what.is_empty()).then(|| format!("{} {}", owner.name(), what.join(", ")))
    };
    Owner::ALL.into_iter().filter_map(all_of).collect::<Vec<_>>().join(" · ")
}

fn more(s: &State, t: &Theme) -> El {
    const SOURCES: [(&str, &str); 9] = [
        ("Rain and clouds until now", "NOAA"),
        ("Rain and clouds for 3 days", "DWD ICON"),
        ("After that, and at the poles", "ECMWF"),
        ("Temp, wind, gusts, humidity", "ECMWF"),
        ("Storms until now", "NOAA"),
        ("Storms expected", "ECMWF"),
        ("Dark map, its towns", "Natural Earth"),
        ("Street map", "OpenStreetMap"),
        ("Satellite map", "VersaTiles"),
    ];
    let (kind, style) = (s.map.kind, s.settings.map_style);
    let dusk = || {
        let line = el().size(20.0, 2.0).fill(style.dusk().into());
        row().gap(8.0).items_center().child(line).child(t.smallest_print("Sunrise or sunset. Night is the dark side."))
    };
    let how_it_is_made = match kind {
        Kind::FeelsLike => Some("Feels like is worked out from temperature, humidity and wind, in the shade."),
        Kind::DewPoint => Some("Dew point is worked out from temperature and humidity."),
        Kind::Gusts => Some("The strongest gust of the three hours before."),
        _ => None,
    };
    let source = |(what, who): (&str, &str)| {
        row().w_full().justify_between().gap(8.0).child(t.smallest_print(what)).child(t.print(who, 11.0, 650.0, t.ink))
    };
    col()
        .w_full()
        .px(12.0)
        .pb(12.0)
        .gap(5.0)
        .pt(4.0)
        .child(t.print(format!("Now on: {}", owners_of_what_is_on(s)), 11.0, 650.0, t.ink).wrap().w_full())
        .children(s.settings.map_layers.has(Layer::Night, kind.topic()).then(dusk))
        .children(how_it_is_made.map(|words| t.smallest_print(words).wrap().w_full()))
        .children(SOURCES.map(source))
}
