//! What the map looks like: the maps to choose from at the top, the time down the right side, and
//! all that lies on the ground. What is at the foot is in `map_foot`.

use super::app::State;
use super::breeze::Flow;
use super::map::{Map, Panel};
use super::palette::{Rgb, WHITE, rgb};
use super::parts::{Icon, Press, print, storm_mark};
use super::{map_foot, tape};
use crate::map::paint::{self, world};
use crate::map::storms::Fix;
use crate::map::{FlowStyle, Kind, Storm, Style, Town};
use rune::{
    Cx, Drag, El, LineCap, MagnifyEvent, Shape, StrokeStyle, Tx, WheelEvent, canvas, canvas_live, col, el, row,
};

/// Panels over the map.
pub const PANEL: Rgb = rgb(0x2B3C55);
/// Their edge, which sets them apart from dark land.
pub const EDGE: f32 = 0.14;
/// The size of round buttons.
pub const BUTTON: f32 = 38.0;
/// From panels to the sides of the screen.
pub const SIDE: f32 = 10.0;

pub fn view(s: &State) -> El {
    let all = Some(0.0);
    s.map.region.view("map", |s: &State, cx: &mut Cx<State>| page(s, cx)).pin(all, all, all, all)
}

fn page(s: &State, cx: &Cx<State>) -> El {
    let (width, height) = cx.window_size();
    s.map.is_still.set(cx.is_reduced_motion());
    let safe = cx.safe_area();
    let (top, bottom) = (safe[0] + 8.0, safe[2].max(4.0) + 8.0);
    let under = top + BUTTON + 10.0;
    // The buttons under the tape stay clear of the layers.
    let tall = (height * 0.52).min(height - under - bottom - 2.0 * (BUTTON + 8.0) - map_foot::TALL - 6.0);
    let surface = el()
        .key("world")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .label("Map")
        .on_layout(|s: &mut State, [_, _, width, height]| {
            if s.map.camera.size != [width, height] {
                s.map.camera.size = [width, height];
                s.center_map();
                s.tend_map();
            }
        })
        .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| s.drag_map(drag, tx))
        .on_wheel(|s: &mut State, wheel: WheelEvent, tx: &mut Tx| {
            s.wheel_map(wheel, tx);
            true
        })
        .on_magnify(|s: &mut State, pinch: MagnifyEvent, tx: &mut Tx| {
            s.pinch_map(pinch, tx);
            true
        })
        .child(ground(s, [width, height], top, tall));
    let bar = row()
        .key("bar")
        .absolute(SIDE, top)
        .gap(6.0)
        .child(round(Icon::Back, "Back", |s, _| {
            s.back();
        }))
        .child(maps(s));
    let card = match &s.map.open {
        Some(Panel::Storm { on_top: true, .. }) => {
            map_foot::storm(s, width - 2.0 * SIDE - tape::WIDE - tape::WINDS - 6.0)
        }
        _ => None,
    };
    el().key("map")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(paint::space(s.map.style).into())
        .child(surface)
        .children(tags(s, [width, height], under, bottom))
        .child(bar)
        .child(map_foot::view(s, width - 2.0 * SIDE).pin(Some(SIDE), None, None, Some(bottom)))
        .child(times(s, width, tall).pin(None, Some(under), Some(8.0), None))
        .children(card.map(|card| card.absolute(SIDE, under)))
}

