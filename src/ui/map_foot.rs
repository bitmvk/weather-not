//! The foot of the map: what the colours mean and whose they are, which grows upward into the layers
//! to switch, and the cards of storms above it.

use super::app::State;
use super::map::{Map, Panel};
use super::map_page::{BUTTON, EDGE, PANEL, sized_word};
use super::palette::{WHITE, rgb};
use super::parts::{Icon, Press, print};
use crate::map::paint;
use crate::map::storms::{Fix, distance};
use crate::map::{By, FlowStyle, Kind, Layer, Storm, Style};
use crate::net::Error;
use crate::units::{Units, compass};
use crate::weather::HOUR;
use rune::{Color, El, LineCap, ScrollSpec, Shape, Tx, canvas, col, el, row};
use std::sync::Arc;

/// Layers to switch, over the scale and the word above them.
pub const TALL: f32 = TILE * 2.0 + 13.0 + 44.0 + BUTTON + 2.0;
const TILE: f32 = 44.0;
/// Between tiles.
const GAP: f32 = 3.0;

fn panel() -> El {
    col().radius(14.0).fill(PANEL.into()).border(1.0, WHITE.alpha(EDGE))
}

fn small(words: impl Into<String>) -> El {
    print(words, 11.0, 500.0, WHITE.alpha(0.82))
}

pub fn view(s: &State, width: f32) -> El {
    let map = &s.map;
    let is_open = map.open == Some(Panel::Layers);
    // Beside the buttons under the tape.
    let narrow = width - 2.0 * BUTTON - 16.0;
    let card = match &map.open {
        Some(Panel::Storm { on_top: false, .. }) => storm(s, narrow),
        Some(Panel::Storms(only)) => Some(storms(s, only.as_deref(), narrow)),
        Some(Panel::Key) => Some(key(s, narrow)),
        _ => None,
    };
    let layers = is_open.then(|| {
        let line = el().w_full().h(1.0).fill(WHITE.alpha(0.12));
        col().w_full().child(switches(s, width)).child(line)
    });
    col()
        .key("foot")
        .items_start()
        .gap(6.0)
        .children(failed(map))
        .children(card)
        .child(tab(s, is_open))
        .child(panel().w(width).children(layers).child(scale(s, width)))
        .children(credit(map.style))
}

/// The word that opens the layers, with the marks of those that are on.
fn tab(s: &State, is_open: bool) -> El {
    let map = &s.map;
    let marks = Layer::ALL.into_iter().filter(|&layer| !is_open && map.layers.has(layer)).map(|layer| {
        // Temperatures only show from close by.
        let is_out = layer != Layer::Temps || map.is_close();
        mark(layer).draw(16.0, WHITE.alpha(if is_out { 0.95 } else { 0.4 }))
    });
    row()
        .key("Layers")
        .h(BUTTON)
        .px(13.0)
        .gap(8.0)
        .items_center()
        .radius(BUTTON / 2.0)
        .fill(PANEL.into())
        .border(1.0, WHITE.alpha(EDGE))
        .role("button")
        .label("Layers")
        .expanded(is_open)
        .press_scale(0.95)
        .tap(|s, _| s.toggle_panel(Panel::Layers))
        .child(print("Layers", 13.5, 700.0, WHITE))
        .children(marks)
        .child(if is_open { Icon::Down } else { Icon::Up }.draw(14.0, WHITE.alpha(0.8)))
}

fn mark(layer: Layer) -> Icon {
    match layer {
        Layer::Clouds => Icon::Cloud,
        Layer::Labels => Icon::Label,
        Layer::Flow => Icon::Wind,
        Layer::Night => Icon::Night,
        Layer::Grid => Icon::Grid,
        Layer::Temps => Icon::Heat,
        Layer::Tropical => Icon::Storm,
    }
}

