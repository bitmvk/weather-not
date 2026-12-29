mod ad;
mod bubble;
mod colours;
mod day;
mod home;
mod map;
mod marks;
mod sheet;
pub mod strip;
mod widget;
mod widget_graph;
mod widget_ribbon;

use super::{Design, PageWithASky, Seconds, as_dark_as_the_page};
use crate::barry::Scene;
use crate::ui::app::State;
use crate::ui::bar;
use crate::ui::palette::{Paper, WHITE, rgb};
use crate::ui::parts::{Icon, family};
use crate::ui::sky::Look;
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, LARGE_AND_HEAVY, Roundness, Theme, Titles};
use marks::Marks;
use rune::Tx;
use std::time::Duration;

const SIDE: f32 = 24.0;

pub const DESIGN: Design = Design {
    id: "classic",
    name: "Classic",
    about: "Barry's handwriting on a living sky.",
    theme,
    home: home::view,
    bar: bar::bar,
    day: day::view,
    example_of_the_hours: home::example_of_the_hours,
    widget: |widget, size, _| widget::view(widget, size),
    step: blend_the_card_without_building_the_page,
    small_picture_by_day_and_by_night: [
        include_bytes!("../../../../assets/designs/classic.webp"),
        include_bytes!("../../../../assets/designs/classic-dark.webp"),
    ],
    map_by_day_and_by_night: [&map::LIGHT, &map::DARK],
    is_dark_behind_the_clock,
    is_handwritten: true,
};

fn theme(s: &State) -> Theme {
    let paper = Paper::of(&s.appearance_on_screen());
    let foot = s.weather_in_sight().sky().mood.foot(paper);
    let ink = paper.ink();
    let (page, bar_and_cities, panel_over_the_map) = match paper {
        Paper::Light => (rgb(0xF3F7FA), foot.mix(WHITE, 0.6), WHITE),
        Paper::Dark => (rgb(0x1B2738), foot.mix(WHITE, 0.1), rgb(0x2B3C55)),
    };
    Theme {
        page,
        bar_and_cities,
        panel_over_the_map,
        ink,
        picked: ink,
        ink_on_picked: page,
        font: family::PRINT,
        titles: Titles {
            font: family::PRINT,
            times_the_size: 1.0,
            of_a_page: LARGE_AND_HEAVY,
            of_a_section: LARGE_AND_HEAVY,
            are_quiet_over_a_section: false,
        },
        roundness: Roundness::Times(1.0),
        group: None,
        choices_in_a_row: ChoicesInARow::InATrough { corner_of_a_choice: None },
        button: Button { height: 54.0, corner: 27.0, letters: 17.0, weight: 700.0 },
        corner_of_a_panel: 14.0,
        least_for_a_finger: 0.0,
        least_letters: 0.0,
        times_the_letters: AS_DESIGNED,
        margin: 20.0,
        arrow_back: Icon::Back,
        navigation_bar_on_every_main_page: None,
        brush: None,
        colours_instead_of_shades: None,
    }
}

fn is_dark_behind_the_clock(s: &State, page: PageWithASky) -> bool {
    let weather = s.weather_in_sight();
    let paper = Paper::of(&s.appearance_on_screen());
    match page {
        PageWithASky::Home if weather.is_unknown() => sky_without_weather(paper).is_dark(),
        PageWithASky::Home => weather.sky().over(paper).is_dark(),
        PageWithASky::Day(..) => as_dark_as_the_page(s, page),
    }
}

fn sky_without_weather(paper: Paper) -> Look {
    Look::sample(match paper {
        Paper::Light => Scene::Sunny,
        Paper::Dark => Scene::Night,
    })
    .over(paper)
}

#[derive(Default)]
pub struct Own {
    pub marks: Marks,
}

fn blend_the_card_without_building_the_page(s: &mut State, clock: Seconds, tx: &mut Tx) -> bool {
    if s.designs.classic.marks.blend.get_mut().step(clock) {
        s.designs.classic.marks.show_card();
        tx.wake_after(Duration::ZERO);
    }
    false
}

fn with_a_hyphen_as_a_large_minus_leaves_a_hole(temperature: &str) -> String {
    temperature.replace('−', "-")
}