/// The tape, and the buttons under it, which never move.
fn times(s: &State, width: f32, tall: f32) -> El {
    let map = &s.map;
    let now = map.index.latest(map.kind, s.now);
    let is_away = map.playing.is_none() && map.tape.goal().unwrap_or(map.key(s.now).1) != now;
    let back = is_away.then(|| {
        el().key("Now")
            .size(BUTTON + 12.0, BUTTON - 8.0)
            .radius(BUTTON / 2.0)
            .center()
            .fill(PANEL.into())
            .border(1.0, WHITE.alpha(EDGE))
            .role("button")
            .label("Back to now")
            .press_scale(0.9)
            .tap(move |s, tx| s.glide_to(now, tx))
            .child(print("Now", 13.0, 700.0, WHITE))
    });
    let (icon, label) = if map.playing.is_some() { (Icon::Pause, "Pause") } else { (Icon::Play, "Play") };
    let play = round(icon, label, |s, tx| s.toggle_play(tx));
    let is_lost = s.city().filter(|_| map.painted.is_some()).is_some_and(|city| {
        let ([x, y], [width, height]) = (map.camera.place(city), map.camera.size);
        (x - width / 2.0).abs() > width / 4.0 || (y - height / 2.0).abs() > height / 4.0
    });
    let home = is_lost.then(|| {
        round(Icon::Pin, "Back to your city", |s, tx| {
            if let Some(center) = s.city() {
                let view = s.map.camera.view;
                s.map.camera.approach(paint::View { center, ..view }, tx.clock());
                tx.wake_at(tx.clock());
            }
        })
    });
    let style = round(Icon::Sheets, "Map style", |s, _| s.map.choosing = !s.map.choosing);
    let last = if map.choosing { row().children([styles(s)]) } else { row().gap(8.0).children(home) };
    // As wide as the screen, so that what comes and goes at the left moves nothing at the right.
    let line = || row().w_full().gap(8.0).items_center().justify_end().pr(6.0);
    col()
        .key("time and buttons")
        .w(width - 16.0)
        .items_end()
        .gap(8.0)
        .child(tape::view(s, tall))
        .child(line().children(back).child(play))
        .child(line().child(last).child(style))
}

/// A small round button on the map.
fn round(icon: Icon, label: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    el().key(label.to_owned())
        .size(BUTTON, BUTTON)
        .radius(BUTTON / 2.0)
        .center()
        .fill(PANEL.into())
        .border(1.0, WHITE.alpha(EDGE))
        .role("button")
        .label(label)
        .press_scale(0.9)
        .tap(press)
        .child(icon.draw(20.0, WHITE))
}

/// One of a few words that exclude each other.
pub fn word(name: &str, picked: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    sized_word(name, picked, 13.5, press)
}

/// The same in letters of a size, where there is less room.
pub fn sized_word(name: &str, picked: bool, size: f32, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let (fill, ink) = if picked { (WHITE.alpha(1.0), PANEL) } else { (WHITE.alpha(0.0), WHITE) };
    el().h(BUTTON - 6.0)
        .center()
        .radius(BUTTON / 2.0 - 3.0)
        .fill(fill)
        .role("radio")
        .label(name.to_owned())
        .checked(picked)
        .press_scale(0.95)
        .pick(press)
        .child(print(name, size, 650.0, ink))
}

fn pill(key: &'static str) -> El {
    row().key(key).px(3.0).py(3.0).radius(BUTTON / 2.0).fill(PANEL.into()).border(1.0, WHITE.alpha(EDGE))
}

/// Chooses the map.
fn maps(s: &State) -> El {
    let chips =
        Kind::MAPS.map(|kind| word(kind.name(), kind == s.map.kind, move |s, tx| s.pick_map(kind, tx)).px(11.0));
    pill("maps").children(chips)
}

/// Chooses what the weather is painted on.
fn styles(s: &State) -> El {
    let chips =
        Style::ALL.map(|style| word(style.name(), style == s.map.style, move |s, _| s.pick_style(style)).px(11.0));
    pill("styles").children(chips)
}

/// The colour of words and lines on the ground, and the one around them.
fn inks(style: Style) -> (Rgb, Rgb) {
    if style.is_light() { (rgb(0x17263A), WHITE) } else { (WHITE, rgb(0x17263A)) }
}

