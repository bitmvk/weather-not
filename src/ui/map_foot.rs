//! The foot of the map, where a thumb reaches: one button that says what is on, and opens a sheet
//! with the maps, their types, their layers and the ground. Over it are the cards of storms.

use super::app::State;
use super::map::{Map, Panel};
use super::map_page::{EDGE, GAP, PANEL, THUMB, round};
use super::palette::{WHITE, rgb};
use super::parts::{Icon, Press, Slides, print};
use super::tape;
use crate::map::storms::{Fix, distance};
use crate::map::{Kind, Layer, Lines, Storm, Style};
use crate::net::Error;
use crate::units::compass;
use rune::{Edge, El, LineCap, ScrollSpec, Shape, Tx, canvas, col, el, row};
use std::sync::Arc;

const TILE: f32 = 44.0;
const ROW: f32 = 36.0;

pub fn panel() -> El {
    col().radius(14.0).fill(PANEL.into()).border(1.0, WHITE.alpha(EDGE))
}

pub fn small(words: impl Into<String>) -> El {
    print(words, 11.0, 500.0, WHITE.alpha(0.82))
}

pub fn view(s: &State, width: f32) -> El {
    let map = &s.map;
    let is_open = map.open == Some(Panel::Sheet);
    // Beside the tape, and the winds of a storm that stand next to it.
    let narrow = width - tape::WIDE - GAP;
    let card = match &map.open {
        Some(Panel::Storm { on_top: false, .. }) => storm(s, narrow - tape::WINDS),
        Some(Panel::Storms(only)) => Some(storms(s, only.as_deref(), narrow)),
        _ => None,
    };
    let sheet = is_open.then(|| panel().key("sheet").w(width).slides(Edge::Bottom).child(sheet(s, width - 12.0)));
    col()
        .key("foot")
        .items_start()
        .gap(GAP)
        .children(failed(map))
        .children(card.map(|card| card.slides(Edge::Bottom)))
        .children(credit(map.style))
        .children(sheet)
        // Room for the button to the storms.
        .children(has_storms(map).then(|| el().h(THUMB)))
        .child(buttons(s, width, is_open))
}

/// Back, which first closes what is open, and what is on. They stay where they are when the sheet
/// opens.
fn buttons(s: &State, width: f32, is_open: bool) -> El {
    let map = &s.map;
    let on = row()
        .key("Maps and layers")
        .h(THUMB)
        .px(14.0)
        .gap(7.0)
        .items_center()
        .radius(THUMB / 2.0)
        .fill(PANEL.into())
        .border(1.0, WHITE.alpha(EDGE))
        .role("button")
        .label("Maps and layers")
        .expanded(is_open)
        .press_scale(0.95)
        .tap(|s, _| s.toggle_panel(Panel::Sheet))
        // A narrow screen has no room for it.
        .children((width > 330.0).then(|| map_icon(map.kind).draw(18.0, WHITE)))
        .child(print(map.kind.name(), 15.0, 750.0, WHITE))
        .children(map.kind.type_name().map(|name| print(name, 13.5, 550.0, WHITE.alpha(0.8))))
        .child(if is_open { Icon::Down } else { Icon::Up }.draw(14.0, WHITE.alpha(0.8)));
    row()
        .key("buttons")
        .gap(GAP)
        .child(round(Icon::Back, "Back", |s, _| {
            s.back();
        }))
        .child(on)
}

/// One of a few that exclude each other. On a tall bar its picture is over its name.
fn word(icon: Icon, name: &str, picked: bool, is_tall: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let (fill, ink) = if picked { (WHITE.alpha(1.0), PANEL) } else { (WHITE.alpha(0.0), WHITE) };
    let part =
        if is_tall { col().h(TILE).gap(1.0).radius(12.0) } else { row().h(ROW - 6.0).gap(5.0).radius(ROW / 2.0 - 3.0) };
    part.key(name.to_owned())
        .grow(1.0)
        .items_center()
        .justify_center()
        .fill(fill)
        .role("radio")
        .label(name.to_owned())
        .checked(picked)
        .press_scale(0.95)
        .pick(press)
        .child(icon.draw(if is_tall { 19.0 } else { 15.0 }, ink))
        .child(print(name, 12.5, 650.0, ink))
}

/// What excludes each other, in a bar.
fn bar(about: &str, height: f32, radius: f32, words: impl IntoIterator<Item = El>) -> El {
    let bar = row().key(about.to_owned()).w_full().h(height).px(3.0).items_center().radius(radius);
    bar.fill(rgb(0).alpha(0.18)).children(words)
}

