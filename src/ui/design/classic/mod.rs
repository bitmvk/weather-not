mod ad;
mod bubble;
mod day;
mod home;
mod map;
mod marks;
mod sheet;
pub mod strip;
mod widget;
mod widget_graph;
mod widget_ribbon;

use super::{Design, Seconds};
use crate::ui::app::State;
use crate::ui::bar;
use crate::ui::design::small_pictures::SmallPicture;
use crate::ui::palette::{Mood, WHITE, rgb};
use crate::ui::parts::{Icon, family};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, LARGE_AND_HEAVY, Roundness, Theme, Titles};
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
    example_of_the_hours: home::example_of_the_hours,
    line: home::line,
    widget: |widget, size, _| widget::view(widget, size),
    step: blend_the_card_without_building_the_page,
    small_picture: SmallPicture::TheSameDayAndNight(include_bytes!("../../../../assets/designs/classic.webp")),
    map_by_day_and_by_night: [&map::LOOK, &map::LOOK],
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
        titles: Titles {
            font: family::PRINT,
            times_the_size: 1.0,
            of_a_page: LARGE_AND_HEAVY,
            of_a_section: LARGE_AND_HEAVY,
            are_quiet_over_a_section: false,
        },
        roundness: Roundness::Times(1.0),
        group: None,
        choices_in_a_row: ChoicesInARow::InATrough { corner_of_a_choice: None },
        button: Button { height: 54.0, corner: 27.0, letters: 17.0, weight: 700.0 },
        corner_of_a_panel: 14.0,
        least_for_a_finger: 0.0,
        least_letters: 0.0,
        times_the_letters: AS_DESIGNED,
        margin: 20.0,
        arrow_back: Icon::Back,
        navigation_bar_on_every_main_page: None,
        brush: None,
        colours_instead_of_shades: None,
    }
}

pub struct Own {
    pub marks: Marks,
    pub sky_hidden: bool,
}

impl Own {
    pub fn new() -> Own {
        Own { marks: Marks::new(), sky_hidden: false }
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