/// Everything that moves with the map.
fn ground(s: &State, [width, height]: [f32; 2], top: f32, tall: f32) -> El {
    let map = &s.map;
    let world = el()
        .absolute(0.0, 0.0)
        .size(width, height)
        .origin(0.0, 0.0)
        .live_scale(&map.camera.scale)
        .live_offset(&map.camera.offset);
    let Some(painted) = &map.painted else { return world };
    let whole = || el().absolute(0.0, 0.0).size(width, height);
    let [w, h] = painted.ground.canvas.size;
    let picture = el().absolute((width - w) / 2.0, (height - h) / 2.0).size(w, h).key("picture").pixels(&map.picture);
    let (ink, around) = inks(painted.ground.style);
    let pin = |at: [f64; 2]| pinned(map, at);
    let dot = |size: f32, color: rune::Color| {
        el().absolute(-size / 2.0, -size / 2.0).size(size, size).radius(size / 2.0).fill(color)
    };
    // An edge of the opposite colour, which reads on every weather.
    let shaded = |words: &str, size: f32, weight: f32| {
        let words = |color: rune::Color| print(words, size, weight, color);
        el().child(words(around.alpha(0.85)).absolute(0.6, 0.9)).child(words(ink.into()))
    };
    let city = s.city();
    let is_clear = |town: &&Town| {
        let [x, y] = map.camera.place(town.at);
        !city.is_some_and(|city| {
            let [a, b] = map.camera.place(city);
            (x - a).abs() < 70.0 && (y - b).abs() < 20.0
        })
    };
    let layers = map.layers;
    let heat = painted.moment(Kind::Temperature).filter(|_| layers.temps && map.is_close());
    let temp = |at: [f64; 2]| Some(s.units().temp(paint::number(Kind::Temperature, heat?, at)?));
    let winds = if map.picked().is_some() { tape::WINDS } else { 0.0 };
    let beside_tape = width - tape::WIDE - winds - 12.0;
    // A name that would run under the tape or its buttons goes to the other side of its town, if there is room.
    let is_cut = |sign: &Sign| {
        let [x, _] = map.camera.drawn(sign.town.at);
        !sign.is_left && x < width && x + sign.room[2] > beside_tape
    };
    let foot = top + BUTTON + 10.0 + tall + 2.0 * (BUTTON + 8.0) + 8.0;
    let is_at_tape = |sign: &Sign| (top..foot).contains(&map.camera.drawn(sign.town.at)[1]);
    let has_towns = layers.labels || heat.is_some();
    let mut signs = map.towns.each_ref().map(|towns| {
        let towns = towns.iter().filter(|_| has_towns).filter(is_clear);
        towns.map(|town| Sign::new(map, town, temp(town.at))).collect::<Vec<_>>()
    });
    let mut taken: Vec<[f32; 4]> = signs.iter().flatten().map(|sign| sign.room).collect();
    for sign in signs.iter_mut().flatten().filter(|sign| is_cut(sign)) {
        let left = sign.on_the_left();
        let is_free = taken.iter().all(|other| *other == sign.room || !overlap(other, &left));
        if is_free && map.camera.drawn(sign.town.at)[0] < beside_tape {
            taken.push(left);
            (sign.room, sign.is_left) = (left, true);
        }
    }
    signs.iter_mut().for_each(|signs| signs.retain(|sign| !(is_cut(sign) && is_at_tape(sign))));
    taken.extend(city.map(|city| map.camera.place(city)).map(|[x, y]| [x - 12.0, y - 12.0, 90.0, 24.0]));
    let name = |Sign { town, temp, is_left, .. }: &Sign| {
        let name = row()
            .gap(4.0)
            .children(layers.labels.then(|| shaded(&town.name, 12.5, 600.0)))
            .children(temp.as_ref().map(|temp| shaded(temp, 12.5, 850.0)));
        let name = if *is_left { name.pin(None, Some(-9.0), Some(8.0), None) } else { name.absolute(7.0, -9.0) };
        pin(town.at)
            .key(format!("town {} {:.4}", town.name, town.at[0]))
            .child(dot(6.0, around.alpha(0.5)))
            .child(dot(4.0, ink.into()))
            .child(name)
    };
    let names = signs.iter().zip(&map.names).enumerate().map(|(i, (signs, opacity))| {
        whole().key(format!("names {i}")).live_opacity(opacity).children(signs.iter().map(name))
    });
    // The city always has what the map is about. Its temperature will do on a map of rain.
    let number = |at: [f64; 2]| {
        let kind = painted.kind()?;
        let value = painted.moment(kind).and_then(|moment| paint::number(kind, moment, at));
        match (kind, value) {
            (Kind::Temperature, Some(value)) => Some(s.units().temp(value)),
            (Kind::Wind, Some(value)) => Some(format!("{} {}", s.units().wind(value), s.units().wind_unit())),
            (Kind::Humidity, Some(value)) => Some(format!("{value:.0}%")),
            _ => temp(at),
        }
    };
    let city = city.map(|at| {
        pin(at)
            .key("city")
            .child(dot(24.0, ink.alpha(0.28)))
            .child(dot(13.0, ink.into()))
            .child(dot(7.0, around.into()))
            .children(number(at).map(|number| shaded(&number, 19.0, 850.0).absolute(16.0, -12.0)))
    });
    let is_moving = layers.flow_style != FlowStyle::Arrows;
    let streaks = canvas_live(&map.breeze.shape).key("streaks").absolute(0.0, 0.0).size(width, height);
    let arrows = painted.flow.as_ref().filter(|_| layers.flow && layers.flow_style != FlowStyle::Moving).map(|flow| {
        canvas(arrows(map, flow, is_moving, &taken, ink, around)).key("arrows").absolute(0.0, 0.0).size(width, height)
    });
    // The world, and the same again on both sides of it.
    let side = map.camera.base.zoom as f32;
    let [left, up] = [0, 1].map(|i| (-map.camera.base.center[i] * map.camera.base.zoom) as f32);
    let atlas = map.atlas.painted.iter().flat_map(|_| [-1.0, 0.0, 1.0]).map(|turn| {
        el().absolute(left + width / 2.0 + turn * side, up + height / 2.0).size(side, side).pixels(&map.atlas.picture)
    });
    let atlas = whole().key("atlas").live_opacity(&map.atlas.opacity).children(atlas);
    let strength = if painted.ground.style.is_light() { 0.3 } else { 0.2 };
    let grid = layers.grid.then(|| {
        let (lines, figures) = grid(map, ink.alpha(strength), top + BUTTON + 6.0);
        let figures =
            figures.into_iter().map(|(at, words)| pin(at).child(shaded(&words, 11.0, 600.0).absolute(4.0, 1.0)));
        whole()
            .key("grid")
            .child(canvas(lines).absolute(0.0, 0.0).size(width, height))
            .child(whole().live_opacity(&map.fixed).children(figures))
    });
    let picked = map.picked();
    let track = picked.map(|storm| {
        let names =
            days(s, storm).into_iter().map(|(at, day)| pin(at).child(shaded(day, 11.5, 700.0).absolute(9.0, -7.5)));
        whole()
            .key("track")
            .child(canvas(track(map, storm, ink, around)).absolute(0.0, 0.0).size(width, height))
            .children(names)
    });
    let storms = map.storms(s.now).into_iter().filter(|_| layers.tropical).map(|(storm, fix)| {
        let is_picked = picked.is_some_and(|picked| picked.id == storm.id);
        let size = if is_picked { 34.0 } else { 26.0 };
        let name = shaded(&storm.name, 12.5, 750.0);
        pin(paint::world(fix.lon, fix.lat))
            .key(format!("storm {}", storm.id))
            .children(is_picked.then(|| dot(44.0, ink.alpha(0.2))))
            .child(storm_mark(size, fix.lat < 0.0, ink, around).absolute(-size / 2.0, -size / 2.0))
            .children((!is_picked).then(|| name.absolute(13.0, -9.0)))
    });
    map.laid_out.set(Some(map.camera.view));
    map.fixed.snap(1.0);
    world
        .child(atlas)
        .child(picture)
        .children(grid)
        .children((layers.flow && is_moving).then_some(streaks))
        .children(arrows)
        .children(track)
        .children(names)
        .children(city)
        .children(storms)
}