/// All layers, in two rows.
fn switches(s: &State, width: f32) -> El {
    let map = &s.map;
    let inner = width - 12.0;
    // The first row ends with how the wind is drawn, and the second with the list of storms.
    let wide = (inner * 0.176).min(70.0);
    let rest = |tiles: f32| inner - tiles * (wide + GAP);
    let tile = |layer: Layer| {
        let is_on = map.layers.has(layer);
        let is_far = layer == Layer::Temps && is_on && !map.is_close();
        let name = if is_far { "Zoom in" } else { layer.name() };
        let ink = WHITE.alpha(if is_on && !is_far { 1.0 } else { 0.62 });
        let tick = is_on.then(|| {
            let dot = el().pin(None, Some(4.0), Some(5.0), None).size(11.0, 11.0).radius(5.5).center();
            dot.fill(WHITE.into()).child(Icon::Check.draw(8.0, PANEL))
        });
        col()
            .key(format!("switch {}", layer.name()))
            .size(wide, TILE)
            .items_center()
            .justify_center()
            .gap(2.0)
            .radius(10.0)
            .fill(WHITE.alpha(if is_on { 0.16 } else { 0.0 }))
            .role("switch")
            .label(layer.name())
            .checked(is_on)
            .press_scale(0.94)
            .pick(move |s, _| s.switch_layer(layer))
            .child(mark(layer).draw(18.0, ink))
            .child(print(name, 11.0, if is_on { 700.0 } else { 550.0 }, ink))
            .children(tick)
    };
    let styles = FlowStyle::ALL.map(|style| {
        let is_on = map.layers.flow && style == map.layers.flow_style;
        sized_word(style.name(), is_on, 11.5, move |s, _| s.pick_flow(style)).grow(1.0).px(0.0)
    });
    let styles = row()
        .w(rest(3.0))
        .h(BUTTON)
        .px(3.0)
        .items_center()
        .radius(BUTTON / 2.0)
        .fill(rgb(0).alpha(0.16))
        .children(styles);
    let count = map.storms(s.now).len();
    let words = if count == 0 { "None".into() } else { format!("{count} tropical") };
    let list = row()
        .key("Tropical systems")
        .w(rest(4.0))
        .h(BUTTON)
        .justify_center()
        .items_center()
        .gap(3.0)
        .radius(BUTTON / 2.0)
        .fill(WHITE.alpha(0.1))
        .role("button")
        .label("List of tropical systems")
        .press_scale(0.95)
        .tap(|s, _| s.toggle_panel(Panel::Storms(None)))
        .child(print(words, 11.5, 650.0, WHITE))
        .child(Icon::Right.draw(12.0, WHITE.alpha(0.8)));
    let line = || row().gap(GAP).items_center();
    let [clouds, labels, flow, others @ ..] = Layer::ALL.map(tile);
    col()
        .key("switches")
        .w_full()
        .px(6.0)
        .py(5.0)
        .gap(GAP)
        .child(line().child(clouds).child(labels).child(flow).child(styles))
        .child(line().children(others).child(list))
}

/// What the colours of the map mean, and where all that is on it comes from.
fn scale(s: &State, width: f32) -> El {
    let map = &s.map;
    let (kind, time) = map.key(s.now);
    let is_ready = map.playing.is_some() || map.is_current(s.now);
    let what = match map.index.last_seen(kind) {
        _ if !is_ready => "Loading",
        Some(last) if time <= last => "Satellite",
        None if time < s.now - HOUR => "Estimate",
        _ => "Forecast",
    };
    let info = el()
        .key("Key and sources")
        .size(BUTTON, BUTTON)
        .center()
        .role("button")
        .label("Key and sources")
        .press_scale(0.9)
        .tap(|s, _| s.toggle_panel(Panel::Key))
        .child(Icon::Info.draw(18.0, WHITE.alpha(0.85)));
    let words = col()
        .grow(1.0)
        .shrink()
        .gap(1.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(legend(kind, map.style, s.units(), width - 208.0))
                .child(small(what)),
        )
        .child(print(sources(map, s.now), 10.5, 450.0, WHITE.alpha(0.75)).max_lines(1).w_full());
    row().w_full().h(44.0).pl(12.0).pr(2.0).items_center().gap(4.0).child(words).child(info)
}

