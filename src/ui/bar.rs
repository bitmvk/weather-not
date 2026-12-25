use super::app::{Found, Locating, Page, State};
use super::palette::rgb;
use super::parts::{FeltPress, Icon};
use crate::barry::{Briefing, SplitMix64};
use crate::place::Place;
use crate::units::UnixSeconds;
use crate::weather::HOUR;
use rune::{Cx, Drag, Edge, El, Phase, ScrollSpec, Transition, Tx, col, el, row};

const HEIGHT: f32 = 56.0;
const FARTHEST_SWIPE_THAT_CHANGES_NOTHING: f32 = 48.0;

pub fn reach(safe_area_at_the_bottom: f32) -> f32 {
    safe_area_at_the_bottom.max(6.0) + 8.0 + HEIGHT
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let t = s.theme();
    let bottom = cx.safe_area()[2];
    let name = s.place().map_or("Choose a city", |p| p.name.as_str());
    let map = t.icon_button(Icon::Globe, "Open the map", |s, _| s.open_map()).size(56.0, 56.0);
    let city = row()
        .grow(1.0)
        .min_w(0.0)
        .h(56.0)
        .center()
        .gap(7.0)
        .role("button")
        .label(format!("{name}. Choose a city."))
        .press_scale(0.96)
        .tap(|s, _| s.open_cities())
        .child(t.print(name, 19.0, 800.0, t.ink).shrink().truncate())
        .child(Icon::Down.draw(18.0, t.ink));
    row()
        .key("bar")
        .pin(Some(14.0), None, Some(14.0), Some(reach(bottom) - HEIGHT))
        .h(HEIGHT)
        .radius(t.corner(28.0))
        .fill(t.bar_and_cities.into())
        .shadow(6.0, 24.0, rgb(0).alpha(0.28))
        .claims_drag_axis(true)
        .on_drag(State::swipe_bar)
        .child(t.icon_button(Icon::Sliders, "Settings", |s, _| s.open(Page::Settings)).size(56.0, 56.0))
        .child(city)
        .child(map)
}

impl State {
    pub fn swipe_bar(&mut self, drag: &mut Drag, tx: &mut Tx) {
        let is_sideways = drag.dx.abs() > drag.dy.abs();
        let is_swipe = is_sideways && drag.dx.abs() > FARTHEST_SWIPE_THAT_CHANGES_NOTHING;
        if drag.phase == Phase::Up && !drag.cancelled() && is_swipe {
            self.step_place(if drag.dx < 0.0 { 1 } else { -1 }, tx);
        }
    }
}

pub fn cities(s: &State, cx: &Cx<State>) -> Vec<El> {
    if !s.cities_open {
        return Vec::new();
    }
    let t = s.theme();
    let [top, _, bottom, _] = cx.safe_area();
    let veil = el()
        .key("veil")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgb(0x060A18).alpha(0.5))
        .label("Close the city list")
        .tap(|s, _| s.close_cities());
    let list = if s.search.is_typing() { found(s, State::add_place) } else { saved(s) };
    let sheet = col()
        .key("cities")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .max_h(cx.window_size().1 - top - 24.0)
        .radius(t.corner(28.0))
        .fill(t.bar_and_cities.into())
        .px(20.0)
        .pt(20.0)
        .pb(bottom.max(cx.keyboard_inset()) + 14.0)
        .gap(10.0)
        .transition(Transition::move_edge(Edge::Bottom))
        .on_press(keep_taps_from_the_veil)
        .child(search_field(s))
        .child(col().key("list").w_full().shrink().min_h(0.0).scroll(ScrollSpec::default()).child(list));
    vec![veil, sheet]
}

pub fn locate_button(s: &State) -> El {
    let t = s.theme();
    let words = match s.locating {
        Locating::Idle => "Use my location",
        Locating::Busy => "Finding you",
        Locating::Denied => "Location is not allowed. Search for your city instead.",
        Locating::Unavailable => "No location found. Is it switched on?",
    };
    row()
        .w_full()
        .min_h(52.0)
        .gap(12.0)
        .items_center()
        .role("button")
        .press_scale(0.98)
        .tap(|s, _| s.locate())
        .child(Icon::Pin.draw(22.0, t.ink))
        .child(t.print(words, 16.0, 600.0, t.ink).wrap().grow(1.0).shrink())
}

