//! The colours of the sky, which follow the sun's height and the weather, and of the calm ground
//! under the forecast.

use crate::weather::{Hour, Sky};
use rune::Color;

/// A colour in sRGB, 0 to 1 per channel. Mixing these by hand matches what the design was drawn
/// with; `rune::Color` mixes in linear light, which comes out paler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub [f32; 3]);

pub const fn rgb(hex: u32) -> Rgb {
    let [_, r, g, b] = hex.to_be_bytes();
    Rgb([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0])
}

pub const WHITE: Rgb = rgb(0xFFFFFF);
pub const WATER: Rgb = rgb(0xCFEAFF);
/// Barry's pen on the map.
pub const YELLOW: Rgb = rgb(0xFFE27A);

impl Rgb {
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        Rgb(std::array::from_fn(|i| self.0[i] + (other.0[i] - self.0[i]) * t))
    }

    pub fn alpha(self, alpha: f32) -> Color {
        let [r, g, b] = self.0.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        Color::srgba_u8(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    /// The colour as one number, `0xRRGGBB`, which a shader can take apart again.
    pub fn packed(self) -> f32 {
        let [r, g, b] = self.0.map(|v| (v.clamp(0.0, 1.0) * 255.0).round());
        r * 65536.0 + g * 256.0 + b
    }

    /// Relative luminance, as WCAG defines it.
    fn luminance(self) -> f32 {
        let [r, g, b] = self.0.map(|v| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast(self, other: Rgb) -> f32 {
        let (a, b) = (self.luminance() + 0.05, other.luminance() + 0.05);
        a.max(b) / a.min(b)
    }

    /// Whichever of two inks reads better on this colour.
    pub fn ink(self, light: Rgb, dark: Rgb) -> Rgb {
        if self.contrast(light) >= self.contrast(dark) { light } else { dark }
    }
}

impl From<Rgb> for Color {
    fn from(color: Rgb) -> Color {
        color.alpha(1.0)
    }
}

/// The colour of a temperature, from violet frost to a red heat. All pale enough to read on every
/// ground.
pub fn heat(celsius: f32) -> Rgb {
    const STOPS: [(f32, Rgb); 9] = [
        (-15.0, rgb(0xB9A8FF)),
        (-6.0, rgb(0x93B4FF)),
        (2.0, rgb(0x7FCBF7)),
        (10.0, rgb(0x82DFCB)),
        (17.0, rgb(0xD3E59A)),
        (23.0, rgb(0xFFD884)),
        (29.0, rgb(0xFFB072)),
        (36.0, rgb(0xFF8C78)),
        (43.0, rgb(0xF87798)),
    ];
    let next = STOPS.partition_point(|&(t, _)| t <= celsius);
    match (next.checked_sub(1).map(|i| STOPS[i]), STOPS.get(next)) {
        (Some((a, from)), Some(&(b, to))) => from.mix(to, (celsius - a) / (b - a)),
        (Some((_, last)), None) => last,
        (None, _) => STOPS[0].1,
    }
}

/// The feel of an hour, which picks its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Clear,
    Hot,
    Grey,
    Fog,
    Snow,
    Storm,
}

/// A mood's colours. Pairs are morning and evening.
struct Ramp {
    night: u32,
    twilight: (u32, u32),
    /// The sun on the horizon.
    glow: (u32, u32),
    low: (u32, u32),
    high: u32,
    /// Light and dark ink for the headline.
    inks: (u32, u32),
    /// Below the hours: the week and the cards sit on this.
    foot: u32,
    /// Temperature bars in the week.
    bar: u32,
}

impl Mood {
    pub fn of(hour: &Hour) -> Mood {
        match hour.sky {
            Sky::Thunder => Mood::Storm,
            Sky::Fog => Mood::Fog,
            Sky::Snow | Sky::Ice => Mood::Snow,
            Sky::Rain | Sky::Drizzle | Sky::Cloudy => Mood::Grey,
            Sky::Clear | Sky::Partly if hour.temp >= 27.0 => Mood::Hot,
            Sky::Clear | Sky::Partly => Mood::Clear,
        }
    }

    fn ramp(self) -> Ramp {
        match self {
            Mood::Clear => Ramp {
                night: 0x141D45,
                twilight: (0x3D3B73, 0x3E3570),
                glow: (0xC98A78, 0xC9695A),
                low: (0x86B3D1, 0xDDA06B),
                high: 0x5E9CCB,
                inks: (0xE9F2FB, 0x15304A),
                foot: 0x1D3654,
                bar: 0xFFD98F,
            },
            Mood::Hot => Ramp {
                night: 0x1C2350,
                twilight: (0x4C3F74, 0x563868),
                glow: (0xC98A78, 0xC9695A),
                low: (0xE0B98C, 0xE6A66A),
                high: 0xE3B27C,
                inks: (0xFFE6CC, 0x63291F),
                foot: 0x4B2A3C,
                bar: 0xF3BD85,
            },
            Mood::Grey => Ramp {
                night: 0x141F42,
                twilight: (0x2B3B5C, 0x3A3F63),
                glow: (0x4C6078, 0x735C7A),
                low: (0x5D7485, 0x5F7082),
                high: 0x546D7E,
                inks: (0xDBE8EE, 0x1D2C38),
                foot: 0x26394A,
                bar: 0xDBE8EE,
            },
            Mood::Fog => Ramp {
                night: 0x222B3C,
                twilight: (0x3C4656, 0x434655),
                glow: (0x6F7480, 0x776F7C),
                low: (0x7A8791, 0x7D8590),
                high: 0x8B979E,
                inks: (0xE9EEF1, 0x202A33),
                foot: 0x2C3742,
                bar: 0xDDE4E8,
            },
            Mood::Snow => Ramp {
                night: 0x141D42,
                twilight: (0x212E5C, 0x253163),
                glow: (0x565D92, 0x565D92),
                low: (0x6675A8, 0x6675A8),
                high: 0x7C8FBE,
                inks: (0xE3EBFA, 0x18234A),
                foot: 0x111A38,
                bar: 0xC6D5EE,
            },
            Mood::Storm => Ramp {
                night: 0x10152C,
                twilight: (0x252C47, 0x2C2846),
                glow: (0x3F4460, 0x4F3F5F),
                low: (0x42506A, 0x474C68),
                high: 0x46566C,
                inks: (0xE1E4F6, 0x161A2E),
                foot: 0x1A2137,
                bar: 0xD8DCF2,
            },
        }
    }

    /// The sky's colour with the sun `height` degrees up.
    pub fn sky(self, (height, rising): (f32, bool)) -> Rgb {
        let ramp = self.ramp();
        let side = |(morning, evening): (u32, u32)| rgb(if rising { morning } else { evening });
        let stops = [
            (-14.0, rgb(ramp.night)),
            (-5.0, side(ramp.twilight)),
            (1.0, side(ramp.glow)),
            (11.0, side(ramp.low)),
            (32.0, rgb(ramp.high)),
        ];
        let next = stops.partition_point(|&(h, _)| h <= height);
        match (next.checked_sub(1).map(|i| stops[i]), stops.get(next)) {
            (Some((a, from)), Some(&(b, to))) => from.mix(to, (height - a) / (b - a)),
            (Some((_, last)), None) => last,
            (None, _) => stops[0].1,
        }
    }

    /// The headline's ink on this sky.
    pub fn ink(self, sky: Rgb) -> Rgb {
        let (light, dark) = self.ramp().inks;
        sky.ink(rgb(light), rgb(dark))
    }

    /// Under the hours: the light at the left edge, and the ground it falls on, which is darker at
    /// night. The light is the sky's colour, held back where white words would get hard to read.
    pub fn ground(self, sun: (f32, bool)) -> [Rgb; 2] {
        let dark = ((4.0 - sun.0) / 16.0).clamp(0.0, 1.0);
        let ground = self.foot().mix(rgb(self.ramp().night), 0.5 * dark);
        let light = |k: i32| ground.mix(self.sky(sun), 0.02 * k as f32);
        let bright = (0..=24).rev().find(|&k| light(k).contrast(WHITE) >= 5.5).unwrap_or(0);
        [light(bright), ground]
    }

    pub fn foot(self) -> Rgb {
        rgb(self.ramp().foot)
    }

    pub fn bar(self) -> Rgb {
        rgb(self.ramp().bar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOODS: [Mood; 6] = [Mood::Clear, Mood::Hot, Mood::Grey, Mood::Fog, Mood::Snow, Mood::Storm];

    #[test]
    fn everything_stays_readable() {
        for mood in MOODS {
            for height in -20..60 {
                for rising in [true, false] {
                    let sky = mood.sky((height as f32, rising));
                    let ink = mood.ink(sky).contrast(sky);
                    // The headline is huge, so it needs less.
                    assert!(ink >= 3.0, "{mood:?} {height} {rising}: ink {ink}");
                }
            }
            for height in -20..60 {
                let [light, ground] = mood.ground((height as f32, false));
                assert!(WHITE.contrast(light) >= 5.5 && WHITE.contrast(ground) > 9.0, "{mood:?} {height}");
                // The curve runs through the middle, where about half the light is left.
                let middle = ground.mix(light, 0.55);
                assert!((-30..50).all(|t| heat(t as f32).contrast(middle) > 3.0), "{mood:?} {height}");
            }
        }
    }

    #[test]
    fn blends_without_jumps() {
        for mood in MOODS {
            for step in -200..500 {
                let at = |k: i32| mood.sky((k as f32 / 10.0, true)).0;
                let (a, b) = (at(step), at(step + 1));
                assert!((0..3).all(|i| (a[i] - b[i]).abs() < 0.02));
            }
        }
    }
}