/// Something to switch on or off. The wind has a level in between, which its two dots show, and the
/// others have a tick.
fn switch(map: &Map, layer: Layer, wide: f32) -> El {
    let is_on = map.layers.has(layer, map.kind);
    let is_far = layer == Layer::Temps && is_on && !map.is_close();
    let name = match (layer, map.layers.over(map.kind).lines) {
        (Layer::Wind, Lines::Still) => "Still wind",
        (Layer::Wind, Lines::Moving) => "Moving wind",
        _ if is_far => "Zoom in",
        _ => layer.name(),
    };
    let ink = WHITE.alpha(if is_on && !is_far { 1.0 } else { 0.65 });
    let corner = |mark: El| mark.pin(None, Some(5.0), Some(6.0), None);
    let mark = match map.layers.over(map.kind).lines {
        lines if layer == Layer::Wind => {
            let dot = |is_lit: bool| el().size(5.0, 5.0).radius(2.5).fill(WHITE.alpha(if is_lit { 1.0 } else { 0.3 }));
            Some(row().gap(3.0).child(dot(is_on)).child(dot(lines == Lines::Moving)))
        }
        _ => is_on
            .then(|| el().size(11.0, 11.0).radius(5.5).center().fill(WHITE.into()).child(Icon::Check.draw(8.0, PANEL))),
    };
    col()
        .key(format!("switch {}", layer.name()))
        .size(wide, TILE)
        .items_center()
        .justify_center()
        .gap(2.0)
        .radius(10.0)
        .fill(WHITE.alpha(if is_on { 0.18 } else { 0.05 }))
        .role("switch")
        .label(name)
        .checked(is_on)
        .press_scale(0.94)
        .pick(move |s, _| s.switch_layer(layer))
        .child(layer_icon(layer).draw(18.0, ink))
        .child(print(name, 10.5, if is_on { 700.0 } else { 550.0 }, ink))
        .children(mark.map(corner))
}

fn layer_icon(layer: Layer) -> Icon {
    match layer {
        Layer::Clouds => Icon::Cloud,
        Layer::Wind => Icon::Wind,
        Layer::Tropical => Icon::Storm,
        Layer::Temps => Icon::Heat,
        Layer::Labels => Icon::Label,
        Layer::Night => Icon::Night,
        Layer::Grid => Icon::Grid,
    }
}

fn map_icon(map: Kind) -> Icon {
    match map.map() {
        Kind::Temperature => Icon::Heat,
        Kind::Wind => Icon::Wind,
        Kind::Humidity => Icon::Drop,
        _ => Icon::Rain,
    }
}

fn type_icon(kind: Kind) -> Icon {
    match kind {
        Kind::FeelsLike => Icon::Person,
        Kind::Gusts => Icon::Gusts,
        Kind::Humidity => Icon::Percent,
        Kind::DewPoint => Icon::Dew,
        own => map_icon(own),
    }
}

fn style_icon(style: Style) -> Icon {
    match style {
        Style::Night => Icon::Dark,
        Style::Street => Icon::Map,
        Style::Satellite => Icon::Satellite,
    }
}

/// The layers, the ground, and the maps with their types. What is used most is the closest to a
/// thumb.
fn sheet(s: &State, width: f32) -> El {
    const APART: f32 = 4.0;
    let map = &s.map;
    let tiles = |layers: &[Layer]| {
        let count = layers.len() as f32;
        let wide = (width - APART * (count - 1.0)) / count;
        row().gap(APART).children(layers.iter().map(|&layer| switch(map, layer, wide)).collect::<Vec<_>>())
    };
    let grounds = Style::ALL
        .map(|style| word(style_icon(style), style.name(), style == map.style, false, move |s, _| s.pick_style(style)));
    let types = map.kind.types().iter().map(|&kind| {
        let name = kind.type_name().unwrap_or_default();
        word(type_icon(kind), name, kind == map.kind, false, move |s, tx| s.pick_type(kind, tx))
    });
    let types = (!map.kind.types().is_empty()).then(|| bar("Type", ROW, ROW / 2.0, types));
    let maps = Kind::MAPS
        .map(|kind| word(map_icon(kind), kind.name(), kind == map.kind.map(), true, move |s, tx| s.pick_map(kind, tx)));
    col()
        .w_full()
        .px(6.0)
        .py(6.0)
        .gap(GAP)
        .child(col().gap(APART).child(tiles(&Layer::WEATHER)).child(tiles(&Layer::MARKS)))
        .child(bar("Ground", ROW, ROW / 2.0, grounds))
        .children(types)
        .child(bar("Map", TILE + 6.0, 15.0, maps))
}

/// Whether there is a button to the storms. It makes room for whatever is open.
fn has_storms(map: &Map) -> bool {
    map.layers.tropical && map.open.is_none() && map.painted.is_some()
}

/// Opens the list of tropical storms, and says how many there are. It stands over the way back.
pub fn storm_button(s: &State) -> Option<El> {
    if !has_storms(&s.map) {
        return None;
    }
    let count = s.map.storms(s.now).len();
    let badge = el()
        .pin(None, Some(-3.0), Some(-3.0), None)
        .h(18.0)
        .px(if count > 9 { 4.0 } else { 6.0 })
        .center()
        .radius(9.0)
        .fill(WHITE.into())
        .child(print(count.to_string(), 11.0, 800.0, PANEL));
    let button = round(Icon::Storm, "Tropical systems", |s, _| s.toggle_panel(Panel::Storms(None))).child(badge);
    Some(button.slides(Edge::Leading))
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

/// A storm that was picked. Its winds stand beside the tape.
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
    // One under the other where there is no room for both.
    let lines = if width < 240.0 { col().gap(3.0) } else { row().gap(12.0) }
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
