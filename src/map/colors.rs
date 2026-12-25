use super::scale::{heat_part, rain_part, wind_part};
use super::{Kind, Style};
use crate::interpolation::lerp;
use crate::ui::palette::{Rgb, heat, rgb};

struct Stop {
    part: f32,
    color: Rgb,
    cover: f32,
}

fn stops<const N: usize>(part: impl Fn(f32) -> f32, stops: [(f32, u32, f32); N]) -> Vec<Stop> {
    stops.map(|(value, color, cover)| Stop { part: part(value), color: rgb(color), cover }).into()
}

fn rain_on_pale_land() -> Vec<Stop> {
    let mm_per_hour = [
        (0.08, 0x4B9FE8, 0.0),
        (0.2, 0x4B9FE8, 0.35),
        (0.6, 0x2F86DC, 0.6),
        (2.0, 0x1FA3A8, 0.72),
        (5.0, 0xF2B632, 0.82),
        (12.0, 0xF0703A, 0.86),
        (30.0, 0xE23660, 0.9),
    ];
    stops(rain_part, mm_per_hour)
}

fn rain_on_dark_land() -> Vec<Stop> {
    let mm_per_hour = [
        (0.08, 0x78BEF0, 0.0),
        (0.2, 0x78BEF0, 0.35),
        (0.6, 0x6EC3F0, 0.68),
        (2.0, 0x78E1E1, 0.84),
        (5.0, 0xFFE282, 0.92),
        (12.0, 0xFF8C5A, 0.96),
        (30.0, 0xFF5A78, 0.98),
    ];
    stops(rain_part, mm_per_hour)
}

fn temperature() -> Vec<Stop> {
    const COVER_OF_EVERY_DEGREE: f32 = 0.62;
    let every_second_degree = (-18..=46).step_by(2).map(|celsius| celsius as f32);
    every_second_degree.map(|t| Stop { part: heat_part(t), color: heat(t), cover: COVER_OF_EVERY_DEGREE }).collect()
}

fn wind() -> Vec<Stop> {
    let kmh = [
        (4.0, 0x5BA7D9, 0.0),
        (20.0, 0x5BA7D9, 0.35),
        (40.0, 0x6FD9C4, 0.55),
        (60.0, 0xFFE282, 0.68),
        (85.0, 0xFF9A62, 0.78),
        (120.0, 0xFF5A92, 0.86),
    ];
    stops(wind_part, kmh)
}

fn dry_to_wet_ground() -> Vec<Stop> {
    let humidity = [
        (0.2, 0x9C7B55, 0.62),
        (0.4, 0xAA9E70, 0.62),
        (0.6, 0x84AA8C, 0.62),
        (0.75, 0x4E9AA0, 0.64),
        (0.88, 0x3E78B0, 0.66),
        (1.0, 0x5454A8, 0.7),
    ];
    stops(|part| part, humidity)
}

fn clouds(style: Style) -> Vec<Stop> {
    let dark_on_pale_land = [(0.1, 0x8391A6, 0.0), (0.55, 0x8391A6, 0.4), (1.0, 0x67758C, 0.74)];
    let white_on_dark_land = [(0.1, 0xDDE7F2, 0.0), (0.55, 0xDDE7F2, 0.42), (1.0, 0xF4F8FC, 0.82)];
    stops(|part| part, if style.is_light() { dark_on_pale_land } else { white_on_dark_land })
}

pub type Paint = [f32; 4];

pub const COVER: usize = 3;

pub struct Ramp([Paint; Ramp::STEPS]);

impl Ramp {
    const STEPS: usize = 256;
    pub const LAST_STEP: f32 = (Ramp::STEPS - 1) as f32;

    pub fn of_map(kind: Kind, style: Style) -> Ramp {
        Ramp::through(&match kind {
            Kind::Rain if style.is_light() => rain_on_pale_land(),
            Kind::Rain => rain_on_dark_land(),
            Kind::Temperature | Kind::FeelsLike | Kind::DewPoint => temperature(),
            Kind::Wind | Kind::Gusts => wind(),
            Kind::Humidity => dry_to_wet_ground(),
        })
    }

    pub fn of_clouds(style: Style) -> Ramp {
        Ramp::through(&clouds(style))
    }

    fn through(stops: &[Stop]) -> Ramp {
        let at = |part: f32| {
            let next = stops.partition_point(|stop| stop.part <= part).clamp(1, stops.len() - 1);
            let (from, to) = (&stops[next - 1], &stops[next]);
            let along = ((part - from.part) / (to.part - from.part)).clamp(0.0, 1.0);
            let [r, g, b] = from.color.mix(to.color, along).0.map(|v| v * 255.0);
            [r, g, b, lerp(from.cover, to.cover, along)]
        };
        Ramp(std::array::from_fn(|step| at(step as f32 / Ramp::LAST_STEP)))
    }

    #[inline(always)]
    pub fn between_steps(&self, step: f32) -> Paint {
        let step = step.clamp(0.0, Ramp::LAST_STEP);
        let (low, part) = (step as usize, step.fract());
        let (from, to) = (self.0[low], self.0[(low + 1).min(Ramp::STEPS - 1)]);
        std::array::from_fn(|i| lerp(from[i], to[i], part))
    }
}

pub fn legend(kind: Kind, style: Style) -> impl Fn(f32) -> Rgb {
    let (ramp, land) = (Ramp::of_map(kind, style), style.land());
    move |part| {
        let [r, g, b, cover] = ramp.0[(part.clamp(0.0, 1.0) * Ramp::LAST_STEP) as usize];
        land.mix(Rgb([r, g, b].map(|v| v / 255.0)), cover)
    }
}
