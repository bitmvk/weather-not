//! The bottom bar, and the city list that opens from it.

use super::app::{Locating, Page, State};
use super::palette::{Rgb, WHITE, rgb};
use super::parts::{Icon, icon_button, print};
use crate::barry::{self, Random};
use crate::place::Place;
use rune::{Cx, Drag, Edge, El, Phase, ScrollSpec, TextEdit, Transition, Tx, col, el, row, text_input};

/// Height of the bar.
const HEIGHT: f32 = 56.0;

/// How much of the bottom of the screen the bar takes, with `safe` the phone's own part.
pub fn reach(safe: f32) -> f32 {
    safe.max(6.0) + 8.0 + HEIGHT
}

/// Settings on the left, the city in the middle, the map on the right.
pub fn bar(s: &State, cx: &Cx<State>, foot: Rgb) -> El {
    let bottom = cx.safe_area()[2];
    let on_map = s.pages.last() == Some(&Page::Map);
    let name = s.place().map_or("Choose a city", |p| p.name.as_str());
    let globe = el()
        .size(40.0, 40.0)
        .radius(20.0)
        .center()
        .fill(WHITE.alpha(if on_map { 1.0 } else { 0.0 }))
        .child(Icon::Globe.draw(24.0, if on_map { rgb(0x1A2536) } else { WHITE }));
    let map = el()
        .size(56.0, 56.0)
        .center()
        .role("button")
        .label(if on_map { "Close the map" } else { "Open the map" })
        .press_scale(0.9)
        .on_press(|s: &mut State| s.toggle_map())
        .child(globe);
    let city = row()
        .grow(1.0)
        .min_w(0.0)
        .h(56.0)
        .center()
        .gap(7.0)
        .role("button")
        .label(format!("{name}. Choose a city."))
        .press_scale(0.96)
        .on_press(|s: &mut State| s.open_cities())
        .child(print(name, 19.0, 800.0, WHITE).shrink().truncate())
        .child(Icon::Down.draw(18.0, WHITE));
    row()
        .key("bar")
        .pin(Some(14.0), None, Some(14.0), Some(reach(bottom) - HEIGHT))
        .h(HEIGHT)
        .radius(28.0)
        .fill(raised(foot).into())
        .shadow(6.0, 24.0, rgb(0).alpha(0.28))
        .claims_drag_axis(true)
        .on_drag(|s: &mut State, drag: &mut Drag, _: &mut Tx| {
            // Swipe the bar to change city.
            if drag.phase == Phase::Up && !drag.cancelled() && drag.dx.abs() > 48.0 && drag.dx.abs() > drag.dy.abs() {
                s.step_place(if drag.dx < 0.0 { 1 } else { -1 });
            }
        })
        .child(icon_button(Icon::Sliders, "Settings", |s, _| s.open(Page::Settings)).size(56.0, 56.0))
        .child(city)
        .child(map)
}

/// Panels are the page's own colour, a little lighter.
fn raised(foot: Rgb) -> Rgb {
    foot.mix(WHITE, 0.1)
}

/// The dimmed page and the city list over it.
pub fn cities(s: &State, cx: &Cx<State>, foot: Rgb) -> Vec<El> {
    if !s.cities_open {
        return Vec::new();
    }
    let [top, _, bottom, _] = cx.safe_area();
    let veil = el()
        .key("veil")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgb(0x060A18).alpha(0.5))
        .label("Close the city list")
        .on_press(|s: &mut State| s.close_cities());
    let typing = !s.search.text.text.trim().is_empty();
    let list = if typing { found(s) } else { saved(s) };
    let sheet = col()
        .key("cities")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .max_h(cx.window_size().1 - top - 24.0)
        .radius(28.0)
        .fill(raised(foot).into())
        .px(20.0)
        .pt(20.0)
        .pb(bottom.max(cx.keyboard_inset()) + 14.0)
        .gap(10.0)
        .transition(Transition::move_edge(Edge::Bottom))
        // Takes the taps that would otherwise fall through to the veil.
        .on_press(|_: &mut State| {})
        .child(
            field(&s.search.text, "Find a city", |s| &mut s.search.text)
                .on_submit(|s: &mut State, _: &mut Tx| s.search_now()),
        )
        .child(col().key("list").w_full().shrink().min_h(0.0).scroll(ScrollSpec::default()).child(list));
    vec![veil, sheet]
}