/// What is written at a town.
struct Sign<'a> {
    town: &'a Town,
    temp: Option<String>,
    is_left: bool,
    /// About the room it takes with the dot: left, top, width and height.
    room: [f32; 4],
}

impl Sign<'_> {
    fn new<'a>(map: &Map, town: &'a Town, temp: Option<String>) -> Sign<'a> {
        let letters = if map.layers.labels { town.name.chars().count() } else { 0 };
        let wide = letters as f32 * 6.7 + temp.as_ref().map_or(0.0, |temp| 4.0 + temp.chars().count() as f32 * 7.2);
        let [x, y] = map.camera.place(town.at);
        Sign { town, temp, is_left: false, room: [x - 4.0, y - 8.0, wide + 11.0, 16.0] }
    }

    fn on_the_left(&self) -> [f32; 4] {
        let [left, top, wide, high] = self.room;
        [left + 8.0 - wide, top, wide, high]
    }
}

fn overlap(a: &[f32; 4], b: &[f32; 4]) -> bool {
    (0..2).all(|i| a[i] < b[i] + b[i + 2] && b[i] < a[i] + a[i + 2])
}

/// Something at a place on the ground that keeps its size while the map is zoomed.
fn pinned(map: &Map, at: [f64; 2]) -> El {
    let [x, y] = map.camera.place(at);
    el().absolute(x, y).size(1.0, 1.0).origin(0.0, 0.0).screen_box(true)
}

