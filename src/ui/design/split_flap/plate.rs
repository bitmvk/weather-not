use crate::ui::palette::{Rgb, rgb};
use crate::ui::parts::{family, style};
use rune::tok::TextStyle;
use rune::{Color, El, el, text};

pub const BETWEEN_PLATES: f32 = 2.0;
pub const WIDTH_OF_A_FLAP_FOR_EACH_POINT: f32 = 0.62;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Dark,
    Light,
    Signal,
    Likely,
    Blank,
    BlankOnLight,
    Card,
    Fact,
    Nothing,
    Lit,
    Alarm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    White,
    Signal,
    Black,
}

impl Ink {
    pub const ALL: [Ink; 3] = [Ink::White, Ink::Signal, Ink::Black];

    pub fn rgb(self) -> Rgb {
        match self {
            Ink::White => rgb(0xF4F4F2),
            Ink::Signal => rgb(0xFF6A3D),
            Ink::Black => rgb(0x101011),
        }
    }

    pub fn color(self) -> Color {
        self.rgb().into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Left(f32),
    Middle,
    Right(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letters {
    pub size: f32,
    pub weight: f32,
}

impl Letters {
    pub const fn new(size: f32, weight: f32) -> Letters {
        Letters { size, weight }
    }

    pub fn width_of_a_flap(self) -> f32 {
        self.size * WIDTH_OF_A_FLAP_FOR_EACH_POINT
    }

    pub fn times(self, times: f32) -> Letters {
        Letters { size: self.size * times, ..self }
    }

    fn style(self) -> TextStyle {
        const SET_AS_TIGHT_AS_INTER_TIGHT: f32 = -0.022;
        TextStyle { tracking: self.size * SET_AS_TIGHT_AS_INTER_TIGHT, ..style(family::ONE_UI, self.size, self.weight) }
    }

    pub fn width_of(self, words: &str) -> f32 {
        rune::text::measure(words, &[], self.style(), None).0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub words: String,
    pub letters: Letters,
    pub side: Side,
    pub from_the_middle: f32,
    pub is_quiet: bool,
}

impl Words {
    pub fn new(words: impl Into<String>, letters: Letters, side: Side) -> Words {
        Words { words: words.into(), letters, side, from_the_middle: 0.0, is_quiet: false }
    }

    pub fn lower_by(self, points: f32) -> Words {
        Words { from_the_middle: points, ..self }
    }

    pub fn quiet(self) -> Words {
        Words { is_quiet: true, ..self }
    }

    pub fn reach(&self, plate: &Plate) -> [f32; 2] {
        let wide = self.letters.width_of(&self.words);
        let left = match self.side {
            Side::Left(from) => from,
            Side::Middle => (plate.wide - wide) / 2.0,
            Side::Right(from) => plate.wide - from - wide,
        };
        [plate.x + left, plate.x + left + wide]
    }

    pub fn view(&self, plate: &Plate, [top, tall]: [f32; 2], ink: Color) -> El {
        const SPACE_FOR_ROUNDING: f32 = 1.0;
        let [left, right] = self.reach(plate);
        self.view_as_wide_as(right - left + SPACE_FOR_ROUNDING, tall, ink).absolute(left, top + self.from_the_middle)
    }

    pub fn view_as_wide_as(&self, wide: f32, tall: f32, ink: Color) -> El {
        const QUIET: f32 = 0.78;
        let style = TextStyle { line_height: tall, ..self.letters.style() };
        let ink = if self.is_quiet { ink.alpha(QUIET) } else { ink };
        el().size(wide, tall).child(text(self.words.clone()).font(style).color(ink).truncate())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plate {
    pub x: f32,
    pub wide: f32,
    pub tone: Tone,
    pub ink: Ink,
    pub words: Vec<Words>,
    pub is_cut_into_strips: bool,
}

impl Plate {
    pub fn new(x: f32, wide: f32, tone: Tone) -> Plate {
        let ink = match tone {
            Tone::Light | Tone::Card | Tone::BlankOnLight => Ink::Black,
            _ => Ink::White,
        };
        Plate { x, wide, tone, ink, words: Vec::new(), is_cut_into_strips: false }
    }

    pub fn saying(mut self, words: Words) -> Plate {
        self.words.push(words);
        self
    }

    pub fn in_ink(self, ink: Ink) -> Plate {
        Plate { ink, ..self }
    }

    pub fn in_strips(self) -> Plate {
        Plate { is_cut_into_strips: true, ..self }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: String,
    pub y: f32,
    pub tall: f32,
    pub plates: Vec<Plate>,
}

impl Row {
    pub fn touches(&self, other: &Row) -> bool {
        self.y < other.y + other.tall && other.y < self.y + self.tall
    }
}
