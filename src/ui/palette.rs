use crate::interpolation::lerp;
use crate::units::Celsius;
use crate::weather::sun::SunHeight;
use crate::weather::{Hour, Sky};
use rune::Color;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub [f32; 3]);

pub const fn rgb(hex: u32) -> Rgb {
    let [_, r, g, b] = hex.to_be_bytes();
    Rgb([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0])
}

pub const WHITE: Rgb = rgb(0xFFFFFF);
pub const WATER: Rgb = rgb(0xCFEAFF);

impl Rgb {
    pub fn mix(self, other: Rgb, t: f32) -> Rgb {
        Rgb(std::array::from_fn(|i| lerp(self.0[i], other.0[i], t)))
    }

    pub fn bytes(self) -> [u8; 3] {
        self.0.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    pub fn alpha(self, alpha: f32) -> Color {
        let [r, g, b] = self.bytes();
        Color::srgba_u8(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    pub fn as_one_number_for_a_shader(self) -> f32 {
        let [r, g, b] = self.bytes().map(f32::from);
        r * 65536.0 + g * 256.0 + b
    }

    pub fn with_its_hue_nearer_to(self, other: Rgb) -> Rgb {
        const SHARE_OF_THE_WAY: f32 = 0.5;
        const FARTHEST: f32 = 28.0 * PI / 180.0;
        const LEAST_CHROMA_WITH_A_HUE: f32 = 0.02;
        let (own, towards) = (Lch::from(self), Lch::from(other));
        if own.chroma < LEAST_CHROMA_WITH_A_HUE || towards.chroma < LEAST_CHROMA_WITH_A_HUE {
            return self;
        }
        let the_short_way = (towards.hue - own.hue + PI).rem_euclid(TAU) - PI;
        let turn = (the_short_way * SHARE_OF_THE_WAY).clamp(-FARTHEST, FARTHEST);
        Rgb::from(Lch { hue: own.hue + turn, ..own })
    }

    fn luminance_of_wcag(self) -> f32 {
        let [r, g, b] = self.0.map(|v| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn linear(self) -> [f32; 3] {
        self.0.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) })
    }

    pub fn from_linear(light: [f32; 3]) -> Rgb {
        let encoded = |v: f32| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        Rgb(light.map(|v| encoded(v.clamp(0.0, 1.0))))
    }

    pub fn contrast(self, other: Rgb) -> f32 {
        let (a, b) = (self.luminance_of_wcag() + 0.05, other.luminance_of_wcag() + 0.05);
        a.max(b) / a.min(b)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lch {
    pub lightness: f32,
    pub chroma: f32,
    pub hue: f32,
}

impl From<Rgb> for Lch {
    fn from(color: Rgb) -> Lch {
        let [r, g, b] = color.linear();
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        let lightness = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
        let from_green_to_red = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
        let from_blue_to_yellow = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
        Lch {
            lightness,
            chroma: from_green_to_red.hypot(from_blue_to_yellow),
            hue: from_blue_to_yellow.atan2(from_green_to_red),
        }
    }
}

impl From<Lch> for Rgb {
    fn from(Lch { lightness, chroma, hue }: Lch) -> Rgb {
        let (from_green_to_red, from_blue_to_yellow) = (chroma * hue.cos(), chroma * hue.sin());
        let l = (lightness + 0.396_337_78 * from_green_to_red + 0.215_803_76 * from_blue_to_yellow).powi(3);
        let m = (lightness - 0.105_561_346 * from_green_to_red - 0.063_854_17 * from_blue_to_yellow).powi(3);
        let s = (lightness - 0.089_484_18 * from_green_to_red - 1.291_485_5 * from_blue_to_yellow).powi(3);
        let linear = [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ];
        Rgb::from_linear(linear)
    }
}

fn mix_between_stops(stops: &[(f32, Rgb)], at: f32) -> Rgb {
    let next = stops.partition_point(|&(start, _)| start <= at);
    match (next.checked_sub(1).map(|i| stops[i]), stops.get(next)) {
        (Some((a, from)), Some(&(b, to))) => from.mix(to, (at - a) / (b - a)),
        (Some((_, last)), None) => last,
        (None, _) => stops[0].1,
    }
}

impl From<Rgb> for Color {
    fn from(color: Rgb) -> Color {
        color.alpha(1.0)
    }
}

pub fn heat(temperature: Celsius) -> Rgb {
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
    mix_between_stops(&STOPS, temperature)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Clear,
    Hot,
    Grey,
    Fog,
    Snow,
    Storm,
}

struct Ramp {
    night: u32,
    twilight: (u32, u32),
    sun_on_the_horizon: (u32, u32),
    low_sun: (u32, u32),
    high_sun: u32,
    headline_inks: (u32, u32),
    ground_below_the_hours: u32,
    temperature_bars: u32,
}

const HOT_FROM: Celsius = 27.0;
const LEAST_CONTRAST_OF_WHITE_WORDS: f32 = 5.5;

impl Mood {
    pub fn of(hour: &Hour) -> Mood {
        match hour.sky {
            Sky::Thunder => Mood::Storm,
            Sky::Fog => Mood::Fog,
            Sky::Snow | Sky::Ice => Mood::Snow,
            Sky::Rain | Sky::Drizzle | Sky::Cloudy => Mood::Grey,
            Sky::Clear | Sky::Partly if hour.temp >= HOT_FROM => Mood::Hot,
            Sky::Clear | Sky::Partly => Mood::Clear,
        }
    }

    fn ramp(self) -> Ramp {
        match self {
            Mood::Clear => Ramp {
                night: 0x141D45,
                twilight: (0x3D3B73, 0x3E3570),
                sun_on_the_horizon: (0xC98A78, 0xC9695A),
                low_sun: (0x86B3D1, 0xDDA06B),
                high_sun: 0x5E9CCB,
                headline_inks: (0xE9F2FB, 0x15304A),
                ground_below_the_hours: 0x1D3654,
                temperature_bars: 0xFFD98F,
            },
            Mood::Hot => Ramp {
                night: 0x1C2350,
                twilight: (0x4C3F74, 0x563868),
                sun_on_the_horizon: (0xC98A78, 0xC9695A),
                low_sun: (0xE0B98C, 0xE6A66A),
                high_sun: 0xE3B27C,
                headline_inks: (0xFFE6CC, 0x63291F),
                ground_below_the_hours: 0x4B2A3C,
                temperature_bars: 0xF3BD85,
            },
            Mood::Grey => Ramp {
                night: 0x141F42,
                twilight: (0x2B3B5C, 0x3A3F63),
                sun_on_the_horizon: (0x4C6078, 0x735C7A),
                low_sun: (0x5D7485, 0x5F7082),
                high_sun: 0x546D7E,
                headline_inks: (0xDBE8EE, 0x1D2C38),
                ground_below_the_hours: 0x26394A,
                temperature_bars: 0xDBE8EE,
            },
            Mood::Fog => Ramp {
                night: 0x222B3C,
                twilight: (0x3C4656, 0x434655),
                sun_on_the_horizon: (0x6F7480, 0x776F7C),
                low_sun: (0x7A8791, 0x7D8590),
                high_sun: 0x8B979E,
                headline_inks: (0xE9EEF1, 0x202A33),
                ground_below_the_hours: 0x2C3742,
                temperature_bars: 0xDDE4E8,
            },
            Mood::Snow => Ramp {
                night: 0x141D42,
                twilight: (0x212E5C, 0x253163),
                sun_on_the_horizon: (0x565D92, 0x565D92),
                low_sun: (0x6675A8, 0x6675A8),
                high_sun: 0x7C8FBE,
                headline_inks: (0xE3EBFA, 0x18234A),
                ground_below_the_hours: 0x111A38,
                temperature_bars: 0xC6D5EE,
            },
            Mood::Storm => Ramp {
                night: 0x10152C,
                twilight: (0x252C47, 0x2C2846),
                sun_on_the_horizon: (0x3F4460, 0x4F3F5F),
                low_sun: (0x42506A, 0x474C68),
                high_sun: 0x46566C,
                headline_inks: (0xE1E4F6, 0x161A2E),
                ground_below_the_hours: 0x1A2137,
                temperature_bars: 0xD8DCF2,
            },
        }
    }

    pub fn sky(self, SunHeight { degrees, is_climbing }: SunHeight) -> Rgb {
        let ramp = self.ramp();
        let side = |(morning, evening)| rgb(if is_climbing { morning } else { evening });
        let stops = [
            (-14.0, rgb(ramp.night)),
            (-5.0, side(ramp.twilight)),
            (1.0, side(ramp.sun_on_the_horizon)),
            (11.0, side(ramp.low_sun)),
            (32.0, rgb(ramp.high_sun)),
        ];
        mix_between_stops(&stops, degrees)
    }

    pub fn ink(self, sky: Rgb) -> Rgb {
        let (light, dark) = self.ramp().headline_inks;
        let (light, dark) = (rgb(light), rgb(dark));
        if sky.contrast(light) >= sky.contrast(dark) { light } else { dark }
    }

    pub fn light_and_ground_under_the_hours(self, sun: SunHeight) -> [Rgb; 2] {
        let dark = ((4.0 - sun.degrees) / 16.0).clamp(0.0, 1.0);
        let ground = self.foot().mix(rgb(self.ramp().night), 0.5 * dark);
        let light = |k: i32| ground.mix(self.sky(sun), 0.02 * k as f32);
        let is_readable = |k: &i32| light(*k).contrast(WHITE) >= LEAST_CONTRAST_OF_WHITE_WORDS;
        let brightest = (0..=24).rev().find(is_readable).unwrap_or(0);
        [light(brightest), ground]
    }

    pub fn foot(self) -> Rgb {
        rgb(self.ramp().ground_below_the_hours)
    }

    pub fn bar(self) -> Rgb {
        rgb(self.ramp().temperature_bars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOODS: [Mood; 6] = [Mood::Clear, Mood::Hot, Mood::Grey, Mood::Fog, Mood::Snow, Mood::Storm];

    #[test]
    fn everything_stays_readable() {
        const LEAST_CONTRAST_OF_A_HUGE_HEADLINE: f32 = 3.0;
        const LIGHT_LEFT_WHERE_THE_CURVE_RUNS: f32 = 0.55;
        for mood in MOODS {
            for height in -20..60 {
                for rising in [true, false] {
                    let sky = mood.sky(SunHeight { degrees: height as f32, is_climbing: rising });
                    let ink = mood.ink(sky).contrast(sky);
                    assert!(ink >= LEAST_CONTRAST_OF_A_HUGE_HEADLINE, "{mood:?} {height} {rising}: ink {ink}");
                }
            }
            for height in -20..60 {
                let [light, ground] =
                    mood.light_and_ground_under_the_hours(SunHeight { degrees: height as f32, is_climbing: false });
                assert!(
                    WHITE.contrast(light) >= LEAST_CONTRAST_OF_WHITE_WORDS && WHITE.contrast(ground) > 9.0,
                    "{mood:?} {height}"
                );
                let middle = ground.mix(light, LIGHT_LEFT_WHERE_THE_CURVE_RUNS);
                assert!((-30..50).all(|t| heat(t as f32).contrast(middle) > 3.0), "{mood:?} {height}");
            }
        }
    }

    #[test]
    fn a_hue_moves_towards_another_and_the_lightness_stays() {
        let (blue, purple, grey) = (rgb(0xA9D5FF), rgb(0x6750A4), rgb(0x808080));
        let (before, after, goal) =
            (Lch::from(blue), Lch::from(blue.with_its_hue_nearer_to(purple)), Lch::from(purple));
        assert!((after.hue - goal.hue).abs() < (before.hue - goal.hue).abs());
        assert!((after.lightness - before.lightness).abs() < 0.03);
        assert_eq!(blue.with_its_hue_nearer_to(grey), blue);
        assert_eq!(Rgb::from(Lch::from(purple)).bytes(), purple.bytes());
    }

    #[test]
    fn mixes_in_srgb_and_not_in_paler_linear_light() {
        assert_eq!(rgb(0x000000).mix(WHITE, 0.5), Rgb([0.5; 3]));
    }

    #[test]
    fn blends_without_jumps() {
        for mood in MOODS {
            for step in -200..500 {
                let at = |k: i32| mood.sky(SunHeight { degrees: k as f32 / 10.0, is_climbing: true }).0;
                let (a, b) = (at(step), at(step + 1));
                assert!((0..3).all(|i| (a[i] - b[i]).abs() < 0.02));
            }
        }
    }
}
