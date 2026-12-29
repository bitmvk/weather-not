use super::{BLACK, BLUE, CYAN, GREEN, RED, WHITE, YELLOW};
use crate::ui::app::State;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::theme::WholeColours;
use crate::ui::widget::Widget;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    pub page: Rgb,
    pub words: Rgb,
    pub yellow: Rgb,
    pub cyan: Rgb,
    pub green: Rgb,
    pub red: Rgb,
    pub ground_of_a_picture: Option<Rgb>,
    pub of_the_shared_pages: WholeColours,
}

const PALE_BLUE: Rgb = rgb(0xCCDDFF);

pub const ON_WHITE: Inks = Inks {
    page: WHITE,
    words: BLACK,
    yellow: rgb(0x737300),
    cyan: rgb(0x007373),
    green: rgb(0x007300),
    red: rgb(0xE00000),
    ground_of_a_picture: Some(BLUE),
    of_the_shared_pages: WholeColours {
        quiet_words: BLUE,
        box_ground: PALE_BLUE,
        edge: BLUE,
        layer_that_is_on: PALE_BLUE,
        ink_on_a_layer: BLACK,
        control_that_is_on: BLACK,
        track: WHITE,
    },
};

pub const ON_BLACK: Inks = Inks {
    page: BLACK,
    words: WHITE,
    yellow: YELLOW,
    cyan: CYAN,
    green: GREEN,
    red: RED,
    ground_of_a_picture: None,
    of_the_shared_pages: WholeColours {
        quiet_words: CYAN,
        box_ground: BLUE,
        edge: CYAN,
        layer_that_is_on: BLUE,
        ink_on_a_layer: WHITE,
        control_that_is_on: WHITE,
        track: BLACK,
    },
};

impl Inks {
    pub fn on_screen(s: &State) -> Inks {
        Inks::in_the_mode(s.appearance_on_screen().is_dark)
    }

    pub fn of_a_widget(widget: &Widget) -> Inks {
        let is_dark = if widget.choice.see_through {
            !widget.stands_on_a_light_wallpaper()
        } else {
            widget.phone.appearance.is_dark
        };
        Inks::in_the_mode(is_dark)
    }

    fn in_the_mode(is_dark: bool) -> Inks {
        if is_dark { ON_BLACK } else { ON_WHITE }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAST_CONTRAST_OF_WORDS: f32 = 4.5;

    fn are_readable(words: &[Rgb], ground: Rgb) {
        for ink in words {
            assert!(ink.contrast(ground) >= LEAST_CONTRAST_OF_WORDS, "{ink:?} on {ground:?}");
        }
    }

    #[test]
    fn words_are_readable_on_the_page_in_both_looks() {
        for Inks { page, words, yellow, cyan, green, red, .. } in [ON_WHITE, ON_BLACK] {
            are_readable(&[words, yellow, cyan, green, red], page);
        }
    }

    #[test]
    fn words_are_readable_on_the_bands_and_buttons() {
        are_readable(&[WHITE, YELLOW, CYAN], BLUE);
        are_readable(&[BLACK, ON_WHITE.red], YELLOW);
        are_readable(&[BLACK], GREEN);
        are_readable(&[WHITE], ON_WHITE.red);
        are_readable(&[BLACK, BLUE], PALE_BLUE);
    }
}
