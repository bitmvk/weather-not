use crate::ui::palette::Rgb;
use rune::{El, Shape, canvas};
use std::f32::consts::TAU;

const POINTS: usize = 180;

pub fn edge_of_a_cookie(size: f32) -> Vec<[f32; 2]> {
    const BITES: f32 = 9.0;
    const DEPTH_OF_A_BITE: f32 = 0.045;
    let middle = size / 2.0;
    let edge = |i: usize| {
        let turn = i as f32 / POINTS as f32 * TAU;
        let radius = middle * (1.0 - DEPTH_OF_A_BITE + DEPTH_OF_A_BITE * (BITES * turn).cos());
        [middle + radius * turn.sin(), middle - radius * turn.cos()]
    };
    (0..POINTS).map(edge).collect()
}

pub fn cookie(size: f32, color: Rgb) -> El {
    canvas(Shape::new().fill(edge_of_a_cookie(size), color.into())).size(size, size)
}
