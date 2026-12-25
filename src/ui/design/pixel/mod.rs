mod bars;
mod card;
mod dots;
mod hours;
mod lettering;
mod light;
mod loch;
mod look;
mod marks;
mod number;
mod pages;
mod sight;
mod sprite;
mod stage;
mod tables;
mod widget;
mod widget_charts;

use super::{Design, Seconds};
use crate::barry::Conditions;
use crate::ui::app::State;
use crate::ui::palette::rgb;
use crate::ui::parts::family;
use crate::ui::theme::{Button, ChoicesInARow, LARGE_AND_HEAVY, Roundness, Theme, Titles, WholeColours};
use crate::units::UnixSeconds;
use crate::weather::Hour;
use dots::Album;
use lettering::Typist;
use marks::Marks;
use rune::Tx;
use sight::{Colors, NIGHT, Sight};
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
    line: pages::line,
    widget: widget::view,
    step: |s, clock, tx| s.pixel.step(clock, tx),
    follows_the_phone: false,
    is_handwritten: false,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldHour {
    pub time: UnixSeconds,
    pub writing_as_the_finger_came: u64,
}

#[derive(Default)]
pub struct Own {
    pub held: Option<HeldHour>,
    is_landscape_out_of_sight: bool,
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

    fn held_among(&self, next_24_hours: &[Hour]) -> Option<(usize, HeldHour)> {
        let held = self.held?;
        let index = next_24_hours.iter().position(|hour| hour.time == held.time)?;
        let has_begun_and_is_now = index == 0;
        (!has_begun_and_is_now).then_some((index, held))
    }

    #[cfg(test)]
    pub fn beats(&self) -> u32 {
        self.home.borrow().beats
    }
}

fn colors_on_screen(s: &State) -> Colors {
    let (Some(place), Some(forecast), None) = (s.place(), s.forecast(), &s.ad) else { return NIGHT };
    let conditions = match s.pixel.held_among(forecast.next_24_hours(s.now)) {
        Some((_, held)) => Conditions::expected_over(place, forecast, held.time),
        None => Conditions::over(place, forecast, s.now),
    };
    Sight::under(&conditions, place).colors()
}

fn theme(s: &State) -> Theme {
    const JERSEY_LOOKS_AS_LARGE_AT: f32 = 1.35;
    let colors = colors_on_screen(s);
    let (ground, ink) = (colors.ground(), colors.ink());
    let box_ground = ground.mix(colors.deep(), 0.45);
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
        margin: 20.0,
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
