//! Teletext: the pages of text that televisions had. Eight pure colours on black, forty letters to a
//! row, pictures out of blocks, and nothing that moves.

mod pages;
mod picture;
mod widget;

use super::Design;
use crate::ui::palette::{Mood, Rgb, rgb};
use crate::ui::parts::family;
use crate::ui::theme::{Theme, WholeColours};
use rune::tok::TextStyle;
use rune::{El, col, el, row, text};

const BLACK: Rgb = rgb(0x000000);
const RED: Rgb = rgb(0xFF0000);
const GREEN: Rgb = rgb(0x00FF00);
const YELLOW: Rgb = rgb(0xFFFF00);
const BLUE: Rgb = rgb(0x0000FF);
const CYAN: Rgb = rgb(0x00FFFF);
const WHITE: Rgb = rgb(0xFFFFFF);

pub const DESIGN: Design = Design {
    id: "teletext",
    name: "Teletext",
    about: "Page 100 of an old television. Print only.",
    theme,
    home: pages::home,
    bar: pages::bar,
    day: pages::day,
    line: pages::line,
    widget: widget::view,
    is_handwritten: false,
};

fn theme(_: Mood) -> Theme {
    Theme {
        page: BLACK,
        bar_and_cities: BLACK,
        panel_over_the_map: BLACK,
        ink: WHITE,
        picked: YELLOW,
        ink_on_picked: BLACK,
        font: family::TELETEXT_NARROW,
        roundness: 0.0,
        colours_instead_of_shades: Some(WholeColours { quiet_words: CYAN, box_ground: BLUE }),
    }
}

/// The page has forty columns. All that is written stands on them.
#[derive(Clone, Copy)]
struct Grid {
    /// How wide a letter is, in points.
    letter: f32,
}

impl Grid {
    fn new(width: f32) -> Grid {
        Grid { letter: width / 40.0 }
    }

    /// Columns in points.
    fn x(self, columns: f32) -> f32 {
        columns * self.letter
    }

    fn style(self, font: &'static str, size: f32) -> TextStyle {
        crate::ui::parts::style(font, size, 400.0)
    }

    /// Plain letters.
    fn say(self, words: impl Into<String>, ink: Rgb) -> El {
        text(words.into()).font(self.style(family::TELETEXT, self.letter / 0.6)).color(ink.into())
    }

    /// Letters twice as tall.
    fn tall(self, words: impl Into<String>, ink: Rgb) -> El {
        let size = self.letter / 0.3;
        let style = TextStyle { line_height: size, ..self.style(family::TELETEXT_TALL, size) };
        text(words.into()).font(style).color(ink.into())
    }

    /// Letters this many times as tall and as wide.
    fn big(self, words: impl Into<String>, times: f32, ink: Rgb) -> El {
        let size = self.letter / 0.6 * times;
        let style = TextStyle { line_height: size * 1.05, ..self.style(family::TELETEXT, size) };
        text(words.into()).font(style).color(ink.into())
    }

    /// Words of any length, between the first and the last column.
    fn tell(self, words: impl Into<String>, ink: Rgb) -> El {
        col().w_full().px(self.letter).child(self.say(words, ink).wrap().w_full())
    }

    /// Something in the middle of a row, from a column on.
    fn from(self, column: f32, child: El) -> El {
        row().pin(Some(self.x(column)), Some(0.0), None, Some(0.0)).items_center().child(child)
    }

    /// The same, but ending at a column.
    fn to(self, column: f32, child: El) -> El {
        row().pin(None, Some(0.0), Some(self.x(40.0 - column)), Some(0.0)).items_center().child(child)
    }

    /// The bar over a part of the page, with its page number.
    fn band(self, title: &str, number: usize, ground: Rgb, ink: Rgb) -> El {
        el().w_full()
            .h(36.0)
            .fill(ground.into())
            .child(self.from(1.0, self.tall(title, ink)))
            .child(self.to(39.0, self.say(number.to_string(), ink)))
    }
}