fn legend(kind: Kind, style: Style, units: Units, wide: f32) -> El {
    const PARTS: usize = 48;
    let (range, names) = match kind {
        Kind::Rain => ([0.15, 1.0], ["Light".into(), "Heavy".into()]),
        Kind::Clouds => ([0.1, 1.0], ["Thin".into(), "Thick".into()]),
        Kind::Temperature => ([-20.0, 45.0].map(paint::heat_part), [units.temp(-20.0), units.temp(45.0)]),
        Kind::Wind => {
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
    let [least, most] = names.map(|name: String| print(name, 11.0, 650.0, WHITE));
    let bar = el().size(wide, 6.0).clip_rounded(3.0).child(canvas(bar).size(wide, 6.0));
    row().gap(6.0).items_center().child(least).child(bar).child(most)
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
        Kind::Wind if key.0 != kind => "wind flow",
        Kind::Wind => "wind",
        Kind::Humidity => "humidity",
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

/// Who has to be named on the map itself.
fn credit(style: Style) -> Option<El> {
    let (ink, around) = if style.is_light() { (rgb(0x17263A), WHITE) } else { (WHITE, rgb(0x0B1420)) };
    let words = print(style.credit()?, 9.5, 500.0, ink.alpha(0.9));
    Some(el().px(5.0).py(1.0).radius(5.0).fill(around.alpha(0.55)).child(words))
}

fn failed(map: &Map) -> Option<El> {
    let why = match map.failed.as_ref()? {
        Error::NotCovered => "It is not on the server.",
        Error::Offline(why) | Error::Bad(why) => why,
    };
    let card = panel()
        .key("failed")
        .max_w(230.0)
        .px(13.0)
        .py(10.0)
        .gap(2.0)
        .role("button")
        .press_scale(0.96)
        .tap(|s, _| s.retry_map())
        .child(print("No answer. Try again", 13.5, 700.0, WHITE))
        .child(print(why, 11.0, 400.0, WHITE.alpha(0.8)).wrap().w_full());
    Some(card)
}

/// The title of a card, and the way to close it.
fn head(words: El) -> El {
    let close = el()
        .key("Close")
        .size(36.0, 36.0)
        .center()
        .role("button")
        .label("Close")
        .press_scale(0.9)
        .tap(|s, _| {
            s.map.close();
        })
        .child(Icon::Close.draw(16.0, WHITE));
    row().w_full().h(36.0).pl(12.0).items_center().justify_between().child(words).child(close)
}

/// A storm that was picked. Its winds stand beside the tape, see `tape`.
pub fn storm(s: &State, width: f32) -> Option<El> {
    let map = &s.map;
    let storm = map.picked()?;
    let time = map.key(s.now).1;
    let speed = |wind: f32| format!("{} {}", s.units().wind(wind * 3.6), s.units().wind_unit());
    let here = storm.at(time);
    let title = here.map_or("Tropical system", |fix| storm.title(fix.wind));
    let moves = storm.heading(time).map_or(", standing still".into(), |to| format!(", moving {}", compass(to)));
    let now = here.map_or("Not there at this hour".into(), |fix| format!("{}{moves}", speed(fix.wind)));
    let zone = s.place().map(|place| place.zone());
    let most = storm.ahead.iter().filter(|fix| fix.time > time).max_by(|a, b| a.wind.total_cmp(&b.wind));
    let most = most
        .zip(zone)
        .map(|(fix, zone)| small(format!("Strongest ahead: {}, {}", speed(fix.wind), &zone.weekday(fix.time)[..3])));
    let away = here.and_then(|fix| Some(small(format!("{} from {}", far(s, &fix)?, s.place()?.name))));
    let sample = |is_dashed: bool, words: &str| {
        let parts: &[[f32; 2]] = if is_dashed { &[[0.0, 5.0], [8.0, 13.0], [16.0, 21.0]] } else { &[[0.0, 21.0]] };
        let line = parts
            .iter()
            .fold(Shape::new(), |shape, [a, b]| shape.line([*a, 1.5], [*b, 1.5], 2.0, LineCap::Butt, WHITE.into()));
        row().gap(5.0).items_center().child(canvas(line).size(21.0, 3.0)).child(small(words))
    };
    let lines = row()
        .gap(12.0)
        .child(sample(false, "past, NOAA"))
        .children((!storm.ahead.is_empty()).then(|| sample(true, "expected, ECMWF")));
    let name = row().gap(6.0).items_center().child(print(storm.name.as_str(), 16.0, 800.0, WHITE)).child(small(title));
    let body = col()
        .px(12.0)
        .pb(10.0)
        .gap(3.0)
        .child(print(now, 13.0, 650.0, WHITE))
        .children(away)
        .children(most)
        .child(lines);
    Some(panel().key("storm card").w(width.min(250.0)).child(head(name)).child(body))
}

/// How far a storm is from the city.
fn far(s: &State, fix: &Fix) -> Option<String> {
    let km = distance([s.place()?.lon, s.place()?.lat], [fix.lon, fix.lat]);
    // Nobody needs the last few of thousands.
    Some(s.units().distance(if km > 1000.0 { (km / 100.0).round() * 100.0 } else { (km / 10.0).round() * 10.0 }))
}

/// The tropical storms there are, the nearest first.
fn storms(s: &State, only: Option<&[Arc<str>]>, width: f32) -> El {
    const ROW: f32 = 46.0;
    let map = &s.map;
    let mut there = map.storms(s.now);
    there.retain(|(storm, _)| only.is_none_or(|only| only.contains(&storm.id)));
    let from = s.place().map(|place| [place.lon, place.lat]);
    let away = |fix: &Fix| from.map_or(0.0, |from| distance(from, [fix.lon, fix.lat]));
    there.sort_by(|a, b| away(&a.1).total_cmp(&away(&b.1)));
    let title = match there.len() {
        _ if only.is_some() => "Which one?".into(),
        0 => "Tropical systems".into(),
        1 => "1 tropical system".into(),
        count => format!("{count} tropical systems"),
    };
    let height = there.len().min(4) as f32 * ROW - if there.len() > 4 { ROW / 2.0 } else { 0.0 };
    let line = |(storm, fix): &(&Storm, Fix)| {
        let id = storm.id.clone();
        let names =
            col().gap(1.0).child(print(storm.name.as_str(), 14.0, 750.0, WHITE)).child(small(storm.title(fix.wind)));
        let wind = format!("{} {}", s.units().wind(fix.wind * 3.6), s.units().wind_unit());
        let facts = col().items_end().gap(1.0).child(print(wind, 13.0, 700.0, WHITE)).children(far(s, fix).map(small));
        let travels = only.is_none();
        row()
            .key(format!("row {}", storm.id))
            .w_full()
            .h(ROW)
            .px(12.0)
            .items_center()
            .justify_between()
            .role("button")
            .label(storm.name.clone())
            .tap(move |s: &mut State, tx: &mut Tx| s.pick_storm(id.clone(), travels, tx))
            .child(names)
            .child(facts)
    };
    let nothing =
        there.is_empty().then(|| el().px(12.0).pb(12.0).child(small("None at this hour. The layer stays on.")));
    let rows = (!there.is_empty()).then(|| {
        let rows = col().w_full().children(there.iter().map(line));
        el().key("storms").w_full().h(height).scroll(ScrollSpec::default()).child(rows)
    });
    panel().key("storm list").w(width).child(head(print(title, 14.5, 800.0, WHITE))).children(nothing).children(rows)
}

/// What the marks on the map mean, and every source.
fn key(s: &State, width: f32) -> El {
    let map = &s.map;
    let speed = |kmh: f32| s.units().wind(kmh);
    let title = |words: &str| print(words, 12.0, 750.0, WHITE);
    let patch = |cover: f32, words: &str, color: Color| {
        let over = el().absolute(0.0, 0.0).size(46.0, 20.0).fill(WHITE.alpha(cover));
        let words = print(words, 11.0, 650.0, WHITE);
        el().size(46.0, 20.0).center().fill(color).child(over).child(words)
    };
    let clouds = (map.kind != Kind::Rain).then(|| {
        let color: Color = paint::legend(map.kind, map.style)(0.55).into();
        let patches = row()
            .clip_rounded(6.0)
            .child(patch(0.0, "none", color))
            .child(patch(0.16, "thin", color))
            .child(patch(0.34, "thick", color));
        row().gap(10.0).items_center().child(title("Clouds")).child(patches)
    });
    let arrow = |long: f32, words: String| {
        let shape = Shape::new().line([0.0, 5.0], [long, 5.0], 1.5, LineCap::Round, WHITE.into()).stroke(
            vec![[long - 4.0, 1.5], [long, 5.0], [long - 4.0, 8.5]],
            1.5,
            WHITE.into(),
        );
        row().gap(4.0).items_center().child(canvas(shape).size(long + 1.0, 10.0)).child(small(words))
    };
    let arrows = (map.kind != Kind::Wind).then(|| {
        row()
            .gap(9.0)
            .items_center()
            .child(arrow(11.0, format!("to {}", speed(20.0))))
            .child(arrow(17.0, format!("to {}", speed(40.0))))
            .child(arrow(24.0, format!("over {} {}", speed(40.0), s.units().wind_unit())))
    });
    let fact = |what: &str, who: &str| {
        row().w_full().justify_between().gap(8.0).child(small(what)).child(print(who, 11.0, 650.0, WHITE))
    };
    let body = col()
        .w_full()
        .px(12.0)
        .pb(12.0)
        .gap(5.0)
        .children(clouds)
        .children(arrows)
        .child(fact("Rain and clouds until now", "NOAA"))
        .child(fact("Rain and clouds for 3 days", "DWD ICON"))
        .child(fact("After that, and at the poles", "ECMWF"))
        .child(fact("Temp, wind, humidity", "ECMWF"))
        .child(fact("Storms until now", "NOAA"))
        .child(fact("Storms expected", "ECMWF"))
        .child(fact("Dark map, its towns", "Natural Earth"))
        .child(fact("Street map", "OpenStreetMap"))
        .child(fact("Satellite map", "VersaTiles"));
    panel().key("key").w(width).child(head(print("Key and sources", 14.5, 800.0, WHITE))).child(body)
}
