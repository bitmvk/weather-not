mod look;
mod pages;
mod widget;

use super::Design;
use super::grouped::LEAST_FOR_A_FINGER;
use crate::ui::app::State;
use crate::ui::parts::family;
use crate::ui::theme::{Button, ChoicesInARow, Roundness, Theme, Titles, WholeColours};
use look::{Colours, MARGIN, SUB_HEADER, TITLE_IN_THE_BAR};
use rune::Live;

pub const DESIGN: Design = Design {
    id: "one-ui",
    name: "One UI",
    about: "Samsung's way: look at the top, touch below it.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    line: pages::line,
    widget: widget::view,
    step: |_, _, _| false,
    follows_the_phone: true,
    is_handwritten: false,
};

#[derive(Default)]
pub struct Own {
    home: HowFarTheTopHasGone,
    day: HowFarTheTopHasGone,
}

pub struct HowFarTheTopHasGone {
    viewing_area: Live<f32>,
    height_of_the_viewing_area: Live<f32>,
    title_in_the_bar: Live<f32>,
}

impl Default for HowFarTheTopHasGone {
    fn default() -> Self {
        HowFarTheTopHasGone {
            viewing_area: Live::new(1.0),
            height_of_the_viewing_area: Live::new(0.0),
            title_in_the_bar: Live::new(0.0),
        }
    }
}

const CORNER_OF_A_BUTTON: f32 = 18.0;

fn theme(s: &State) -> Theme {
    let colours = Colours::of(&s.appearance);
    Theme {
        page: colours.page,
        bar_and_cities: colours.page,
        panel_over_the_map: colours.block,
        ink: colours.ink,
        picked: colours.button.ground,
        ink_on_picked: colours.button.ink,
        font: family::ONE_UI,
        titles: Titles {
            font: family::ONE_UI,
            times_the_size: 1.0,
            of_a_page: (TITLE_IN_THE_BAR.letters, TITLE_IN_THE_BAR.weight),
            of_a_section: (SUB_HEADER.letters, SUB_HEADER.weight),
            are_quiet_over_a_section: true,
        },
        roundness: Roundness::Times(1.0),
        group: Some(colours.group()),
        choices_in_a_row: ChoicesInARow::InATrough { corner_of_a_choice: Some(CORNER_OF_A_BUTTON) },
        button: Button { height: 54.0, corner: CORNER_OF_A_BUTTON, letters: 17.0, weight: 600.0 },
        corner_of_a_panel: 26.0,
        least_for_a_finger: LEAST_FOR_A_FINGER,
        least_letters: 11.0,
        margin: MARGIN,
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: colours.quiet,
            box_ground: colours.block,
            edge: colours.line,
            layer_that_is_on: colours.track,
            ink_on_a_layer: colours.ink,
            control_that_is_on: colours.accent,
            track: colours.line,
        }),
    }
}
