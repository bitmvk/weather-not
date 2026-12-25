mod ad;
mod bubble;
mod chart;
mod day;
mod home;
mod marks;
mod sheet;
pub mod strip;
mod widget;
mod widget_graph;
mod widget_ribbon;

use super::{Design, Seconds};
use crate::ui::app::State;
use crate::ui::bar;
use crate::ui::palette::{Mood, WHITE, rgb};
use crate::ui::parts::family;
use crate::ui::theme::{Theme, Titles};
use crate::ui::tide::Side;
use marks::Marks;
use rune::Tx;
use std::time::Duration;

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
    widget: |widget, size, _| widget::view(widget, size),
    step: blend_the_card_without_building_the_page,
    is_handwritten: true,
};

fn theme(s: &State) -> Theme {
    let mood_of_an_ad_break = Mood::Clear;
    let look = if s.ad.is_none() { s.look() } else { None };
    let mood = look.map_or(mood_of_an_ad_break, |look| look.mood);
    let page = rgb(0x1B2738);
    Theme {
        page,
        bar_and_cities: mood.foot().mix(WHITE, 0.1),
        panel_over_the_map: rgb(0x2B3C55),
        ink: WHITE,
        picked: WHITE,
        ink_on_picked: page,
        font: family::PRINT,
        titles: Titles { font: family::PRINT, times_the_size: 1.0 },
        roundness: 1.0,
        colours_instead_of_shades: None,
    }
}

pub struct Own {
    pub side_of_the_bubble: Side,
    pub held_at_scroll: Option<f32>,
    pub marks: Marks,
    pub sky_hidden: bool,
}

impl Own {
    pub fn new() -> Own {
        Own { side_of_the_bubble: Side::Above, held_at_scroll: None, marks: Marks::new(), sky_hidden: false }
    }
}

fn blend_the_card_without_building_the_page(s: &mut State, clock: Seconds, tx: &mut Tx) -> bool {
    if s.classic.marks.blend.get_mut().step(clock) {
        s.classic.marks.show_card();
        tx.wake_after(Duration::ZERO);
    }
    false
}

fn with_a_hyphen_as_a_large_minus_leaves_a_hole(temperature: &str) -> String {
    temperature.replace('−', "-")
}
