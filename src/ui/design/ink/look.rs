use super::street::SUNLIGHT;
use crate::ui::app::State;
use crate::ui::brush::Brush;
use crate::ui::design::grouped::{Letters, Size};
use crate::ui::design::times_the_letters;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::family;
use crate::ui::theme::Surface;
use rune::{Cx, El, col};

pub const INK: Rgb = rgb(0x101114);
pub const PAPER: Rgb = rgb(0xD8D7D3);
pub const WARNING: Rgb = rgb(0x9C3118);
pub const BRUSH: Brush = Brush::ROUGH;
pub const BRUSH_NEAR_WORDS: Brush = Brush::ROUGH_NEAR_WORDS;
pub const CALM_BRUSH: Brush = Brush::CALM;
pub const MARGIN: f32 = 8.0;
pub const PADDING: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    pub page: Rgb,
    pub brushed: Rgb,
    pub quiet: Rgb,
    pub ground_of_a_box: Rgb,
    pub chance_of_rain: Rgb,
    pub sun: Rgb,
    pub paper: Rgb,
    pub ink: Rgb,
}

const FRESH_PAPER: Rgb = rgb(0xF1EFE8);

const INK_ON_PAPER: Colours = Colours {
    page: FRESH_PAPER,
    brushed: INK,
    quiet: rgb(0x45443F),
    ground_of_a_box: rgb(0xDDDAD1),
    chance_of_rain: rgb(0x3C5863),
    sun: rgb(0xB07A12),
    paper: FRESH_PAPER,
    ink: INK,
};

const PAPER_ON_INK: Colours = Colours {
    page: INK,
    brushed: PAPER,
    quiet: rgb(0xC0BFBB),
    ground_of_a_box: rgb(0x303133),
    chance_of_rain: rgb(0xA9BBC2),
    sun: SUNLIGHT,
    paper: PAPER,
    ink: INK,
};

impl Colours {
    pub const fn of(is_dark: bool) -> Colours {
        if is_dark { PAPER_ON_INK } else { INK_ON_PAPER }
    }

    pub fn on_screen(s: &State) -> Colours {
        Colours::of(s.appearance_on_screen().is_dark)
    }
}

pub const NUMBER: Size = Size::new(112.0, 100.0, 400.0);
pub const HEADLINE: Size = Size::new(45.0, 43.0, 400.0);
pub const TITLE: Size = Size::new(34.0, 38.0, 400.0);
pub const BODY: Size = Size::new(17.0, 23.0, 500.0);
pub const REMARK: Size = Size::new(16.0, 22.0, 500.0);
pub const CAPTION: Size = Size::new(15.0, 20.0, 500.0);

#[derive(Clone, Copy)]
pub struct Look {
    pub colours: Colours,
    pub width: f32,
    pub poster: Letters,
    pub book: Letters,
    pub caption: Letters,
}

impl Look {
    pub fn new(s: &State, cx: &Cx<State>) -> Look {
        Look::with_letters(Colours::on_screen(s), cx.window_size().0, times_the_letters(cx))
    }

    pub fn with_letters(colours: Colours, width: f32, times: f32) -> Look {
        let letters = |family| Letters { family, times };
        Look {
            colours,
            width,
            poster: letters(family::POSTER),
            book: letters(family::BOOK),
            caption: letters(family::BOOK_IN_ITALICS),
        }
    }

    pub fn inner(&self) -> f32 {
        (self.width - 2.0 * MARGIN).max(1.0)
    }

    pub fn for_a_bar(self) -> Look {
        const LARGEST_LETTERS: f32 = 1.4;
        Look::with_letters(self.colours, self.width, self.book.times.min(LARGEST_LETTERS))
    }

    pub fn has_large_letters(&self) -> bool {
        self.book.times > 1.25
    }

    pub fn card(&self, name: &str, ground: Rgb) -> El {
        let card = col().w_full().px(PADDING).pt(14.0).pb(16.0).gap(6.0);
        BRUSH.paint(card, name, Surface::filled(ground))
    }

    pub fn within_a_card(&self) -> f32 {
        (self.inner() - 2.0 * PADDING).max(1.0)
    }

    pub fn title_on_a_card(&self, title: &str) -> El {
        self.card(title, self.colours.brushed).child(self.poster.tell_within(
            self.within_a_card(),
            title,
            TITLE,
            self.colours.page,
        ))
    }

    pub fn note(&self, words: impl Into<String>) -> El {
        self.book.tell(words, CAPTION, self.colours.quiet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_readable_on_everything_they_are_printed_on() {
        const LEAST_CONTRAST_OF_WORDS: f32 = 4.5;
        for colours in [INK_ON_PAPER, PAPER_ON_INK] {
            let Colours { page, brushed, quiet, ground_of_a_box, chance_of_rain, paper, ink, .. } = colours;
            let words_and_their_grounds = [
                (brushed, page),
                (quiet, page),
                (chance_of_rain, page),
                (brushed, ground_of_a_box),
                (quiet, ground_of_a_box),
                (ink, paper),
                (paper, WARNING),
            ];
            for (words, ground) in words_and_their_grounds {
                let contrast = words.contrast(ground);
                assert!(contrast >= LEAST_CONTRAST_OF_WORDS, "{words:?} on {ground:?}: {contrast}");
            }
        }
    }

    #[test]
    fn the_sun_of_a_widget_can_be_seen_on_its_page() {
        const LEAST_CONTRAST_OF_A_MARK: f32 = 3.0;
        for Colours { sun, page, .. } in [INK_ON_PAPER, PAPER_ON_INK] {
            assert!(sun.contrast(page) >= LEAST_CONTRAST_OF_A_MARK, "{sun:?} on {page:?}");
        }
    }
}
