mod look;
mod pages;
mod shapes;
mod widget;

use super::Design;
use crate::ui::app::State;
use crate::ui::parts::family;
use crate::ui::theme::{Roundness, Theme, Titles, WholeColours};
use look::Roles;

pub const DESIGN: Design = Design {
    id: "material",
    name: "Material",
    about: "Material 3 Expressive, in the colours of your wallpaper.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    line: pages::line,
    widget: widget::view,
    step: |_, _, _| false,
    is_handwritten: false,
};

const SCALE_OF_CORNERS: &[f32] = &[0.0, 4.0, 8.0, 12.0, 16.0, 20.0, 28.0, 32.0, 48.0];

fn theme(s: &State) -> Theme {
    let roles = Roles::of(&s.appearance);
    Theme {
        page: roles.page,
        bar_and_cities: roles.sheet,
        panel_over_the_map: roles.page,
        ink: roles.on_surface,
        picked: roles.primary.ground,
        ink_on_picked: roles.primary.ink,
        font: family::MATERIAL,
        titles: Titles { font: family::MATERIAL, times_the_size: 1.0 },
        roundness: Roundness::NearestOf(SCALE_OF_CORNERS),
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: roles.on_surface_variant,
            box_ground: roles.item,
            edge: roles.outline_variant,
            layer_that_is_on: roles.secondary_container.ground,
        }),
    }
}
