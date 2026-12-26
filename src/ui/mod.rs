pub mod app;
mod bar;
mod brush;
mod demo;
mod design;
mod desk;
mod face;
mod failures;
mod hand;
mod map;
mod offscreen;
mod onboarding;
pub mod palette;
mod parts;
mod settings;
mod shader;
mod sky;
mod theme;
mod tide;
mod what_is_shown;
pub mod widget;
mod widget_page;

use crate::appearance;
use crate::store::Settings;
use crate::units::UnixSeconds;
use app::{Page, State};
use rune::{App, AppSpec, Cx, El, el};

mod fonts {
    pub const ARCHIVO: &[u8] = include_bytes!("../../assets/fonts/Archivo.ttf");
    pub const COUSINE: &[u8] = include_bytes!("../../assets/fonts/Cousine-Bold.ttf");
    pub const INTER: &[u8] = include_bytes!("../../assets/fonts/Inter.ttf");
}

const FONTS: &[&[u8]] = &[
    fonts::ARCHIVO,
    include_bytes!("../../assets/fonts/Yellowtail.ttf"),
    include_bytes!("../../assets/fonts/NothingYouCouldDo.ttf"),
    include_bytes!("../../assets/fonts/JustMeAgainDownHere.ttf"),
    include_bytes!("../../assets/fonts/GloriaHallelujah.ttf"),
    include_bytes!("../../assets/fonts/ProtestRevolution.ttf"),
    include_bytes!("../../assets/fonts/Bedstead.otf"),
    include_bytes!("../../assets/fonts/BedsteadCondensed.otf"),
    include_bytes!("../../assets/fonts/BedsteadUltraCondensed.otf"),
    include_bytes!("../../assets/fonts/Jersey10.ttf"),
    include_bytes!("../../assets/fonts/GoogleSansFlex.ttf"),
    fonts::INTER,
    fonts::COUSINE,
    include_bytes!("../../assets/fonts/Newsreader.ttf"),
    include_bytes!("../../assets/fonts/NewsreaderDisplay.ttf"),
    include_bytes!("../../assets/fonts/LibreFranklin.ttf"),
    include_bytes!("../../assets/fonts/LeagueGothic.ttf"),
    include_bytes!("../../assets/fonts/Spectral-Medium.ttf"),
    include_bytes!("../../assets/fonts/Spectral-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/Spectral-MediumItalic.ttf"),
];

const ENOUGH_FRAMES_FOR_A_DRIFTING_SKY: f32 = 40.0;

pub fn start() {
    let mut spec = AppSpec::without_init("weather not", (360.0, 800.0), view);
    spec.fonts = FONTS;
    spec.families = (parts::family::PRINT, "ui-monospace");
    spec.setup = Some(|s: &mut State, _| s.refresh(false));
    spec.poll = Some(State::before_every_frame);
    spec.on_key = Some(State::on_key);
    #[cfg(debug_assertions)]
    {
        spec.scenes = &demo::SCENES;
    }
    let app = App::new(spec);
    let handle = app.handle();
    let for_the_widgets = handle.clone();
    widget::on_placed(move |placed| for_the_widgets.update(move |s: &mut State, _| s.widgets = placed));
    let for_the_colours = handle.clone();
    appearance::on_change(move |new| for_the_colours.update(move |s: &mut State, _| s.appearance = new));
    app.init(move || State::new(Some(handle), Settings::load()))
        .on_visibility(State::on_visible)
        .on_network_change(State::on_network)
        .on_open_url(State::on_link)
        .ambient_fps(ENOUGH_FRAMES_FOR_A_DRIFTING_SKY)
        .run();
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let root = el().w_full().h_full();
    if let Some(step) = s.step {
        return root.child(onboarding::view(s, cx, step));
    }
    let only_the_top_takes_touches =
        |layer: El, is_covered: bool| if is_covered || s.cities_open { layer.inert() } else { layer };
    let map_moves_too_much_to_draw_home_as_well = s.pages.last() == Some(&Page::Map);
    let home = (s.design().home)(s, cx, &s.home(), !s.pages.is_empty()).hidden(map_moves_too_much_to_draw_home_as_well);
    let mut root = root.child(only_the_top_takes_touches(home, !s.pages.is_empty()));
    for (i, page) in s.pages.iter().enumerate() {
        let layer = match page {
            Page::Map => map::view(s),
            Page::Day(start) => day(s, cx, *start),
            Page::Settings => settings::view(s, cx),
            Page::Designs => settings::designs(s, cx),
            Page::WhatIsShown(place) => what_is_shown::page(s, cx, *place),
            Page::Units => settings::each_unit(s, cx),
            Page::Lines => settings::all_lines(s, cx),
            Page::Preview(scene, index) => settings::preview(s, cx, *scene, *index),
            Page::Alerts => settings::alerts(s, cx),
            Page::About => settings::about(s, cx),
            Page::Widget(id) => widget_page::view(s, cx, *id),
        };
        root = root.child(only_the_top_takes_touches(layer, i + 1 < s.pages.len()));
    }
    let cities = bar::cities(s, cx);
    let bar = || (s.design().bar)(s, cx);
    if s.theme(cx).navigation_bar_on_every_main_page.is_some() {
        let is_a_main_page = matches!(s.pages.last(), None | Some(Page::Map));
        root.children(cities).children(is_a_main_page.then(bar))
    } else {
        root.children(s.pages.is_empty().then(|| only_the_top_takes_touches(bar(), false))).children(cities)
    }
}

fn day(s: &State, cx: &Cx<State>, start: UnixSeconds) -> El {
    let Some(report) = s.report().filter(|report| !report.days.is_empty()) else { return el() };
    let today_once_that_day_has_passed = 0;
    let index = report.days.iter().position(|day| day.start == start).unwrap_or(today_once_that_day_has_passed);
    (s.design().day)(s, cx, &report, index)
}

#[cfg(test)]
mod tests;
