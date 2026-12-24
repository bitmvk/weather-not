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
    by_hand: true,
};

fn theme(mood: Mood) -> Theme {
    let page = rgb(0x1B2738);
    Theme {
        page,
        // The forecast's own colour, a little lighter.
        bar: mood.foot().mix(WHITE, 0.1),
        panel: rgb(0x2B3C55),
        ink: WHITE,
        main: WHITE,
        on_main: page,
        font: family::PRINT,
        round: 1.0,
        whole: None,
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
