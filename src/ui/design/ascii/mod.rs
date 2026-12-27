mod block;
mod card;
mod columns;
mod hours;
mod map;
mod pages;
mod paper;
mod range;
mod roll;
mod scene;
mod severe_title;
mod signs;
mod stage;
mod tables;
mod vignettes;
mod widget;
mod widget_graph;

use super::album::Album;
use super::rhythm::Rhythm;
use super::sight::Sight;
use super::typist::Typist;
use super::{Design, Seconds};
use crate::ui::app::State;
use crate::ui::design::small_pictures::SmallPicture;
use crate::ui::parts::{Icon, family};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, Roundness, Theme, Titles, WholeColours};
use paper::{Inks, Paper};
use rune::{Cx, Tx};
use stage::Stage;
use std::cell::RefCell;

pub const DESIGN: Design = Design {
    id: "ascii",
    name: "ASCII",
    about: "A line printer with opinions. Letters only.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    example_of_the_hours: pages::example_of_the_hours,
    line: pages::line,
    widget: widget::view,
    step: |s, clock, tx| s.ascii.step(clock, tx),
    small_picture: SmallPicture::LightAndDark([
        include_bytes!("../../../../assets/designs/ascii.webp"),
        include_bytes!("../../../../assets/designs/ascii-dark.webp"),
    ]),
    map_by_day_and_by_night: [&map::LIGHT, &map::DARK],
    is_handwritten: false,
};

#[derive(Default)]
pub struct Own {
    is_picture_out_of_sight: bool,
    home: RefCell<Stage>,
    day: RefCell<Stage>,
    typist: RefCell<Typist>,
    typing: Rhythm,
    album: Album,
}

impl Own {
    fn step(&mut self, clock: Seconds, tx: &mut Tx) -> bool {
        const LETTERS_LAST: Seconds = 1.0 / 25.0;
        self.home.get_mut().step(clock, tx);
        let typist = self.typist.get_mut();
        self.typing.is_moving = typist.is_typing();
        self.typing.has_a_new_beat(LETTERS_LAST, clock, tx) && typist.types_on()
    }

    #[cfg(test)]
    pub fn beats(&self) -> u32 {
        self.home.borrow().rhythm.beats
    }
}

fn inks_on_screen(s: &State) -> Inks {
    Inks::under(&Sight::on_screen(s), s.appearance_on_screen().is_dark)
}

const SMALLEST_TIMES_THE_LETTERS: f32 = 0.85;
const LARGEST_TIMES_THE_LETTERS: f32 = 2.0;

fn paper_for_a_page(cx: &Cx<State>, inks: Inks) -> Paper {
    paper_with_letters_up_to(LARGEST_TIMES_THE_LETTERS, cx, inks)
}

fn paper_for_a_bar(cx: &Cx<State>, inks: Inks) -> Paper {
    const LARGEST_TIMES_THE_LETTERS_IN_A_BAR: f32 = 1.3;
    paper_with_letters_up_to(LARGEST_TIMES_THE_LETTERS_IN_A_BAR, cx, inks)
}

fn paper_with_letters_up_to(most: f32, cx: &Cx<State>, inks: Inks) -> Paper {
    let times = cx.system_text_scale().clamp(SMALLEST_TIMES_THE_LETTERS, most);
    Paper::new(inks, cx.window_size().0, times, cx.env().scale)
}

fn theme(s: &State) -> Theme {
    const LETTERS_AND_WEIGHT_OF_A_TITLE: (f32, f32) = (22.0, 700.0);
    let inks = inks_on_screen(s);
    Theme {
        page: inks.paper,
        bar_and_cities: inks.paper,
        panel_over_the_map: inks.paper,
        ink: inks.black,
        picked: inks.black,
        ink_on_picked: inks.paper,
        font: family::LINE_PRINTER,
        titles: Titles {
            font: family::LINE_PRINTER,
            times_the_size: 1.0,
            of_a_page: LETTERS_AND_WEIGHT_OF_A_TITLE,
            of_a_section: LETTERS_AND_WEIGHT_OF_A_TITLE,
            are_quiet_over_a_section: false,
        },
        roundness: Roundness::Times(0.0),
        group: None,
        choices_in_a_row: ChoicesInARow::InATrough { corner_of_a_choice: None },
        button: Button { height: 54.0, corner: 0.0, letters: 16.0, weight: 700.0 },
        corner_of_a_panel: 0.0,
        least_for_a_finger: 48.0,
        least_letters: 0.0,
        times_the_letters: AS_DESIGNED,
        margin: 20.0,
        arrow_back: Icon::Back,
        navigation_bar_on_every_main_page: None,
        brush: None,
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: inks.quiet,
            box_ground: inks.stripe,
            edge: inks.quiet,
            layer_that_is_on: inks.stripe,
            ink_on_a_layer: inks.black,
            control_that_is_on: inks.black,
            track: inks.stripe,
        }),
    }
}
