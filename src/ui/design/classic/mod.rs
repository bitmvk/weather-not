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
use crate::ui::tide::Side;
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

pub type PointsScrolled = f32;

pub struct Own {
    pub side_of_the_bubble: Side,
    pub held: Option<PointsScrolled>,
    pub marks: Marks,
    pub sky_hidden: bool,
}

impl Own {
    pub fn new() -> Own {
        Own { side_of_the_bubble: Side::Above, held: None, marks: Marks::new(), sky_hidden: false }
    }
}

fn with_a_hyphen_as_a_large_minus_leaves_a_hole(temperature: &str) -> String {
    temperature.replace('−', "-")
}