/// Arrows with the wind, the same distance apart everywhere. They keep their place on the ground as
/// long as the zoom stays. On a map of the wind the colour says how strong it is, and on others their
/// length does. None are drawn over what is written on the ground.
fn arrows(map: &Map, flow: &Flow, has_streaks: bool, taken: &[[f32; 4]], ink: Rgb, around: Rgb) -> Shape {
    let (view, [width, height]) = (map.camera.base, map.camera.size);
    let apart = if has_streaks { 66.0 } else { 48.0 };
    let steps = |i: usize, size: f32| {
        // The picture is larger than the screen.
        let reach = f64::from(size) * 0.75;
        let at = |k: i64| k as f64 * apart;
        let middle = view.center[i] * view.zoom;
        let first = ((middle - reach) / apart).ceil() as i64;
        (first..).map(at).take_while(move |at| *at < middle + reach).map(move |at| (at - middle) as f32 + size / 2.0)
    };
    let mut shape = Shape::new();
    for y in steps(1, height) {
        for x in steps(0, width) {
            let own = [x - 8.0, y - 8.0, 16.0, 16.0];
            if taken.iter().any(|room| overlap(room, &own)) {
                continue;
            }
            let Some([right, down]) = flow.at([x, y], map.camera.size) else { continue };
            let speed = right.hypot(down) * 3.6;
            if speed < 3.0 {
                continue;
            }
            let long = match speed {
                _ if map.kind == Kind::Wind => 17.0,
                v if v < 20.0 => 11.0,
                v if v < 40.0 => 17.0,
                _ => 24.0,
            };
            let [a, b] = [right, down].map(|v| v * 3.6 / speed);
            let at = |along: f32, aside: f32| [x + a * along - b * aside, y + b * along + a * aside];
            let (tail, tip) = (at(-long / 2.0, 0.0), at(long / 2.0, 0.0));
            let head = vec![at(long / 2.0 - 4.5, -3.5), tip, at(long / 2.0 - 4.5, 3.5)];
            for (width, color) in [(3.4, around.alpha(0.4)), (1.5, ink.alpha(0.92))] {
                shape = shape.line(tail, tip, width, LineCap::Round, color).stroke(head.clone(), width, color);
            }
        }
    }
    shape
}

