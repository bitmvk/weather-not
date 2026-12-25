//! What the map looks like, and all that lies on the ground. The time is at the bottom right, and
//! makes room for the sheet with all that is chosen, see `map_foot`. What the colours mean is at the
//! top right, see `map_key`.

use super::app::State;
use super::map::{Map, Panel};
use super::palette::{Rgb, WHITE, rgb};
use super::parts::{FeltPress, Icon, Slides, print, storm_mark};
use super::theme::Theme;
use super::{map_foot, map_key, tape};
use crate::map::paint::{self, View, world};
use crate::map::storms::Fix;
use crate::map::{Kind, Layer, Storm, Town};
use rune::{
    Cx, Drag, Edge, El, LineCap, MagnifyEvent, Shape, StrokeStyle, Tx, WheelEvent, canvas, canvas_live, col, el, row,
};

/// Between what is over the map.
pub const GAP: f32 = 6.0;
/// How tall small buttons are, and those at the foot, which a thumb presses.
pub const BUTTON: f32 = 38.0;
pub const THUMB: f32 = 46.0;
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
    // What the colours mean stays clear of what is over the tape.
    let over = map_key::TALL + BUTTON + THUMB + 3.0 * GAP;
    let tall = (height * 0.45).min(height - top - bottom - over - tape::FOOT);
    let band = [height - bottom - tall - tape::FOOT, height - bottom];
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
        .child(ground(s, [width, height], top, band));
    let card = match &s.map.open {
        Some(Panel::Storm { on_top: true, .. }) => map_foot::storm(s, width - 2.0 * SIDE),
        _ => None,
    };
    el().key("map")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(paint::space(s.map.style).into())
        .child(surface)
        .children(tags(s, [width, height], top, band))
        .children((s.map.open != Some(Panel::Sheet)).then(|| times(s, tall).pin(None, None, Some(0.0), Some(bottom))))
        .children(map_foot::storm_button(s).map(|b| b.pin(Some(SIDE), None, None, Some(bottom + THUMB + GAP))))
        .child(map_foot::view(s, width - 2.0 * SIDE).pin(Some(SIDE), None, None, Some(bottom)))
        .children(card.map(|card| card.slides(Edge::Leading).absolute(SIDE, top + map_key::TALL + GAP)))
        .child(map_key::view(s).pin(None, Some(top), Some(SIDE), None))
}

/// The tape, and over it the ways back: to now, and to the city.
fn times(s: &State, tall: f32) -> El {
    let (t, map) = (s.theme(), &s.map);
    let now = map.index.latest(map.kind, s.now);
    let is_away = map.playing.is_none() && map.tape.goal().unwrap_or(map.key(s.now).1) != now;
    let back = is_away.then(|| {
        el().key("Now")
            .size(tape::WIDE, BUTTON)
            .radius(t.corner(BUTTON / 2.0))
            .center()
            .fill(t.panel_over_the_map.into())
            .border(1.0, t.panel_edge())
            .role("button")
            .label("Back to now")
            .press_scale(0.9)
            .tap(move |s, tx| s.glide_to(now, tx))
            .child(t.print("Now", 13.0, 700.0, t.ink))
    });
    let is_lost = s.city().filter(|_| map.painted.is_some()).is_some_and(|city| {
        let ([x, y], [width, height]) = (map.camera.place(city), map.camera.size);
        (x - width / 2.0).abs() > width / 4.0 || (y - height / 2.0).abs() > height / 4.0
    });
    let home = is_lost.then(|| {
        round(&t, Icon::Pin, "Back to your city", |s, tx| {
            if let Some(center) = s.city() {
                let view = s.map.camera.view;
                s.map.camera.approach(View { center, ..view }, tx.clock());
                tx.wake_at(tx.clock());
            }
        })
    });
    col()
        .key("timeline")
        .pr(SIDE)
        .items_center()
        .gap(GAP)
        .slides(Edge::Trailing)
        .children(home)
        .children(back)
        .child(tape::view(s, tall))
}

