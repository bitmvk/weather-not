mod hole;
mod hours;
mod look;
mod map;
mod outline;
mod pages;
mod paper;
mod scene;
mod sheets;
mod tables;
mod widget;

use super::sight::Sight;
use super::{Design, PageWithASky};
use crate::ui::app::State;
use crate::ui::parts::{Icon, family};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, Roundness, Theme, Titles, WholeColours};
use look::{Inks, MARGIN};
use pages::Scenery;

pub const DESIGN: Design = Design {
    id: "shadow-box",
    name: "Shadow box",
    about: "Cut paper with a lamp behind it.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    example_of_the_hours: pages::example_of_the_hours,
    widget: widget::view,
    step: |_, _, _| false,
    small_picture_by_day_and_by_night: [
        include_bytes!("../../../../assets/designs/shadow-box.webp"),
        include_bytes!("../../../../assets/designs/shadow-box-dark.webp"),
    ],
    map_by_day_and_by_night: [&map::LIGHT, &map::DARK],
    is_dark_behind_the_clock,
    is_handwritten: false,
};

#[derive(Default)]
pub struct Own {
    home: Scenery,
    day: Scenery,
}

fn is_dark_behind_the_clock(s: &State, page: PageWithASky) -> bool {
    let Own { home, day } = &s.designs.shadow_box;
    let shown = match page {
        PageWithASky::Home => home.show(s, s.weather_in_sight().sight()),
        PageWithASky::Day(forecast, of_the_page) => day.show(s, Sight::of_day(forecast, of_the_page)),
    };
    shown.colours.on_the_scene.are_light()
}

fn theme(s: &State) -> Theme {
    const LETTERS_AND_WEIGHT_OF_A_TITLE: (f32, f32) = (24.0, 400.0);
    let colours = s.designs.shadow_box.home.show(s, s.weather_in_sight().sight()).colours;
    let switch_that_is_off = colours.card.mix(colours.on_the_card.ink, 0.05);
    let inks = Inks::on(&[colours.front, colours.card, switch_that_is_off], colours.tint);
    Theme {
        page: colours.front,
        bar_and_cities: colours.front,
        panel_over_the_map: colours.card,
        ink: inks.ink,
        picked: inks.ink,
        ink_on_picked: colours.card,
        font: family::NEWS,
        titles: Titles {
            font: family::NEWS,
            times_the_size: 1.0,
            of_a_page: LETTERS_AND_WEIGHT_OF_A_TITLE,
            of_a_section: LETTERS_AND_WEIGHT_OF_A_TITLE,
            are_quiet_over_a_section: false,
        },
        roundness: Roundness::Times(0.12),
        group: None,
        choices_in_a_row: ChoicesInARow::InATrough { corner_of_a_choice: Some(2.0) },
        button: Button { height: 52.0, corner: 2.0, letters: 18.0, weight: 500.0 },
        corner_of_a_panel: 2.0,
        least_for_a_finger: 48.0,
        least_letters: 0.0,
        times_the_letters: AS_DESIGNED,
        margin: MARGIN,
        arrow_back: Icon::Back,
        navigation_bar_on_every_main_page: None,
        brush: None,
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: inks.quiet,
            box_ground: colours.card,
            edge: inks.quiet,
            layer_that_is_on: colours.card,
            ink_on_a_layer: colours.on_the_card.ink,
            control_that_is_on: inks.ink,
            track: colours.card.mix(inks.ink, 0.14),
        }),
    }
}
