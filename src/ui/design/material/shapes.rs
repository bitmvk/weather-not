use crate::ui::palette::Rgb;
use crate::ui::parts::small_drawing;
use crate::units::ZeroToOne;
use rune::{El, Shape};
use std::f32::consts::TAU;

const POINTS: usize = 180;

#[derive(Clone, Copy)]
pub struct Outline {
    lobes: f32,
    depth: ZeroToOne,
}

impl Outline {
    pub const COOKIE_OF_NINE: Outline = Outline { lobes: 9.0, depth: 0.045 };
    pub const COOKIE_OF_TWELVE: Outline = Outline { lobes: 12.0, depth: 0.04 };
    pub const CLOVER: Outline = Outline { lobes: 4.0, depth: 0.09 };

    pub fn around(self, [x, y]: [f32; 2], across: f32) -> Vec<[f32; 2]> {
        let Outline { lobes, depth } = self;
        let edge = |i: usize| {
            let turn = i as f32 / POINTS as f32 * TAU;
            let radius = across / 2.0 * (1.0 - depth + depth * (lobes * turn).cos());
            [x + radius * turn.sin(), y - radius * turn.cos()]
        };
        (0..POINTS).map(edge).collect()
    }
}

pub fn filled(outline: Outline, size: f32, color: Rgb) -> El {
    small_drawing(Shape::new().fill(outline.around([size / 2.0; 2], size), color.into()), [size, size])
}