/// A round button at the foot of the map.
pub fn round(t: &Theme, icon: Icon, label: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    el().key(label.to_owned())
        .size(THUMB, THUMB)
        .radius(t.corner(THUMB / 2.0))
        .center()
        .fill(t.panel_over_the_map.into())
        .border(1.0, t.panel_edge())
        .role("button")
        .label(label)
        .press_scale(0.9)
        .tap(press)
        .child(icon.draw(20.0, t.ink))
}

/// The colour of words and lines on the ground, and the one around them.
fn inks(is_dark: bool) -> (Rgb, Rgb) {
    if is_dark { (WHITE, rgb(0x17263A)) } else { (rgb(0x17263A), WHITE) }
}

/// Everything that moves with the map.
fn ground(s: &State, [width, height]: [f32; 2], top: f32, [from, to]: [f32; 2]) -> El {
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
    // Lines cross from day to night, so they go by the ground. All else goes by where it is.
    let (ink, around) = inks(!painted.ground.style.is_light());
    let inks_at = |at: [f64; 2]| inks(map.is_dark(s.now, at));
    let pin = |at: [f64; 2]| pinned(map, at);
    let dot = |size: f32, color: rune::Color| {
        el().absolute(-size / 2.0, -size / 2.0).size(size, size).radius(size / 2.0).fill(color)
    };
    // An edge of the opposite colour, which reads on every weather.
    let shaded = |at: [f64; 2], words: &str, size: f32, weight: f32| {
        let (ink, around) = inks_at(at);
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
    // On a map in degrees, the towns have what it is about.
    let kind = painted.kind().unwrap_or_default();
    let heat = if kind.is_degrees() { kind } else { Kind::Temperature };
    let has_temps = layers.temps && map.is_close();
    let temp = |at: [f64; 2]| Some(s.units().temp(painted.number(heat, at).filter(|_| has_temps)?));
    let winds = if map.picked().is_some() { tape::WINDS } else { 0.0 };
    let beside_tape = width - tape::WIDE - winds - 12.0;
    // A name that would run under the tape goes to the other side of its town, if there is room.
    let is_cut = |sign: &Sign| {
        let [x, _] = map.camera.drawn(sign.town.at);
        !sign.is_left && x < width && x + sign.room[2] > beside_tape
    };
    let is_at_tape = |sign: &Sign| (from..to).contains(&map.camera.drawn(sign.town.at)[1]);
    let has_towns = layers.labels || has_temps;
    let mut signs = map.towns.each_ref().map(|towns| {
        let towns = towns.iter().filter(|_| has_towns).filter(is_clear);
        towns.map(|town| Sign::new(map, town, temp(town.at))).collect::<Vec<_>>()
    });
    let mut taken: Vec<[f32; 4]> = signs.iter().flatten().map(|sign| sign.room).collect();
    // The city and its number.
    taken.extend(city.map(|city| map.camera.place(city)).map(|[x, y]| [x - 12.0, y - 14.0, 116.0, 28.0]));
    for sign in signs.iter_mut().flatten().filter(|sign| is_cut(sign)) {
        let left = sign.on_the_left();
        let is_free = taken.iter().all(|other| *other == sign.room || !overlap(other, &left));
        if is_free && map.camera.drawn(sign.town.at)[0] < beside_tape {
            taken.push(left);
            (sign.room, sign.is_left) = (left, true);
        }
    }
    signs.iter_mut().for_each(|signs| signs.retain(|sign| !(is_cut(sign) && is_at_tape(sign))));
    let name = |Sign { town, temp, is_left, .. }: &Sign| {
        let (ink, around) = inks_at(town.at);
        let name = row()
            .gap(4.0)
            .children(layers.labels.then(|| shaded(town.at, &town.name, 12.5, 600.0)))
            .children(temp.as_ref().map(|temp| shaded(town.at, temp, 12.5, 850.0)));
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
        let Some(value) = painted.number(kind, at) else { return temp(at) };
        Some(match kind {
            Kind::Wind | Kind::Gusts => format!("{} {}", s.units().wind(value), s.units().wind_unit()),
            Kind::Humidity => format!("{value:.0}%"),
            _ => s.units().temp(value),
        })
    };
    let city = city.map(|at| {
        let (ink, around) = inks_at(at);
        pin(at)
            .key("city")
            .child(dot(24.0, ink.alpha(0.28)))
            .child(dot(13.0, ink.into()))
            .child(dot(7.0, around.into()))
            .children(number(at).map(|number| shaded(at, &number, 19.0, 850.0).absolute(16.0, -12.0)))
    });
    let streaks = canvas_live(&map.breeze.shape).key("streaks").absolute(0.0, 0.0).size(width, height);
    // The world, and the same again on both sides of it.
    let side = map.camera.base.zoom as f32;
    let [left, up] = [0, 1].map(|i| (-map.camera.base.center[i] * map.camera.base.zoom) as f32);
    let atlas = map.atlas.painted.iter().flat_map(|_| [-1.0, 0.0, 1.0]).map(|turn| {
        el().absolute(left + width / 2.0 + turn * side, up + height / 2.0).size(side, side).pixels(&map.atlas.picture)
    });
    let atlas = whole().key("atlas").live_opacity(&map.atlas.opacity).children(atlas);
    let strength = if painted.ground.style.is_light() { 0.3 } else { 0.2 };
    let grid = layers.grid.then(|| {
        let (lines, figures) = grid(map, ink.alpha(strength), top + 2.0);
        let figures =
            figures.into_iter().map(|(at, words)| pin(at).child(shaded(at, &words, 11.0, 600.0).absolute(4.0, 1.0)));
        whole()
            .key("grid")
            .child(canvas(lines).absolute(0.0, 0.0).size(width, height))
            .child(whole().live_opacity(&map.fixed).children(figures))
    });
    let picked = map.picked();
    let track = picked.map(|storm| {
        let names =
            days(s, storm).into_iter().map(|(at, day)| pin(at).child(shaded(at, day, 11.5, 700.0).absolute(9.0, -7.5)));
        whole()
            .key("track")
            .child(canvas(track(map, storm, ink, around)).absolute(0.0, 0.0).size(width, height))
            .children(names)
    });
    let storms = map.storms(s.now).into_iter().filter(|_| layers.tropical).map(|(storm, fix)| {
        let is_picked = picked.is_some_and(|picked| picked.id == storm.id);
        let size = if is_picked { 34.0 } else { 26.0 };
        let at = paint::world(fix.lon, fix.lat);
        let (ink, around) = inks_at(at);
        let name = shaded(at, &storm.name, 12.5, 750.0);
        pin(at)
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
        .children(
            layers.night.then(|| canvas_live(&map.night.shape).key("night").absolute(0.0, 0.0).size(width, height)),
        )
        .children(grid)
        .children(layers.has(Layer::Wind, map.kind).then_some(streaks))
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
        (12.0..width - 84.0).contains(&x) && (top - 1.0..height - 150.0).contains(&y)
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
fn tags(s: &State, [width, height]: [f32; 2], top: f32, [from, to]: [f32; 2]) -> Option<El> {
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
    let t = s.theme();
    let tag = |(i, (storm, [x, y])): (usize, (&Storm, [f32; 2]))| {
        let (is_left, is_right) = (x < 0.0, x > width);
        let y = (y - 15.0).clamp(top + map_key::TALL + 8.0, to - 145.0)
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
        let words = |words: String| print(words, 12.0, 700.0, t.ink);
        let tag = row()
            .key(format!("tag {id}"))
            .h(30.0)
            .px(9.0)
            .gap(5.0)
            .items_center()
            .radius(t.corner(15.0))
            .fill(t.panel_over_the_map.into())
            .border(1.0, t.panel_edge())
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
            // Left of the tape and what is over it.
            (_, true) => tag.pin(None, Some(y), Some(if y > from - 130.0 { tape::WIDE + 40.0 } else { SIDE }), None),
            _ => tag.absolute(x.clamp(SIDE, width - 180.0), y),
        }
    };
    let tags: Vec<El> = away.into_iter().take(2).enumerate().map(tag).collect();
    (!tags.is_empty())
        .then(|| el().key("tags").absolute(0.0, 0.0).size(width, height).live_opacity(&map.fixed).children(tags))
}
