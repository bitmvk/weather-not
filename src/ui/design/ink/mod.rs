mod chart;
mod hours;
mod look;
mod map;
mod pages;
mod street;
mod tables;
mod widget;

use super::{Design, as_dark_as_the_page};
use crate::ui::app::State;
use crate::ui::parts::{Icon, family};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, Roundness, Theme, Titles, WholeColours};
use look::{CALM_BRUSH, Colours};
use pages::Scenery;

pub const DESIGN: Design = Design {
    id: "ink",
    name: "Ink",
    about: "One street, drawn in black. Wet, usually.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    example_of_the_hours: pages::example_of_the_hours,
    widget: widget::view,
    step: |_, _, _| false,
    small_picture_by_day_and_by_night: [
        include_bytes!("../../../../assets/designs/ink.webp"),
        include_bytes!("../../../../assets/designs/ink-dark.webp"),
    ],
    map_by_day_and_by_night: [&map::LIGHT, &map::DARK],
    is_dark_behind_the_clock: as_dark_as_the_page,
    is_handwritten: false,
};

#[derive(Default)]
pub struct Own {
    home: Scenery,
    day: Scenery,
}

fn theme(s: &State) -> Theme {
    const LETTERS_AND_WEIGHT_OF_A_TITLE: (f32, f32) = (30.0, 400.0);
    let Colours { page, brushed, quiet, ground_of_a_box, .. } = Colours::on_screen(s);
    Theme {
        page,
        bar_and_cities: page,
        panel_over_the_map: page,
        ink: brushed,
        picked: brushed,
        ink_on_picked: page,
        font: family::BOOK,
        titles: Titles {
            font: family::POSTER,
            times_the_size: 1.0,
            of_a_page: LETTERS_AND_WEIGHT_OF_A_TITLE,
            of_a_section: LETTERS_AND_WEIGHT_OF_A_TITLE,
            are_quiet_over_a_section: false,
        },
        roundness: Roundness::Times(0.0),
        group: None,
        choices_in_a_row: ChoicesInARow::InATrough { corner_of_a_choice: Some(0.0) },
        button: Button { height: 52.0, corner: 0.0, letters: 18.0, weight: 600.0 },
        corner_of_a_panel: 0.0,
        least_for_a_finger: 48.0,
        least_letters: 0.0,
        times_the_letters: AS_DESIGNED,
        margin: 16.0,
        arrow_back: Icon::Back,
        navigation_bar_on_every_main_page: None,
        brush: Some(CALM_BRUSH),
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: quiet,
            box_ground: ground_of_a_box,
            edge: quiet,
            layer_that_is_on: ground_of_a_box,
            ink_on_a_layer: brushed,
            control_that_is_on: brushed,
            track: ground_of_a_box,
        }),
    }
}
