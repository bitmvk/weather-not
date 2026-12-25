//! The design the app began with: Barry's handwriting on a living sky, and a sheet of forecast that
//! slides up over it.

mod ad;
mod day;
mod home;
mod marks;
mod sheet;
pub mod strip;
mod widget;
mod widget_graph;
mod widget_ribbon;

use super::Design;
use crate::ui::bar;
use crate::ui::palette::{Mood, WHITE, rgb};
use crate::ui::parts::family;
use crate::ui::theme::Theme;
use marks::Marks;

/// Space on both sides of the page.
pub const SIDE: f32 = 24.0;

pub const DESIGN: Design = Design {
    id: "classic",
    name: "Classic",
    about: "Barry's handwriting on a living sky.",
    theme,
    home: home::view,
    bar: bar::bar,
    day: day::view,
    line: home::line,
    widget: widget::view,
    is_handwritten: true,
};

fn theme(mood: Mood) -> Theme {
    const A_LITTLE_LIGHTER_THAN_THE_FORECAST: f32 = 0.1;
    let page = rgb(0x1B2738);
    Theme {
        page,
        bar_and_cities: mood.foot().mix(WHITE, A_LITTLE_LIGHTER_THAN_THE_FORECAST),
        panel_over_the_map: rgb(0x2B3C55),
        ink: WHITE,
        picked: WHITE,
        ink_on_picked: page,
        font: family::PRINT,
        roundness: 1.0,
        colours_instead_of_shades: None,
    }
}

/// What only this design has to remember.
pub struct Own {
    /// Whether the open hour's bubble is above its row or below it.
    pub above: bool,
    /// How far the page is scrolled while a finger holds the temperature line; it stays put then.
    /// The marks are wherever the finger is, and settle on the hour once it lets go.
    pub held: Option<f32>,
    pub marks: Marks,
    /// Whether the sky of the page on top has been scrolled out of sight.
    pub sky_hidden: bool,
}

impl Own {
    pub fn new() -> Own {
        Own { above: true, held: None, marks: Marks::new(), sky_hidden: false }
    }
}
