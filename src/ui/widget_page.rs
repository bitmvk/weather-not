use super::app::State;
use super::bar;
use super::desk::Desk;
use super::palette::{Rgb, rgb};
use super::theme::Theme;
use super::widget::{Choice, Kind, Phone, Spot, Widget};
use crate::barry::{Briefing, Level, SplitMix64};
use crate::shown::Fact;
use rune::{Cx, El, col, el, row};
use std::f32::consts::PI;

const COLOURS_THAT_STAND_IN_FOR_THE_WALLPAPER: [Rgb; 2] = [rgb(0x2F6C73), rgb(0x6B3F63)];

pub fn view(s: &State, cx: &Cx<State>, id: i32) -> El {
    let t = s.theme(cx);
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
    let content = col()
        .gap(30.0)
        .child(preview(s, cx, id, chosen.clone()))
        .child(t.section("What it shows").children(t.options(kinds)))
        .children(facts(&t, id, &chosen))
        .child(cities(s, &t, id, &chosen.spot))
        .child(
            t.section("How rude is Barry?")
                .child(t.note("Other people can see your home screen."))
                .child(chips(std::iter::once(same).chain(levels))),
        )
        .child(t.section("Behind it").child(chips(behind)));
    t.page(cx, "Widget", "widget", content)
}

fn chips(chips: impl IntoIterator<Item = El>) -> El {
    row().w_full().flex_wrap().gaps(8.0, 8.0).children(chips)
}

fn facts(t: &Theme, id: i32, choice: &Choice) -> Option<El> {
    let kind = choice.kind();
    let title = match kind {
        Kind::Forecast | Kind::Hours => "Under each hour",
        Kind::Week => "Under each day",
        Kind::Small => "Beside the temperature",
        Kind::Barry | Kind::Graph => return None,
    };
    let chip = |words: &str, fact: Option<Fact>| {
        t.chip(words, choice.fact() == fact, move |s, _| s.set_widget(id, |c| c.fact = fact))
    };
    let usual = chip("The usual", None);
    let facts = kind.facts_to_choose_from().iter().map(|&fact| chip(fact.name(), Some(fact)));
    Some(t.section(title).child(chips(std::iter::once(usual).chain(facts))))
}

fn cities(s: &State, t: &Theme, id: i32, chosen: &Spot) -> El {
    let part = t
        .section("Which city")
        .child(t.note("A city you pick stays on this widget, whatever you do in the app."))
        .child(bar::search_field(s, t));
    if s.search.is_typing() {
        return part.child(bar::found(s, t, move |s, place| s.set_widget_spot(id, Spot::of(&place))).key("found"));
    }
    let app = t.choice("As in the app", "Changes with the city you pick there.", *chosen == Spot::App, move |s, _| {
        s.set_widget_spot(id, Spot::App);
    });
    let city_the_app_does_not_have = chosen.city().filter(|_| !s.settings.places.iter().any(|place| chosen.is(place)));
    let cities = s.settings.places.iter().chain(city_the_app_does_not_have).map(|place| {
        let about =
            if place.follows_the_phone { "Where you are, as of the last time the app was open." } else { &place.area };
        let spot = Spot::of(place);
        t.choice(&place.name, about, chosen.is(place), move |s, _| s.set_widget_spot(id, spot.clone()))
    });
    part.child(col().key("cities").w_full().gap(8.0).children(t.options(std::iter::once(app).chain(cities))))
}

fn preview(s: &State, cx: &Cx<State>, id: i32, choice: Choice) -> El {
    let room = cx.window_size().0 - 2.0 * s.theme(cx).margin;
    let [width, height] = s.placed(id).size_in_points;
    let size = [width.min(room), height];
    let mut stand = el().w_full().center().py(18.0).radius(24.0);
    if choice.see_through {
        let [from, to] = COLOURS_THAT_STAND_IN_FOR_THE_WALLPAPER;
        stand = stand.linear_gradient(PI * 0.75, [(0.0, from.into()), (1.0, to.into())]);
    }
    let widget = widget_as_it_will_look(s, id, choice);
    stand.child((widget.design.widget)(&widget, size, cx.env().scale).inert())
}

fn widget_as_it_will_look(s: &State, id: i32, choice: Choice) -> Widget {
    let place = s.settings.place_of(&choice.spot).cloned();
    let forecast = place.as_ref().and_then(|place| s.forecast_for(place)).cloned();
    let error = place.as_ref().and_then(|place| s.failures.of(place, s.settings.source));
    let always_the_same_words = SplitMix64(7);
    let mut desk = Desk { hand: id.unsigned_abs() as usize, random: always_the_same_words, ..Desk::default() };
    let known = place.as_ref().zip(forecast.as_deref());
    desk.briefing = known.map(|(place, f)| Briefing::new(f, place, s.units(), s.now));
    desk.write(choice.level.unwrap_or(s.level()), error);
    Widget {
        design: s.design(),
        always_print: s.settings.always_print,
        units: s.units(),
        choice,
        now: s.now,
        place,
        forecast,
        desk,
        phone: Phone {
            has_a_light_wallpaper: false,
            corner_of_widgets_from_android_12_on: None,
            appearance: s.appearance_of_the_phone,
        },
    }
}

pub fn list(s: &State, t: &Theme) -> El {
    let part = t.section("Widgets");
    if s.widgets.is_empty() {
        return part
            .child(t.note("None yet. Hold an empty spot on your home screen, tap Widgets and look for weather not."));
    }
    let rows = s.widgets.iter().map(|placed| {
        let (id, chosen) = (placed.id, s.settings.widget(placed));
        let city = s.settings.place_of(&chosen.spot).map_or("", |place| &place.name);
        t.link(&format!("{}, {city}", chosen.kind().name()), move |s, _| s.open_widget(id))
    });
    part.children(t.options(rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Error;
    use crate::place::Place;
    use crate::ui::demo;

    #[test]
    fn a_preview_only_tells_of_the_failure_of_its_own_city() {
        let mut state = State::new(None, crate::store::Settings::default());
        demo::SCENES.iter().find(|(name, _)| *name == "widget").unwrap().1(&mut state);
        let (app_place, source) = (state.place().unwrap().clone(), state.settings.source);
        let far = Place { name: "Far".into(), lat: 10.0, ..app_place.clone() };
        let of_far = Choice { spot: Spot::City(far.clone()), level: Some(Level::OffAir), ..Choice::default() };
        let words = |state: &State| widget_as_it_will_look(state, 4, of_far.clone()).desk.script;
        let while_loading = words(&state);
        state.failures.note(&app_place, source, Error::NotCovered);
        assert_eq!(words(&state), while_loading, "that was another city");
        state.failures.note(&far, source, Error::NotCovered);
        assert_ne!(words(&state), while_loading);
    }

    #[test]
    fn a_preview_shares_the_forecast_of_the_app() {
        let mut state = State::new(None, crate::store::Settings::default());
        demo::SCENES.iter().find(|(name, _)| *name == "widget").unwrap().1(&mut state);
        let widget = widget_as_it_will_look(&state, 4, Choice::default());
        assert!(std::rc::Rc::ptr_eq(widget.forecast.as_ref().unwrap(), state.forecast().unwrap()));
    }
}
