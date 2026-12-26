use crate::interpolation::{lerp, smoothstep};
use crate::ui::palette::Rgb;
use crate::ui::shader::{Parameters, Source};
use rune::{El, ImageFilter, Pixels, el};
use std::sync::OnceLock;

pub const STOPS: usize = 7;
pub const SIDE: usize = 256;
pub const TEXELS_IN_A_POINT: f32 = 2.5;
pub const STRENGTH: f32 = 0.11;

static PAPER: Source = Source::new(
    include_str!("paper.wgsl"),
    &[("STOPS", STOPS as f32), ("SIDE", SIDE as f32), ("TEXELS_IN_A_POINT", TEXELS_IN_A_POINT), ("STRENGTH", STRENGTH)],
);

pub fn paper(from_left_to_right: &[Rgb; STOPS]) -> El {
    let colors: Vec<f32> = from_left_to_right.iter().flat_map(|color| color.0).collect();
    el().fill(from_left_to_right[STOPS / 2].into())
        .image_filter(ImageFilter::Nearest)
        .shader(Parameters::default().with("COLORS", &colors).of(&PAPER).texture(&fibres()))
}

pub fn fibres() -> Pixels {
    static FIBRES: OnceLock<Pixels> = OnceLock::new();
    FIBRES.get_or_init(pressed_into_the_paper).clone()
}

fn pressed_into_the_paper() -> Pixels {
    const WAVES_AND_SHARES: [(usize, f32); 3] = [(24, 0.5), (64, 0.32), (128, 0.18)];
    const TOWARDS_THE_LIGHT: usize = 1;
    const STEEPNESS: f32 = 2.4;
    let heights: Vec<f32> = (0..SIDE * SIDE)
        .map(|i| {
            let at = [i % SIDE, i / SIDE];
            WAVES_AND_SHARES.iter().map(|&(waves, share)| share * bump(at, waves)).sum()
        })
        .collect();
    let height = |x: usize, y: usize| heights[(y % SIDE) * SIDE + x % SIDE];
    let level = |i: usize| {
        let (x, y) = (i % SIDE, i / SIDE);
        let slope = height(x, y) - height(x + TOWARDS_THE_LIGHT, y + TOWARDS_THE_LIGHT);
        ((0.5 + STEEPNESS * slope).clamp(0.0, 1.0) * f32::from(u8::MAX)) as u8
    };
    Pixels::from_rgba(SIDE as u32, SIDE as u32, (0..SIDE * SIDE).flat_map(|i| [0, 0, 0, level(i)]).collect())
}

fn bump([x, y]: [usize; 2], waves: usize) -> f32 {
    let at = |v: usize| v as f32 * waves as f32 / SIDE as f32;
    let (x, y) = (at(x), at(y));
    let corner = |right: usize, down: usize| chance((x as usize + right) % waves, (y as usize + down) % waves);
    let (u, v) = (smoothstep(x.fract()), smoothstep(y.fract()));
    lerp(lerp(corner(0, 0), corner(1, 0), u), lerp(corner(0, 1), corner(1, 1), u), v)
}

fn chance(x: usize, y: usize) -> f32 {
    let mixed = (x as u32).wrapping_mul(374_761_393).wrapping_add((y as u32).wrapping_mul(668_265_263));
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
    ((mixed ^ (mixed >> 16)) >> 8) as f32 / 16_777_216.0
}
