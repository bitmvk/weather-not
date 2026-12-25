use crate::ui::parts::style;
use rune::text::measure;
use rune::tok::TextStyle;
use rune::{Color, El, text};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub letters: f32,
    pub line: f32,
    pub weight: f32,
}

impl Size {
    pub const fn new(letters: f32, line: f32, weight: f32) -> Size {
        Size { letters, line, weight }
    }

    pub const fn weighing(self, weight: f32) -> Size {
        Size { weight, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letters {
    pub family: &'static str,
    pub times: f32,
}

impl Letters {
    pub fn say(self, words: impl Into<String>, size: Size, ink: impl Into<Color>) -> El {
        text(words.into()).font(self.style(size)).color(ink.into())
    }

    pub fn style(self, size: Size) -> TextStyle {
        TextStyle { line_height: self.height(size), ..style(self.family, size.letters * self.times, size.weight) }
    }

    pub fn tell(self, words: impl Into<String>, size: Size, ink: impl Into<Color>) -> El {
        self.say(words, size, ink).wrap().w_full()
    }

    pub fn height(self, size: Size) -> f32 {
        size.line * self.times
    }

    pub fn width(self, words: &str, size: Size) -> f32 {
        measure(words, &[], self.style(size), None).0
    }

    pub fn widest(self, words: impl IntoIterator<Item = String>, size: Size) -> f32 {
        words.into_iter().map(|words| self.width(&words, size).ceil()).fold(0.0, f32::max)
    }

    pub fn so_that_words_fit(self, words: &str, size: Size, width: f32) -> Size {
        let widest = words.split_whitespace().map(|word| self.width(word, size)).fold(1.0, f32::max);
        let times = (width / widest).min(1.0);
        Size { letters: size.letters * times, line: size.line * times, ..size }
    }

    pub fn tell_within(self, width: f32, words: impl Into<String>, size: Size, ink: impl Into<Color>) -> El {
        let words = words.into();
        let size = self.so_that_words_fit(&words, size, width);
        self.tell(words, size, ink)
    }
}
