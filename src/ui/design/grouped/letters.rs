use crate::ui::parts::style;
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
        let mut style = style(self.family, size.letters * self.times, size.weight);
        style.line_height = self.height(size);
        text(words.into()).font(style).color(ink.into())
    }

    pub fn tell(self, words: impl Into<String>, size: Size, ink: impl Into<Color>) -> El {
        self.say(words, size, ink).wrap().w_full()
    }

    pub fn height(self, size: Size) -> f32 {
        size.line * self.times
    }
}
