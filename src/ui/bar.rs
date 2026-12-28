use super::app::{Found, Locating, State};
use super::design::bar_across_the_bottom;
use super::palette::rgb;
use super::parts::{FeltPress, Icon};
use super::theme::Theme;
use crate::barry::{Briefing, SplitMix64};
use crate::place::Place;
use crate::weather::HOUR;
use rune::{Cx, Drag, Edge, El, Phase, ScrollSpec, Transition, Tx, col, el, row};

const HEIGHT: f32 = 56.0;
const FARTHEST_SWIPE_THAT_CHANGES_NOTHING: f32 = 48.0;

pub fn reach(safe_area_at_the_bottom: f32) -> f32 {
    safe_area_at_the_bottom.max(6.0) + 8.0 + HEIGHT
}

pub fn bar(s: &State, cx: &Cx<State>) -> El {
    let t = s.theme(cx).where_letters_cannot_wrap();
    let bottom = cx.safe_area()[2];
    let name = s.place().map_or("Choose a city", |p| p.name.as_str());
    let picture = |icon: Icon| el().w(56.0).press_scale(0.9).child(icon.draw(24.0, t.ink));
    let city = row()
        .gap(7.0)
        .press_scale(0.96)
        .child(t.title(name, 19.0, 800.0, t.ink).shrink().truncate())
        .child(Icon::Down.draw(18.0, t.ink));
    bar_across_the_bottom([picture(Icon::Sliders), city, picture(Icon::Globe)], name)
        .pin(Some(14.0), None, Some(14.0), Some(reach(bottom) - HEIGHT))
        .h(HEIGHT)
        .radius(t.corner(28.0))
        .fill(t.bar_and_cities.into())
        .shadow(6.0, 24.0, rgb(0).alpha(0.28))
}

impl State {
    pub fn swipe_to_another_city(&mut self, drag: &mut Drag, tx: &mut Tx) {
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
    let t = &s.theme(cx);
    let [top, _, bottom, _] = cx.safe_area();
    let veil = el()
        .key("veil")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgb(0x060A18).alpha(0.5))
        .label("Close the city list")
        .tap(|s, _| s.close_cities());
    let list = if s.search.is_typing() { found(s, t, State::add_place) } else { saved(s, t) };
    let past_the_page = t.most_it_reaches_in(t.surface_of_the_cities());
    let sheet = col()
        .key("cities")
        .pin(Some(-past_the_page), None, Some(-past_the_page), Some(-past_the_page))
        .max_h(cx.window_size().1 - top - 24.0)
        .radius(t.corner(28.0));
    let sheet = t
        .painted(sheet, "cities", t.surface_of_the_cities())
        .px(20.0 + past_the_page)
        .pt(20.0)
        .pb((bottom + t.navigation_bar_on_every_main_page.unwrap_or(0.0)).max(cx.keyboard_inset())
            + 14.0
            + past_the_page)
        .gap(10.0)
        .transition(Transition::move_edge(Edge::Bottom))
        .on_press(keep_taps_from_the_veil)
        .child(search_field(s, t))
        .child(col().key("list").w_full().shrink().min_h(0.0).scroll(ScrollSpec::default()).child(list));
    vec![veil, sheet]
}

pub fn locate_button(s: &State, t: &Theme) -> El {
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

fn saved(s: &State, t: &Theme) -> El {
    let rows = s.settings.places.iter().enumerate().map(|(i, place)| {
        let line = glance(s, i, place).unwrap_or_else(|| place.area.clone());
        let temp = s.forecast_for(place).map_or(String::new(), |forecast| s.units().temp(forecast.at(s.now).temp));
        let name = row()
            .gap(6.0)
            .items_center()
            .child(t.on_one_line_if_letters_are_small(t.title(&place.name, 18.0, 800.0, t.ink).shrink()))
            .children(place.follows_the_phone.then(|| Icon::Pin.draw(16.0, t.ink)));
        let temperature = t.print(temp, 30.0, 600.0, t.ink);
        let (under_the_name, at_the_side) = if t.has_letters_that_need_the_whole_width() {
            (Some(temperature), None)
        } else {
            (None, Some(temperature))
        };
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
                    .children(under_the_name)
                    .child(t.print(line, 14.5, 400.0, t.soft_ink(0.8)).wrap().w_full()),
            )
            .children(at_the_side);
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
    col().w_full().gap(4.0).children(rows).children((!follows).then(|| locate_button(s, t)))
}

fn glance(s: &State, index: usize, place: &Place) -> Option<String> {
    let forecast = s.forecast_for(place)?;
    if let Some(alert) = forecast.severe_warning() {
        return Some(alert.title.clone());
    }
    if index == s.settings.current {
        return Some(s.desk.script.head.join(" "));
    }
    let briefing = Briefing::new(forecast, place, s.units(), s.now);
    let hour = (s.now / HOUR) as u64;
    let same_all_hour =
        place.key().bytes().fold(hour, |seed, byte| seed.wrapping_mul(31).wrapping_add(u64::from(byte)));
    let mut random = SplitMix64(same_all_hour);
    Some(briefing.headline(s.level(), &[], &mut random).head.join(" "))
}

pub fn search_field(s: &State, t: &Theme) -> El {
    t.field(&s.search.text, "Find a city", |s| &mut s.search.text).on_submit(|s: &mut State, _: &mut Tx| s.search_now())
}

pub fn found(s: &State, t: &Theme, on_pick: impl Fn(&mut State, Place) + Copy + 'static) -> El {
    let note =
        |words: &str| col().min_h(52.0).justify_center().child(t.print(words, 16.0, 400.0, t.soft_ink(0.8)).wrap());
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
            .child(t.on_one_line_if_letters_are_small(t.print(&place.name, 17.0, 700.0, t.ink).w_full()))
            .child(t.on_one_line_if_letters_are_small(t.print(&place.area, 14.0, 400.0, t.soft_ink(0.75)).w_full()))
    });
    col().w_full().children(rows)
}

#[cfg(test)]
mod tests {
    use super::super::tests::open;

    #[test]
    fn the_city_list_gives_the_city_on_the_screen_the_line_of_its_home_screen() {
        let rt = open("cities");
        let line = rt.state.desk.script.head.join(" ");
        let words: Vec<String> = rt.elements().into_iter().filter_map(|e| e.text).collect();
        assert_eq!(words.iter().filter(|text| **text == line).count(), 1, "{line} is not once in {words:?}");
    }
}
