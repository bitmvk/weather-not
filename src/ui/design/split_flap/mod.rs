mod board;
mod colours;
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

use super::{Design, Seconds, as_dark_as_the_page};
use crate::ui::app::State;
use crate::ui::parts::{Icon, family};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, Roundness, Theme, Titles, WholeColours};
use board::Board;
use colours::Colours;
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
    widget: widget::view,
    step: |s, clock, tx| {
        s.designs.split_flap.step(clock, tx);
        false
    },
    small_picture_by_day_and_by_night: [
        include_bytes!("../../../../assets/designs/split-flap.webp"),
        include_bytes!("../../../../assets/designs/split-flap-dark.webp"),
    ],
    map_by_day_and_by_night: [&map::LIGHT, &map::DARK],
    is_dark_behind_the_clock: as_dark_as_the_page,
    is_handwritten: false,
};

#[derive(Default)]
pub struct Own {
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
        self.wall.borrow().rhythm.beats + self.wall_of_the_day.borrow().rhythm.beats
    }

    #[cfg(test)]
    pub fn is_turning(&self) -> bool {
        let hours = [&self.hours, &self.hours_of_the_day];
        self.boards_without_hours().into_iter().any(|board| board.borrow().is_turning())
            || hours.into_iter().any(|hours| hours.borrow().board.is_turning())
    }

    #[cfg(test)]
    pub fn everything_on_the_boards(&self) -> String {
        let boards = self.boards_without_hours().map(|board| board.borrow().faces());
        let walls = [&self.wall, &self.wall_of_the_day].map(|wall| wall.borrow().board.faces());
        let hours = [&self.hours, &self.hours_of_the_day].map(|hours| hours.borrow().board.faces());
        format!("{boards:?} {walls:?} {hours:?}")
    }

    #[cfg(test)]
    pub fn sizes_of_the_flaps(&self) -> Vec<board::FlapSize> {
        let boards = self.boards_without_hours().map(|board| board.borrow().size());
        let walls = [&self.wall, &self.wall_of_the_day].map(|wall| wall.borrow().board.size());
        let hours = [&self.hours, &self.hours_of_the_day].map(|hours| hours.borrow().board.size());
        [&boards[..], &walls, &hours].concat().into_iter().flatten().collect()
    }
}

fn theme(s: &State) -> Theme {
    const LETTERS_AND_WEIGHT_OF_A_TITLE: (f32, f32) = (24.0, 600.0);
    let colours = Colours::on_screen(s);
    let (ink, plate) = (colours.usual.ink, colours.plate_of_a_setting);
    Theme {
        page: colours.behind_the_flaps,
        bar_and_cities: colours.behind_the_flaps,
        panel_over_the_map: colours.behind_the_flaps,
        ink,
        picked: ink,
        ink_on_picked: colours.picked.ink,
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
            quiet_words: colours.quiet_words_of_a_setting,
            box_ground: plate,
            edge: colours.edge_of_a_panel,
            layer_that_is_on: plate,
            ink_on_a_layer: ink,
            control_that_is_on: colours.control_that_is_on,
            track: colours.track_of_a_switch,
        }),
    }
}
