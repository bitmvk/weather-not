mod bars;
mod dots;
mod lettering;
mod loch;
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
use crate::ui::parts::family;
use crate::ui::theme::{Theme, Titles, WholeColours};
use crate::units::UnixSeconds;
use dots::Album;
use lettering::Typist;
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
    is_handwritten: false,
};

#[derive(Default)]
pub struct Own {
    pub hour_under_the_finger: Option<UnixSeconds>,
    is_landscape_out_of_sight: bool,
    home: RefCell<Stage>,
    day: RefCell<Stage>,
    typist: RefCell<Typist>,
    album: Album,
}

impl Own {
    fn step(&mut self, clock: Seconds, tx: &mut Tx) -> bool {
        self.home.get_mut().has_a_new_picture(clock, tx) && self.typist.get_mut().types_on()
    }

    fn hour_to_show_in_place_of(&self, now: UnixSeconds) -> Option<UnixSeconds> {
        self.hour_under_the_finger.filter(|&hour| hour > now)
    }

    #[cfg(test)]
    pub fn beats(&self) -> u32 {
        self.home.borrow().beats
    }
}

fn colors_on_screen(s: &State) -> Colors {
    let (Some(place), Some(forecast), None) = (s.place(), s.forecast(), &s.ad) else { return NIGHT };
    let conditions = match s.pixel.hour_to_show_in_place_of(s.now) {
        Some(hour) => Conditions::expected_over(place, forecast, hour),
        None => Conditions::over(place, forecast, s.now),
    };
    Sight::under(&conditions, place).colors()
}

fn theme(s: &State) -> Theme {
    const JERSEY_LOOKS_AS_LARGE_AT: f32 = 1.35;
    let colors = colors_on_screen(s);
    let (ground, ink) = (colors.ground(), colors.ink());
    Theme {
        page: ground,
        bar_and_cities: ground,
        panel_over_the_map: ground,
        ink,
        picked: ink,
        ink_on_picked: ground,
        font: family::PRINT,
        titles: Titles { font: family::PIXEL, times_the_size: JERSEY_LOOKS_AS_LARGE_AT },
        roundness: 0.0,
        colours_instead_of_shades: Some(WholeColours {
            quiet_words: colors.quiet(),
            box_ground: ground.mix(colors.deep(), 0.45),
        }),
    }
}
