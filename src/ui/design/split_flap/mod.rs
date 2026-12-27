mod board;
mod face;
mod grid;
mod hours;
mod map;
mod pace;
mod pages;
mod picture;
mod signs;
mod table;
mod tables;
mod wall;
mod widget;

use super::{Design, Seconds};
use crate::ui::app::State;
use crate::ui::design::small_pictures::SmallPicture;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::{Icon, family};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, Roundness, Theme, Titles, WholeColours};
use board::Board;
use face::{BLACK, SIGNAL, WHITE};
use hours::BoardOfHours;
use rune::Tx;
use signs::Signs;
use std::cell::RefCell;
use wall::Wall;

pub const DESIGN: Design = Design {
    id: "split-flap",
    name: "Split-flap",
    about: "The departures board. All services rained off.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    example_of_the_hours: pages::example_of_the_hours,
    line: pages::line,
    widget: widget::view,
    step: |s, clock, tx| {
        s.split_flap.step(clock, tx);
        false
    },
    small_picture: SmallPicture::TheSameDayAndNight(include_bytes!("../../../../assets/designs/split-flap.webp")),
    map_by_day_and_by_night: [&map::LOOK, &map::LOOK],
    is_handwritten: false,
};

const BEHIND_THE_FLAPS: Rgb = rgb(0x0A0A0B);

#[derive(Default)]
pub struct Own {
    is_wall_out_of_sight: bool,
    signs: RefCell<Signs>,
    home: RefCell<Board>,
    wall: RefCell<Wall>,
    hours: RefCell<BoardOfHours>,
    day: RefCell<Board>,
    wall_of_the_day: RefCell<Wall>,
    hours_of_the_day: RefCell<BoardOfHours>,
    header: RefCell<Board>,
    tabs: RefCell<Board>,
    bar: RefCell<Board>,
    example: RefCell<Board>,
}

impl Own {
    fn boards_without_hours(&self) -> [&RefCell<Board>; 6] {
        [&self.home, &self.day, &self.header, &self.tabs, &self.bar, &self.example]
    }

    fn step(&mut self, clock: Seconds, tx: &mut Tx) {
        for wall in [&self.wall, &self.wall_of_the_day] {
            wall.borrow_mut().step(&self.signs, clock, tx);
        }
        for hours in [&self.hours, &self.hours_of_the_day] {
            hours.borrow_mut().board.step(&self.signs, clock, tx);
        }
        for board in self.boards_without_hours() {
            board.borrow_mut().step(&self.signs, clock, tx);
        }
    }

    #[cfg(test)]
    pub fn beats(&self) -> u32 {
        self.wall.borrow().beats + self.wall_of_the_day.borrow().beats
    }

    #[cfg(test)]
    pub fn is_turning(&self) -> bool {
        let hours = [&self.hours, &self.hours_of_the_day];
        self.boards_without_hours().into_iter().any(|board| board.borrow().is_turning())
            || hours.into_iter().any(|hours| hours.borrow().board.is_turning())
    }

    #[cfg(test)]
    pub fn sizes_of_the_flaps(&self) -> Vec<board::FlapSize> {
        let boards = self.boards_without_hours().map(|board| board.borrow().size());
        let walls = [&self.wall, &self.wall_of_the_day].map(|wall| wall.borrow().board.size());
        let hours = [&self.hours, &self.hours_of_the_day].map(|hours| hours.borrow().board.size());
        [&boards[..], &walls, &hours].concat().into_iter().flatten().collect()
    }
}

fn theme(_: &State) -> Theme {
    const LETTERS_AND_WEIGHT_OF_A_TITLE: (f32, f32) = (24.0, 600.0);
    let (ink, quiet, plate) = (WHITE, rgb(0xC9C9C6), rgb(0x1D1D1F));
    Theme {
        page: BEHIND_THE_FLAPS,
        bar_and_cities: BEHIND_THE_FLAPS,
        panel_over_the_map: BEHIND_THE_FLAPS,
        ink,
        picked: ink,
        ink_on_picked: BLACK,
        font: family::ONE_UI,
        titles: Titles {
            font: family::ONE_UI,
            times_the_size: 1.0,
            of_a_page: LETTERS_AND_WEIGHT_OF_A_TITLE,
            of_a_section: LETTERS_AND_WEIGHT_OF_A_TITLE,
            are_quiet_over_a_section: false,
        },
        roundness: Roundness::Times(0.15),
        group: None,
        choices_in_a_row: ChoicesInARow::InATrough { corner_of_a_choice: Some(2.0) },
        button: Button { height: 50.0, corner: 3.0, letters: 17.0, weight: 600.0 },
        corner_of_a_panel: 3.0,
        least_for_a_finger: 48.0,
        least_letters: 0.0,
        times_the_letters: AS_DESIGNED,
        margin: 16.0,
        arrow_back: Icon::Back,
        navigation_bar_on_every_main_page: None,
        brush: None,
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: quiet,
            box_ground: plate,
            edge: rgb(0x3A3A3D),
            layer_that_is_on: plate,
            ink_on_a_layer: ink,
            control_that_is_on: SIGNAL,
            track: rgb(0x2C2C2F),
        }),
    }
}
