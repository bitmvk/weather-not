mod look;
mod map;
mod pages;
mod widget;

use super::Design;
use super::grouped::{LEAST_FOR_A_FINGER, sky_over};
use crate::ui::app::State;
use crate::ui::design::small_pictures::SmallPicture;
use crate::ui::parts::{Icon, family};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, Roundness, Theme, Titles, WholeColours};
use look::{Colours, MARGIN, SUB_HEADER, TITLE_IN_THE_BAR};

pub const DESIGN: Design = Design {
    id: "one-ui",
    name: "One UI",
    about: "Samsung's way: look at the top, touch below it.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    example_of_the_hours: pages::example_of_the_hours,
    line: pages::line,
    widget: widget::view,
    step: |_, _, _| false,
    small_picture: SmallPicture::LightAndDark([
        include_bytes!("../../../../assets/designs/one-ui.webp"),
        include_bytes!("../../../../assets/designs/one-ui-dark.webp"),
    ]),
    map_by_day_and_by_night: [&map::LIGHT, &map::DARK],
    is_handwritten: false,
};

#[derive(Default)]
pub struct Own {
    pub is_menu_open: bool,
}

const CORNER_OF_A_BUTTON: f32 = 18.0;

fn theme(s: &State) -> Theme {
    let colours = Colours::of(&s.appearance_on_screen(), &sky_over(s));
    Theme {
        page: colours.page,
        bar_and_cities: colours.page,
        panel_over_the_map: colours.plain_block,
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
        times_the_letters: AS_DESIGNED,
        margin: MARGIN,
        arrow_back: Icon::Back,
        navigation_bar_on_every_main_page: None,
        brush: None,
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: colours.quiet,
            box_ground: colours.plain_block,
            edge: colours.line,
            layer_that_is_on: colours.picked,
            ink_on_a_layer: colours.ink,
            control_that_is_on: colours.accent,
            track: colours.line,
        }),
    }
}