/// Lines of longitude and latitude, with figures along the top and the left side of the screen.
fn grid(map: &Map, color: rune::Color, top: f32) -> (Shape, Vec<([f64; 2], String)>) {
    let (view, [width, height]) = (map.camera.base, map.camera.size);
    let steps: [i32; 5] = [1, 2, 5, 10, 30];
    let step = steps.into_iter().find(|step| view.zoom / 360.0 * f64::from(*step) > 84.0).unwrap_or(30);
    let mut shape = Shape::new();
    let mut figures = Vec::new();
    // On the ground, where the figures go on the screen.
    let now = map.camera.view;
    let [left, above] = [(12.0 - width / 2.0, 0), (top - height / 2.0, 1)]
        .map(|(points, i)| now.center[i] + f64::from(points) / now.zoom);
    let is_on_screen = |at: [f64; 2]| {
        let [x, y] = map.camera.drawn(at);
        (12.0..width - 84.0).contains(&x) && (top - 1.0..height - 130.0).contains(&y)
    };
    let room = f64::from(width) * 0.75;
    for lon in (-180i32..180).step_by(step as usize) {
        let x = world(f64::from(lon), 0.0)[0];
        let x = x + (view.center[0] - x).round();
        for x in [x - 1.0, x, x + 1.0] {
            let at = (x - view.center[0]) * view.zoom;
            if at.abs() < room {
                let at = at as f32 + width / 2.0;
                shape = shape.segment([at, -0.25 * height], [at, 1.25 * height], 0.8, LineCap::Butt, color);
            }
        }
        let place = [x, above];
        let half = if lon == 0 || lon == -180 {
            ""
        } else if lon < 0 {
            "W"
        } else {
            "E"
        };
        figures.push((place, format!("{}°{half}", lon.abs())));
    }
    for lat in (-80i32..=80).filter(|lat| lat % step == 0) {
        let y = world(0.0, f64::from(lat))[1];
        let at = ((y - view.center[1]) * view.zoom) as f32 + height / 2.0;
        if (-0.25 * height..1.25 * height).contains(&at) {
            shape = shape.segment([-0.25 * width, at], [1.25 * width, at], 0.8, LineCap::Butt, color);
        }
        let half = if lat == 0 {
            ""
        } else if lat < 0 {
            "S"
        } else {
            "N"
        };
        figures.push(([left, y], format!("{}°{half}", lat.abs())));
    }
    figures.retain(|(at, _)| is_on_screen(*at));
    // One of each kind may land on the other.
    let (across, down): (Vec<_>, Vec<_>) = figures.into_iter().partition(|(at, _)| at[1] == above);
    let is_free = |at: [f64; 2]| {
        let [x, y] = map.camera.drawn(at);
        across.iter().all(|(other, _)| {
            let [a, b] = map.camera.drawn(*other);
            (x - a).abs() > 34.0 || (y - b).abs() > 16.0
        })
    };
    let down: Vec<_> = down.into_iter().filter(|(at, _)| is_free(*at)).collect();
    (shape, across.into_iter().chain(down).collect())
}

/// The places of a storm on the page, one after the other, also over the edge of the world.
fn places<'a>(map: &Map, storm: &'a Storm) -> Vec<(&'a Fix, [f32; 2])> {
    let side = map.camera.base.zoom as f32;
    let mut last: Option<f32> = None;
    let near = |fix: &'a Fix| {
        let [mut x, y] = map.camera.place(world(fix.lon, fix.lat));
        if let Some(last) = last {
            x += ((last - x) / side).round() * side;
        }
        last = Some(x);
        (fix, [x, y])
    };
    storm.fixes().map(near).collect()
}

/// Where a storm was, as a line with dots, and where it is expected, as dashes with rings.
fn track(map: &Map, storm: &Storm, ink: Rgb, around: Rgb) -> Shape {
    let places = places(map, storm);
    let (seen, ahead) = places.split_at(storm.seen.len());
    let line = |places: &[(&Fix, [f32; 2])]| places.iter().map(|(_, at)| *at).collect::<Vec<_>>();
    let mut shape = Shape::new();
    let mut from = 0;
    for leg in storm.legs() {
        let leg = line(&seen[from..from + leg.len()]);
        from += leg.len();
        shape = shape.stroke(leg.clone(), 4.4, around.alpha(0.45)).stroke(leg, 2.0, ink.into());
    }
    let next: Vec<_> = seen.last().filter(|_| !ahead.is_empty()).into_iter().chain(ahead).copied().collect();
    let dashes = StrokeStyle::default().with_dash_array([5.0, 5.0]);
    shape = shape.stroke_styled(line(&next), false, 4.4, dashes.clone(), around.alpha(0.45)).stroke_styled(
        line(&next),
        false,
        2.0,
        dashes,
        ink.into(),
    );
    let disc = |shape: Shape, [x, y]: [f32; 2], size: f32, color: rune::Color| {
        shape.rounded_rect([x - size / 2.0, y - size / 2.0, size, size], size / 2.0, color)
    };
    for (_, at) in seen {
        shape = disc(disc(shape, *at, 6.4, around.alpha(0.5)), *at, 4.4, ink.into());
    }
    for (_, at) in ahead {
        shape = disc(disc(shape, *at, 7.6, ink.into()), *at, 4.4, around.into());
    }
    shape
}