/// A text box on a dark panel.
pub fn field(edit: &TextEdit, hint: &str, lens: impl Fn(&mut State) -> &mut TextEdit + 'static) -> El {
    text_input(edit, super::parts::style(super::parts::family::PRINT, 16.0, 400.0))
        .key("field")
        .label(hint)
        .placeholder(hint, WHITE.alpha(0.7))
        .color(WHITE.into())
        .w_full()
        .h(50.0)
        .px(16.0)
        .py(14.0)
        .radius(16.0)
        .fill(WHITE.alpha(0.12))
        .on_edit(lens)
}

/// A button that asks the phone where it is, with what came of it.
pub fn locate_button(s: &State) -> El {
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
        .on_press(|s: &mut State| s.locate())
        .child(Icon::Pin.draw(22.0, WHITE))
        .child(print(words, 16.0, 600.0, WHITE).wrap().grow(1.0).shrink())
}

fn saved(s: &State) -> El {
    let rows = s.settings.places.iter().enumerate().map(|(i, place)| {
        let conditions = s.conditions(place);
        let line = conditions.as_ref().map_or_else(|| place.area.clone(), |_| glance(s, place));
        let temp = conditions.map_or(String::new(), |(now, _)| s.units().temp(now.temp));
        let name = row()
            .gap(6.0)
            .items_center()
            .child(print(&place.name, 18.0, 800.0, WHITE).shrink().truncate())
            .children(place.here.then(|| Icon::Pin.draw(16.0, WHITE)));
        let mut item = row()
            .key(format!("place{i}"))
            .w_full()
            .min_h(60.0)
            .gap(12.0)
            .items_center()
            .role("button")
            .label(place.name.clone())
            .on_press(move |s: &mut State| s.show_place(i))
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .child(name)
                    .child(print(line, 14.5, 400.0, WHITE.alpha(0.8)).wrap().w_full()),
            )
            .child(print(temp, 30.0, 600.0, WHITE));
        if s.settings.places.len() > 1 {
            item = item.child(
                el().size(44.0, 44.0)
                    .center()
                    .role("button")
                    .label(format!("Remove {}", place.name))
                    .on_press(move |s: &mut State| s.remove_place(i))
                    .child(Icon::Close.draw(18.0, WHITE.alpha(0.6))),
            );
        }
        item
    });
    let follows = s.settings.places.iter().any(|p| p.here);
    col().w_full().gap(4.0).children(rows).children((!follows).then(|| locate_button(s)))
}

/// Barry's few words about a city in the list. The same city keeps the same words for an hour.
fn glance(s: &State, place: &Place) -> String {
    let Some(forecast) = s.forecast_for(place) else { return String::new() };
    // No jokes about a place with a severe warning.
    if let Some(alert) = forecast.alerts.iter().find(|a| a.severe) {
        return alert.title.clone();
    }
    let briefing = barry::Briefing::new(forecast, place, s.units(), s.now);
    let seed = place.key().bytes().fold(s.now as u64 / 3600, |a, b| a.wrapping_mul(31).wrapping_add(u64::from(b)));
    let (head, _) = barry::hero(briefing.scene, s.level(), briefing.facts(), &[], &mut Random(seed));
    head.join(" ")
}

/// Search results, for the city list and the first-run page.
pub fn found(s: &State) -> El {
    let search = &s.search;
    let note = |words: &str| el().h(52.0).items_center().child(print(words, 16.0, 400.0, WHITE.alpha(0.8)));
    if search.is_waiting() && search.results.is_empty() {
        return note("Searching");
    } else if search.failed {
        return note("The search could not be reached. Are you online?");
    } else if search.results.is_empty() {
        return note(if search.text.text.trim().chars().count() < 2 { "Keep typing" } else { "No such place" });
    }
    let rows = search.results.iter().enumerate().map(|(i, place)| {
        col()
            .key(format!("found{i}"))
            .w_full()
            .min_h(56.0)
            .justify_center()
            .role("button")
            .on_press(move |s: &mut State| {
                if let Some(place) = s.search.results.get(i).cloned() {
                    s.search = Default::default();
                    s.add_place(place);
                }
            })
            .child(print(&place.name, 17.0, 700.0, WHITE).w_full().truncate())
            .child(print(&place.area, 14.0, 400.0, WHITE.alpha(0.75)).w_full().truncate())
    });
    col().w_full().children(rows)
}
