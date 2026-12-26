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
pub const QUIET_ON_INK: Rgb = rgb(0xC0BFBB);
pub const WARNING: Rgb = rgb(0x9C3118);
pub const BRUSH: Brush = Brush::ROUGH;
pub const BRUSH_NEAR_WORDS: Brush = Brush::ROUGH_NEAR_WORDS;
pub const CALM_BRUSH: Brush = Brush::CALM;
pub const MARGIN: f32 = 8.0;
pub const PADDING: f32 = 14.0;

pub const NUMBER: Size = Size::new(112.0, 100.0, 400.0);
pub const HEADLINE: Size = Size::new(45.0, 43.0, 400.0);
pub const TITLE: Size = Size::new(34.0, 38.0, 400.0);
pub const BODY: Size = Size::new(17.0, 23.0, 500.0);
pub const REMARK: Size = Size::new(16.0, 22.0, 500.0);
pub const CAPTION: Size = Size::new(15.0, 20.0, 500.0);

#[derive(Clone, Copy)]
pub struct Look {
    pub width: f32,
    pub poster: Letters,
    pub book: Letters,
    pub caption: Letters,
}

impl Look {
    pub fn new(cx: &Cx<State>) -> Look {
        Look::with_letters(cx.window_size().0, times_the_letters(cx))
    }

    pub fn with_letters(width: f32, times: f32) -> Look {
        let letters = |family| Letters { family, times };
        Look {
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
        Look::with_letters(self.width, self.book.times.min(LARGEST_LETTERS))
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

    pub fn title_and_remark(&self, title: &str, remark: Option<&str>) -> El {
        let within = self.within_a_card();
        self.card(title, PAPER)
            .child(self.poster.tell_within(within, title, TITLE, INK))
            .children(remark.map(|words| self.caption.tell_in_even_lines(within, words, REMARK, INK)))
    }

    pub fn note(&self, words: impl Into<String>) -> El {
        self.book.tell(words, CAPTION, QUIET_ON_INK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_readable_on_everything_they_are_printed_on() {
        const LEAST_CONTRAST_OF_WORDS: f32 = 4.5;
        for (words, ground) in [(INK, PAPER), (PAPER, INK), (QUIET_ON_INK, INK), (PAPER, WARNING)] {
            let contrast = words.contrast(ground);
            assert!(contrast >= LEAST_CONTRAST_OF_WORDS, "{words:?} on {ground:?}: {contrast}");
        }
    }
}
