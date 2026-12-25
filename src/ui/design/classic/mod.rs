mod ad;
mod chart;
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

const SIDE: f32 = 24.0;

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

pub type BubbleIsAboveItsRow = bool;
pub type PointsScrolled = f32;

pub struct Own {
    pub above: BubbleIsAboveItsRow,
    pub held: Option<PointsScrolled>,
    pub marks: Marks,
    pub sky_hidden: bool,
}

impl Own {
    pub fn new() -> Own {
        Own { above: true, held: None, marks: Marks::new(), sky_hidden: false }
    }
}

fn large_temperature(with_a_minus_sign_that_leaves_a_hole_when_large: &str) -> String {
    with_a_minus_sign_that_leaves_a_hole_when_large.replace('−', "-")
}
