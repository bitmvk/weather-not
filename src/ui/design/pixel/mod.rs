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
use super::sight::Sight;
use super::typist::Typist;
use super::{Design, Seconds};
use crate::barry::Conditions;
use crate::ui::app::State;
use crate::ui::design::small_pictures::SmallPicture;
use crate::ui::palette::rgb;
use crate::ui::parts::{Icon, family};
use crate::ui::theme::{AS_DESIGNED, Button, ChoicesInARow, LARGE_AND_HEAVY, Roundness, Theme, Titles, WholeColours};
use colors::{Colors, NIGHT};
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
    line: pages::line,
    widget: widget::view,
    step: |s, clock, tx| s.pixel.step(clock, tx),
    small_picture: SmallPicture::TheSameDayAndNight(include_bytes!("../../../../assets/designs/pixel.webp")),
    map_by_day_and_by_night: [&map::LOOK, &map::LOOK],
    is_handwritten: false,
};

#[derive(Default)]
pub struct Own {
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

    #[cfg(test)]
    pub fn beats(&self) -> u32 {
        self.home.borrow().rhythm.beats
    }
}

fn colors_on_screen(s: &State) -> Colors {
    let (Some(place), Some(forecast), None) = (s.place(), s.forecast(), &s.ad) else { return NIGHT };
    Colors::under(&Sight::under(&Conditions::over(place, forecast, s.now), place))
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
