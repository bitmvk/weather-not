mod card;
mod colors;
mod dots;
mod hours;
mod lettering;
mod light;
mod loch;
mod look;
mod map;
mod marks;
mod number;
mod pages;
mod rain_soon;
mod sprite;
mod stage;
mod tables;
mod widget;
mod widget_charts;

use super::album::Album;
use super::typist::Typist;
use super::{Design, PageWithASky, Seconds, as_dark_as_the_page};
use crate::ui::app::State;
use crate::ui::palette::rgb;
use crate::ui::parts::{Icon, family};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, LARGE_AND_HEAVY, Roundness, Theme, Titles, WholeColours};
use colors::{Mode, Palette};
use marks::Marks;
use rune::Tx;
use stage::Stage;
use std::cell::RefCell;

pub const DESIGN: Design = Design {
    id: "pixel",
    name: "Pixel",
    about: "A small world made of dots. Four colours at a time.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    example_of_the_hours: pages::example_of_the_hours,
    widget: widget::view,
    step: |s, clock, tx| s.designs.pixel.step(clock, tx),
    small_picture_by_day_and_by_night: [
        include_bytes!("../../../../assets/designs/pixel.webp"),
        include_bytes!("../../../../assets/designs/pixel-dark.webp"),
    ],
    map_by_day_and_by_night: [&map::LIGHT, &map::DARK],
    is_dark_behind_the_clock,
    is_handwritten: false,
};

#[derive(Default)]
pub struct Own {
    home: RefCell<Stage>,
    day: RefCell<Stage>,
    typist: RefCell<Typist>,
    album: Album,
    marks: Marks,
}

impl Own {
    fn step(&mut self, clock: Seconds, tx: &mut Tx) -> bool {
        self.marks.step(clock, tx);
        self.home.get_mut().has_a_new_picture(clock, tx) && self.typist.get_mut().types_on()
    }

    #[cfg(test)]
    pub fn beats(&self) -> u32 {
        self.home.borrow().rhythm.beats
    }
}

fn is_dark_behind_the_clock(s: &State, page: PageWithASky) -> bool {
    match page {
        PageWithASky::Home => !Palette::under(&s.weather_in_sight().sight()).has_a_pale_sky(),
        PageWithASky::Day(..) => as_dark_as_the_page(s, page),
    }
}

fn theme(s: &State) -> Theme {
    const JERSEY_LOOKS_AS_LARGE_AT: f32 = 1.35;
    let colors = Palette::under(&s.weather_in_sight().sight()).page(Mode::of(s.appearance_on_screen()));
    let (ground, ink) = (colors.ground(), colors.ink());
    let box_ground = colors.ground_of_a_box();
    Theme {
        page: ground,
        bar_and_cities: ground,
        panel_over_the_map: ground,
        ink,
        picked: ink,
        ink_on_picked: ground,
        font: family::PRINT,
        titles: Titles {
            font: family::PIXEL,
            times_the_size: JERSEY_LOOKS_AS_LARGE_AT,
            of_a_page: LARGE_AND_HEAVY,
            of_a_section: LARGE_AND_HEAVY,
            are_quiet_over_a_section: false,
        },
        roundness: Roundness::Times(0.0),
        group: None,
        choices_in_a_row: ChoicesInARow::InATrough { corner_of_a_choice: None },
        button: Button { height: 54.0, corner: 0.0, letters: 17.0, weight: 700.0 },
        corner_of_a_panel: 0.0,
        least_for_a_finger: 0.0,
        least_letters: 0.0,
        times_the_letters: AS_DESIGNED,
        margin: 20.0,
        arrow_back: Icon::Back,
        navigation_bar_on_every_main_page: None,
        brush: None,
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: colors.quiet(),
            edge: colors.quiet(),
            box_ground,
            layer_that_is_on: box_ground,
            ink_on_a_layer: ink,
            control_that_is_on: ink,
            track: ground.mix(rgb(0), 0.18),
        }),
    }
}
