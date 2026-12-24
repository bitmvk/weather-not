//! The settings of one widget, under a drawing of it.

use super::app::State;
use super::desk::Desk;
use super::palette::rgb;
use super::parts::{chip, choice, note, page};
use super::settings::section;
use super::widget::{Choice, Kind, Placed, Spot, Widget};
use super::widget_face;
use crate::barry::{Briefing, Level, Random};
use rune::{Cx, El, col, el, row};
use std::f32::consts::PI;

pub fn view(s: &State, cx: &Cx<State>, id: i32) -> El {
    let chosen = s.settings.widget(id);
    let kinds = Kind::ALL.map(|kind| {
        choice(kind.name(), kind.about(), chosen.kind == kind, move |s, _| s.set_widget(id, |c| c.kind = kind))
    });
    let mut places =
        vec![choice("As in the app", "Changes with the city you pick there.", chosen.spot == Spot::App, {
            move |s, _| s.set_widget(id, |c| c.spot = Spot::App)
        })];
    places.extend(s.settings.places.iter().map(|place| {
        let about = if place.here { "Where you are, as of the last time the app was open." } else { &place.area };
        let spot = Spot::of(place);
        choice(&place.name, about, chosen.spot.is(place), move |s, _| {
            s.set_widget(id, |c| c.spot = spot.clone());
        })
    }));
    let same = chip("As in the app", chosen.level.is_none(), move |s, _| s.set_widget(id, |c| c.level = None));
    let levels = Level::ALL.map(|level| {
        chip(level.name(), chosen.level == Some(level), move |s, _| s.set_widget(id, |c| c.level = Some(level)))
    });
    let behind = [("The sky", false), ("Your wallpaper", true)].map(|(words, see_through)| {
        chip(words, chosen.see_through == see_through, move |s, _| {
            s.set_widget(id, |c| c.see_through = see_through);
        })
    });
    let chips = |chips: Vec<El>| row().w_full().flex_wrap().gaps(8.0, 8.0).children(chips);
    let content = col()
        .gap(30.0)
        .child(preview(s, cx, id, chosen))
        .child(section("What it shows").children(kinds))
        .child(section("Which city").children(places))
        .child(
            section("How rude is Barry?")
                .child(note("Other people can see your home screen."))
                .child(chips(std::iter::once(same).chain(levels).collect())),
        )
        .child(section("Behind it").child(chips(behind.into())));
    page(cx, "Widget", "widget", content)
}

/// The widget as it will look, with words Barry made up for here.
fn preview(s: &State, cx: &Cx<State>, id: i32, choice: Choice) -> El {
    let room = cx.window_size().0 - 40.0;
    let placed = s.widgets.iter().find(|widget| widget.id == id).map_or([360.0, 180.0], |widget| widget.size);
    let size = [placed[0].min(room), placed[1]];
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
    stand.child(widget_face::view(&widget, size).inert())
}

/// The part of the settings page that lists the widgets.
pub fn list(s: &State) -> El {
    let part = section("Widgets");
    if s.widgets.is_empty() {
        return part
            .child(note("None yet. Hold an empty spot on your home screen, tap Widgets and look for weather not."));
    }
    let rows = s.widgets.iter().map(|&Placed { id, .. }| {
        let chosen = s.settings.widget(id);
        let city = chosen.spot.find(&s.settings).map_or("", |place| &place.name);
        super::settings::link(&format!("{}, {city}", chosen.kind.name()), move |s, _| s.open_widget(id))
    });
    part.children(rows)
}
