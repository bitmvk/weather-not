mod look;
mod map;
mod pages;
mod shapes;
mod sky;
mod widget;

use super::Design;
use super::grouped::{LEAST_FOR_A_FINGER, sky_over};
use crate::ui::app::State;
use crate::ui::design::small_pictures::SmallPicture;
use crate::ui::parts::{Icon, family};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, Roundness, Theme, Titles, WholeColours};
use look::{Roles, SECTION, TITLE, TITLE_LARGE};

pub const DESIGN: Design = Design {
    id: "material",
    name: "Material",
    about: "Material 3 Expressive, in the colours of your wallpaper.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    example_of_the_hours: pages::example_of_the_hours,
    line: pages::line,
    widget: widget::view,
    step: |_, _, _| false,
    small_picture: SmallPicture::LightAndDark([
        include_bytes!("../../../../assets/designs/material.webp"),
        include_bytes!("../../../../assets/designs/material-dark.webp"),
    ]),
    map_by_day_and_by_night: [&map::LIGHT, &map::DARK],
    is_handwritten: false,
};

const SCALE_OF_CORNERS: &[f32] = &[0.0, 4.0, 8.0, 12.0, 16.0, 20.0, 28.0, 32.0, 48.0];

fn theme(s: &State) -> Theme {
    let roles = Roles::of(&s.appearance_on_screen(), &sky_over(s));
    Theme {
        page: roles.page,
        bar_and_cities: roles.sheet,
        panel_over_the_map: roles.page,
        ink: roles.on_surface,
        picked: roles.primary.ground,
        ink_on_picked: roles.primary.ink,
        font: family::MATERIAL,
        titles: Titles {
            font: family::MATERIAL,
            times_the_size: 1.0,
            of_a_page: (TITLE_LARGE.letters, TITLE_LARGE.weight),
            of_a_section: (SECTION.letters, SECTION.weight),
            are_quiet_over_a_section: false,
        },
        roundness: Roundness::NearestOf(SCALE_OF_CORNERS),
        group: Some(look::SEGMENTED),
        choices_in_a_row: ChoicesInARow::Apart { gap: 2.0, corner_inside: 8.0 },
        button: Button { height: 56.0, corner: 28.0, letters: TITLE.letters, weight: TITLE.weight },
        corner_of_a_panel: 16.0,
        least_for_a_finger: LEAST_FOR_A_FINGER,
        least_letters: 11.0,
        times_the_letters: AS_DESIGNED,
        margin: look::MARGIN,
        arrow_back: Icon::Arrow,
        navigation_bar_on_every_main_page: Some(pages::NAVIGATION_BAR),
        brush: None,
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: roles.on_surface_variant,
            box_ground: roles.item,
            edge: roles.outline_variant,
            layer_that_is_on: roles.secondary_container.ground,
            ink_on_a_layer: roles.secondary_container.ink,
            control_that_is_on: roles.primary.ground,
            track: roles.outline_variant,
        }),
    }
}
