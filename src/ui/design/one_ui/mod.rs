mod look;
mod pages;
mod widget;

use super::Design;
use crate::ui::app::State;
use crate::ui::parts::family;
use crate::ui::theme::{Roundness, Theme, Titles, WholeColours};
use look::Colours;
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
    is_handwritten: false,
};

#[derive(Default)]
pub struct Own {
    home: HowFarTheTopHasGone,
    day: HowFarTheTopHasGone,
}

pub struct HowFarTheTopHasGone {
    viewing_area: Live<f32>,
    title_in_the_bar: Live<f32>,
}

impl Default for HowFarTheTopHasGone {
    fn default() -> Self {
        HowFarTheTopHasGone { viewing_area: Live::new(1.0), title_in_the_bar: Live::new(0.0) }
    }
}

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
        titles: Titles { font: family::ONE_UI, times_the_size: 1.0 },
        roundness: Roundness::Times(1.0),
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: colours.quiet,
            box_ground: colours.block,
            edge: colours.line,
            layer_that_is_on: colours.track,
        }),
    }
}
