//! The settings of one widget, under a drawing of it.

use super::app::State;
use super::bar;
use super::desk::Desk;
use super::palette::rgb;
use super::widget::{Choice, Kind, Spot, Widget};
use crate::barry::{Briefing, Level, Random};
use rune::{Cx, El, Tx, col, el, row};
use std::f32::consts::PI;

pub fn view(s: &State, cx: &Cx<State>, id: i32) -> El {
    let t = s.theme();
    let chosen = s.settings.widget(&s.placed(id));
    let kinds = Kind::ALL.map(|kind| {
        t.choice(kind.name(), kind.about(), chosen.kind() == kind, move |s, _| {
            s.set_widget(id, |c| c.kind = Some(kind));
        })
    });
    let same = t.chip("As in the app", chosen.level.is_none(), move |s, _| s.set_widget(id, |c| c.level = None));
    let levels = Level::ALL.map(|level| {
        t.chip(level.name(), chosen.level == Some(level), move |s, _| s.set_widget(id, |c| c.level = Some(level)))
    });
    let behind = [("The sky", false), ("Your wallpaper", true)].map(|(words, see_through)| {
        t.chip(words, chosen.see_through == see_through, move |s, _| {
            s.set_widget(id, |c| c.see_through = see_through);
        })
    });
    let chips = |chips: Vec<El>| row().w_full().flex_wrap().gaps(8.0, 8.0).children(chips);
    let content = col()
        .gap(30.0)
        .child(preview(s, cx, id, chosen.clone()))
        .child(t.section("What it shows").children(kinds))
        .child(cities(s, id, &chosen.spot))
        .child(
            t.section("How rude is Barry?")
                .child(t.note("Other people can see your home screen."))
                .child(chips(std::iter::once(same).chain(levels).collect())),
        )
        .child(t.section("Behind it").child(chips(behind.into())));
    t.page(cx, "Widget", "widget", content)
}

/// Which city it is about: the app's, or one that is searched for and then stays.
fn cities(s: &State, id: i32, chosen: &Spot) -> El {
    let t = s.theme();
    let part = t
        .section("Which city")
        .child(t.note("A city you pick stays on this widget, whatever you do in the app."))
        .child(
            t.field(&s.search.text, "Find a city", |s| &mut s.search.text)
                .on_submit(|s: &mut State, _: &mut Tx| s.search_now()),
        );
    if !s.search.text.text.trim().is_empty() {
        return part.child(bar::found(s, move |s, place| s.set_widget_spot(id, Spot::of(&place))).key("found"));
    }
    let app = t.choice("As in the app", "Changes with the city you pick there.", *chosen == Spot::App, move |s, _| {
        s.set_widget_spot(id, Spot::App);
    });
    // One that the app does not have comes after those that it has.
    let own = chosen.city().filter(|_| !s.settings.places.iter().any(|place| chosen.is(place)));
    let cities = s.settings.places.iter().chain(own).map(|place| {
        let about = if place.here { "Where you are, as of the last time the app was open." } else { &place.area };
        let spot = Spot::of(place);
        t.choice(&place.name, about, chosen.is(place), move |s, _| s.set_widget_spot(id, spot.clone()))
    });
    part.child(col().key("cities").w_full().gap(8.0).child(app).children(cities))
}

/// The widget as it will look, with words Barry made up for here.
fn preview(s: &State, cx: &Cx<State>, id: i32, choice: Choice) -> El {
    let room = cx.window_size().0 - 40.0;
    let [width, height] = s.placed(id).size;
    let size = [width.min(room), height];
    let see_through = choice.see_through;
    let place = choice.spot.find(&s.settings).cloned();
    let forecast = place.as_ref().and_then(|place| s.forecast_for(place)).map(|f| (**f).clone());
    let level = choice.level.unwrap_or(s.level());
    // The same words for as long as the page is open.
    let mut desk = Desk { hand: id.unsigned_abs() as usize, random: Random(7), ..Desk::default() };
    let known = place.as_ref().zip(forecast.as_ref());
    desk.briefing = known.map(|(place, f)| Briefing::new(f, place, s.units(), s.now));
    desk.write(level, s.error.as_ref());
    let widget = Widget { settings: s.settings.clone(), choice, now: s.now, place, forecast, desk, on_light: false };
    let mut stand = el().w_full().center().py(18.0).radius(24.0);
    if see_through {
        // For want of the real wallpaper.
        stand = stand.linear_gradient(PI * 0.75, [(0.0, rgb(0x2F6C73).into()), (1.0, rgb(0x6B3F63).into())]);
    }
    stand.child((s.design().widget)(&widget, size).inert())
}

/// The part of the settings page that lists the widgets.
pub fn list(s: &State) -> El {
    let t = s.theme();
    let part = t.section("Widgets");
    if s.widgets.is_empty() {
        return part
            .child(t.note("None yet. Hold an empty spot on your home screen, tap Widgets and look for weather not."));
    }
    let rows = s.widgets.iter().map(|placed| {
        let (id, chosen) = (placed.id, s.settings.widget(placed));
        let city = chosen.spot.find(&s.settings).map_or("", |place| &place.name);
        t.link(&format!("{}, {city}", chosen.kind().name()), move |s, _| s.open_widget(id))
    });
    part.children(rows)
}
