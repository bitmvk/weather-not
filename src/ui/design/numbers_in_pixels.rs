use crate::ui::palette::Rgb;
use std::sync::OnceLock;

pub const LEAST_NUMBER: f32 = -400.0;
const WORTH_OF_OPACITY: f32 = 1400.0;
const WORTH_OF_RED: f32 = 5.6;

pub const CONSTANTS: [(&str, f32); 3] =
    [("LEAST_NUMBER", LEAST_NUMBER), ("WORTH_OF_OPACITY", WORTH_OF_OPACITY), ("WORTH_OF_RED", WORTH_OF_RED)];

pub fn number(value: f32) -> [u8; 4] {
    let worth_of_a_level = WORTH_OF_OPACITY / f32::from(u8::MAX);
    let opacity = ((value - LEAST_NUMBER) / worth_of_a_level) as u8;
    let rest = value - LEAST_NUMBER - f32::from(opacity) * worth_of_a_level;
    let red = light_of_levels().partition_point(|light| WORTH_OF_RED * light <= rest).saturating_sub(1);
    [red as u8, 0, 0, opacity]
}

pub fn light_of_levels() -> &'static [f32; 256] {
    static LIGHT: OnceLock<[f32; 256]> = OnceLock::new();
    LIGHT.get_or_init(|| std::array::from_fn(|level| Rgb([level as f32 / f32::from(u8::MAX); 3]).linear()[0]))
}

pub struct Samples {
    pub count: usize,
    pub tall: f32,
}

impl Samples {
    pub fn between(&self) -> f32 {
        self.tall / (self.count - 1) as f32
    }

    pub fn numbers(&self, x: impl Fn(f32) -> f32) -> Vec<u8> {
        (0..self.count).flat_map(|i| number(x(i as f32 * self.between()))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texel_holds_a_height_to_a_tenth_of_a_point_on_a_phone_that_is_half_a_level_off_in_its_colours() {
        for (i, levels_off) in (0..9000).flat_map(|i| [-0.5, 0.0, 0.5].map(|levels| (i, levels))) {
            let value = LEAST_NUMBER + i as f32 * 0.111;
            let [red, _, _, opacity] = number(value);
            let level = ((f32::from(red) + levels_off) / 255.0).clamp(0.0, 1.0);
            let light = Rgb([level; 3]).linear()[0];
            let read = f32::from(opacity) / 255.0 * WORTH_OF_OPACITY + light * WORTH_OF_RED + LEAST_NUMBER;
            assert!((read - value).abs() < 0.1, "{value} {read}");
        }
    }
}
