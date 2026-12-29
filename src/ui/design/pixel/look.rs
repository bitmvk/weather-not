use super::colors::{Colors, Mode, Palette};
use super::dots::Raster;
use super::lettering::Letters;
use super::number::Number;
use crate::ui::app::State;
use crate::ui::design::sight::Sight;
use crate::ui::palette::Rgb;
use rune::{Cx, El, el};

pub const SIDE: f32 = 22.0;

#[derive(Clone, Copy)]
pub struct Look {
    pub width: f32,
    pub raster: Raster,
    pub mode: Mode,
    pub colors: Colors,
    landscape: Colors,
}

impl Look {
    pub fn new(s: &State, cx: &Cx<State>, sight: &Sight) -> Look {
        let (mode, palette) = (Mode::of(s.appearance_on_screen()), Palette::under(sight));
        Look {
            width: cx.window_size().0,
            raster: Raster::new(cx.env().scale),
            mode,
            colors: palette.page(mode),
            landscape: palette.landscape,
        }
    }

    pub fn between_the_sides(self) -> f32 {
        self.width - 2.0 * SIDE
    }

    pub fn letters(self) -> Letters {
        Letters::Dots { pixels_per_point: self.raster.pixels_per_point }
    }

    pub fn big(self, words: impl Into<String>, size: f32, ink: Rgb) -> El {
        self.letters().write(words, size, ink)
    }

    pub fn line_on_the_landscape(self, words: impl Into<String>) -> El {
        const SIZE: f32 = 28.0;
        const EDGE_IN_HALF_DOTS: [[f32; 2]; 6] =
            [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0], [1.0, 1.0], [2.0, 2.0]];
        let (half_a_dot, ground) = (self.raster.dot * 0.5, self.landscape.ground().into());
        let words = self.big(words, SIZE, self.landscape.ink());
        EDGE_IN_HALF_DOTS
            .into_iter()
            .fold(words, |words, [x, y]| words.text_shadow(x * half_a_dot, y * half_a_dot, 0.0, ground))
    }

    pub fn heading(self, words: &str) -> El {
        let words = self.big(words, 28.0, self.colors.ink()).wrap().w_full();
        el().w_full().px(SIDE).pt(30.0).pb(10.0).child(words)
    }

    pub fn number(self, top: f32, tall: f32) -> Number {
        const LEAST_ROUND_CORNER: f32 = 8.0;
        const LETTERS_SO_ALL_ARE_AS_LARGE: usize = 4;
        let below_the_camera = top.max(LEAST_ROUND_CORNER) + 10.0;
        let high = ((tall - below_the_camera) / self.raster.dot * 0.155).clamp(16.0, 34.0);
        let left_top = [SIDE, below_the_camera].map(|points| self.raster.dots_to_cover(points) as i32);
        let room = self.raster.dots_to_cover(self.width) as f32 * 0.6;
        Number::fitting(left_top, high, room, LETTERS_SO_ALL_ARE_AS_LARGE)
    }
}