/// The first place of each day to come, with the name of the day.
fn days(s: &State, storm: &Storm) -> Vec<([f64; 2], &'static str)> {
    let Some(zone) = s.place().map(|place| place.zone()) else { return Vec::new() };
    let mut last = storm.seen.last().map(|fix| zone.midnight(fix.time));
    let mut found = Vec::new();
    for fix in &storm.ahead {
        let day = zone.midnight(fix.time);
        if last != Some(day) {
            found.push((world(fix.lon, fix.lat), &zone.weekday(fix.time)[..3]));
        }
        last = Some(day);
    }
    found
}

/// The names of storms that are less than a screen away, at the side where they are.
fn tags(s: &State, [width, height]: [f32; 2], top: f32, bottom: f32) -> Option<El> {
    let map = &s.map;
    if !map.layers.tropical || map.painted.is_none() || map.open.is_some() {
        return None;
    }
    let far = |[x, y]: [f32; 2]| {
        let out = |v: f32, size: f32| (-v).max(v - size).max(0.0) / size;
        out(x, width).max(out(y, height))
    };
    let mut away: Vec<_> = map
        .storms(s.now)
        .into_iter()
        .map(|(storm, fix)| (storm, map.camera.drawn(world(fix.lon, fix.lat))))
        .filter(|(_, at)| far(*at) > 0.0 && far(*at) < 1.0)
        .collect();
    away.sort_by(|a, b| far(a.1).total_cmp(&far(b.1)));
    let tag = |(i, (storm, [x, y])): (usize, (&Storm, [f32; 2]))| {
        // The tape is at the right, so tags there stay left of it.
        let (is_left, is_right) = (x < 0.0, x > width);
        let y = (y - 15.0).clamp(top + 8.0, height - bottom - 130.0)
            + if is_left || is_right { 0.0 } else { 34.0 * i as f32 };
        let arrow = if is_left {
            "‹"
        } else if is_right {
            "›"
        } else if y < height / 2.0 {
            "↑"
        } else {
            "↓"
        };
        let id = storm.id.clone();
        let words = |words: String| print(words, 12.0, 700.0, WHITE);
        let tag = row()
            .key(format!("tag {id}"))
            .h(30.0)
            .px(9.0)
            .gap(5.0)
            .items_center()
            .radius(15.0)
            .fill(PANEL.into())
            .border(1.0, WHITE.alpha(EDGE))
            .role("button")
            .label(format!("Go to {}", storm.name))
            .press_scale(0.94)
            .tap(move |s, tx| s.pick_storm(id.clone(), true, tx));
        let tag = if is_right {
            tag.child(words(storm.name.clone())).child(words(arrow.into()))
        } else {
            tag.child(words(arrow.into())).child(words(storm.name.clone()))
        };
        match (is_left, is_right) {
            (true, _) => tag.pin(Some(SIDE), Some(y), None, None),
            (_, true) => tag.pin(None, Some(y), Some(tape::WIDE + 40.0), None),
            _ => tag.absolute(x.clamp(SIDE, width - 180.0), y),
        }
    };
    let tags: Vec<El> = away.into_iter().take(2).enumerate().map(tag).collect();
    (!tags.is_empty())
        .then(|| el().key("tags").absolute(0.0, 0.0).size(width, height).live_opacity(&map.fixed).children(tags))
}