fn keep_taps_from_the_veil(_: &mut State) {}

fn saved(s: &State) -> El {
    let t = s.theme();
    let rows = s.settings.places.iter().enumerate().map(|(i, place)| {
        let line = glance(s, place).unwrap_or_else(|| place.area.clone());
        let temp = s.weather_now(place).map_or(String::new(), |now| s.units().temp(now.temp));
        let name = row()
            .gap(6.0)
            .items_center()
            .child(t.print(&place.name, 18.0, 800.0, t.ink).shrink().truncate())
            .children(place.follows_the_phone.then(|| Icon::Pin.draw(16.0, t.ink)));
        let mut item = row()
            .key(format!("place{i}"))
            .w_full()
            .min_h(60.0)
            .gap(12.0)
            .items_center()
            .role("button")
            .label(place.name.clone())
            .pick(move |s, _| s.show_place(i))
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .child(name)
                    .child(t.print(line, 14.5, 400.0, t.soft_ink(0.8)).wrap().w_full()),
            )
            .child(t.print(temp, 30.0, 600.0, t.ink));
        if s.settings.places.len() > 1 {
            item = item.child(
                el().size(44.0, 44.0)
                    .center()
                    .role("button")
                    .label(format!("Remove {}", place.name))
                    .tap(move |s, _| s.remove_place(i))
                    .child(Icon::Close.draw(18.0, t.soft_ink(0.6))),
            );
        }
        item
    });
    let follows = s.settings.places.iter().any(|p| p.follows_the_phone);
    col().w_full().gap(4.0).children(rows).children((!follows).then(|| locate_button(s)))
}

fn glance(s: &State, place: &Place) -> Option<String> {
    let forecast = s.forecast_for(place)?;
    if let Some(alert) = forecast.severe_warning() {
        return Some(alert.title.clone());
    }
    let briefing = Briefing::new(forecast, place, s.units(), s.now);
    let mut random = SplitMix64(seed_for_an_hour(place, s.now));
    Some(briefing.headline(s.level(), &[], &mut random).head.join(" "))
}

fn seed_for_an_hour(place: &Place, now: UnixSeconds) -> u64 {
    let hour = (now / HOUR) as u64;
    place.key().bytes().fold(hour, |seed, byte| seed.wrapping_mul(31).wrapping_add(u64::from(byte)))
}

pub fn search_field(s: &State) -> El {
    s.theme()
        .field(&s.search.text, "Find a city", |s| &mut s.search.text)
        .on_submit(|s: &mut State, _: &mut Tx| s.search_now())
}

pub fn found(s: &State, on_pick: impl Fn(&mut State, Place) + Copy + 'static) -> El {
    let t = s.theme();
    let note = |words: &str| el().h(52.0).items_center().child(t.print(words, 16.0, 400.0, t.soft_ink(0.8)));
    let places = match s.search.found() {
        Found::TooFewLetters => return note("Keep typing"),
        Found::Searching => return note("Searching"),
        Found::Unreachable => return note("The search could not be reached. Are you online?"),
        Found::Nothing => return note("No such place"),
        Found::Places(places) => places,
    };
    let rows = places.iter().enumerate().map(|(i, place)| {
        col()
            .key(format!("found{i}"))
            .w_full()
            .min_h(56.0)
            .justify_center()
            .role("button")
            .pick(move |s, _| {
                if let Some(place) = s.search.take_result(i) {
                    on_pick(s, place);
                }
            })
            .child(t.print(&place.name, 17.0, 700.0, t.ink).w_full().truncate())
            .child(t.print(&place.area, 14.0, 400.0, t.soft_ink(0.75)).w_full().truncate())
    });
    col().w_full().children(rows)
}
