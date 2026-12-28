use crate::interpolation::neighbours_and_part_between;
use crate::ui::palette::Lch;
use crate::ui::palette::{Rgb, rgb};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

pub use platform::{of_the_phone, on_change};

pub type Tone = f32;

const TONES_ANDROID_GIVES: [Tone; 13] = [100.0, 99.0, 95.0, 90.0, 80.0, 70.0, 60.0, 50.0, 40.0, 30.0, 20.0, 10.0, 0.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TonalPalette([Rgb; TONES_ANDROID_GIVES.len()]);

impl TonalPalette {
    const fn new(hexes: [u32; TONES_ANDROID_GIVES.len()]) -> TonalPalette {
        let mut colours = [rgb(0); TONES_ANDROID_GIVES.len()];
        let mut i = 0;
        while i < hexes.len() {
            colours[i] = rgb(hexes[i]);
            i += 1;
        }
        TonalPalette(colours)
    }

    pub fn at(&self, tone: Tone) -> Rgb {
        let by_darkness: [(f32, Rgb); TONES_ANDROID_GIVES.len()] =
            std::array::from_fn(|i| (100.0 - TONES_ANDROID_GIVES[i], self.0[i]));
        let (lighter, darker, part) = neighbours_and_part_between(&by_darkness, |stop| stop.0, 100.0 - tone);
        lighter.1.mix(darker.1, part)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palettes {
    pub primary: TonalPalette,
    pub secondary: TonalPalette,
    pub tertiary: TonalPalette,
    pub neutral: TonalPalette,
    pub neutral_variant: TonalPalette,
}

pub const PALETTES_BEFORE_ANDROID_12: Palettes = Palettes {
    primary: TonalPalette::new([
        0xFFFFFF, 0xFFFBFE, 0xF6EDFF, 0xEADDFF, 0xD0BCFF, 0xB69DF8, 0x9A82DB, 0x7F67BE, 0x6750A4, 0x4F378B, 0x381E72,
        0x21005D, 0x000000,
    ]),
    secondary: TonalPalette::new([
        0xFFFFFF, 0xFFFBFE, 0xF6EDFF, 0xE8DEF8, 0xCCC2DC, 0xB0A7C0, 0x958DA5, 0x7A7289, 0x625B71, 0x4A4458, 0x332D41,
        0x1D192B, 0x000000,
    ]),
    tertiary: TonalPalette::new([
        0xFFFFFF, 0xFFFBFA, 0xFFECF1, 0xFFD8E4, 0xEFB8C8, 0xD29DAC, 0xB58392, 0x986977, 0x7D5260, 0x633B48, 0x492532,
        0x31111D, 0x000000,
    ]),
    neutral: TonalPalette::new([
        0xFFFFFF, 0xFFFBFF, 0xF5EFF7, 0xE6E0E9, 0xCAC5CD, 0xAEA9B1, 0x938F96, 0x79767D, 0x605D64, 0x48464C, 0x322F35,
        0x1D1B20, 0x000000,
    ]),
    neutral_variant: TonalPalette::new([
        0xFFFFFF, 0xFFFBFE, 0xF5EEFA, 0xE7E0EC, 0xCAC4D0, 0xAEA9B4, 0x938F99, 0x79747E, 0x605D66, 0x49454F, 0x322F37,
        0x1D1A22, 0x000000,
    ]),
};

impl Palettes {
    pub fn sample(wallpaper: Rgb) -> Palettes {
        const HUE_OF_THE_TERTIARY: f32 = PI / 3.0;
        let Lch { hue, chroma, .. } = Lch::from(wallpaper);
        let palette = |share_of_the_chroma: f32, turn: f32| {
            TonalPalette(TONES_ANDROID_GIVES.map(|tone| {
                let lightness = if tone == 0.0 { 0.0 } else { (tone + 16.0) / 116.0 };
                let room_for_chroma = (4.0 * lightness * (1.0 - lightness)).sqrt();
                Lch { lightness, chroma: chroma * share_of_the_chroma * room_for_chroma, hue: hue + turn }.into()
            }))
        };
        Palettes {
            primary: palette(1.0, 0.0),
            secondary: palette(0.35, 0.0),
            tertiary: palette(0.6, HUE_OF_THE_TERTIARY),
            neutral: palette(0.06, 0.0),
            neutral_variant: palette(0.12, 0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Appearance {
    pub is_dark: bool,
    pub palettes: Palettes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LightOrDark {
    #[default]
    LikeThePhone,
    Light,
    Dark,
}

impl LightOrDark {
    pub const ALL: [LightOrDark; 3] = [LightOrDark::LikeThePhone, LightOrDark::Light, LightOrDark::Dark];

    pub fn name(self) -> &'static str {
        match self {
            LightOrDark::LikeThePhone => "Phone",
            LightOrDark::Light => "Light",
            LightOrDark::Dark => "Dark",
        }
    }

    pub fn over(self, of_the_phone: Appearance) -> Appearance {
        let is_dark = match self {
            LightOrDark::LikeThePhone => of_the_phone.is_dark,
            LightOrDark::Light => false,
            LightOrDark::Dark => true,
        };
        Appearance { is_dark, ..of_the_phone }
    }
}

const UNTIL_THE_PHONE_SAYS: Appearance = Appearance { is_dark: false, palettes: PALETTES_BEFORE_ANDROID_12 };

#[cfg(any(target_os = "android", test))]
impl Appearance {
    const PALETTES: usize = 5;

    fn reported(is_dark: bool, argb_of_every_tone_from_android_12_on: &[i32]) -> Appearance {
        let (palettes, _) = argb_of_every_tone_from_android_12_on.as_chunks::<{ TONES_ANDROID_GIVES.len() }>();
        let palettes = <&[_; Self::PALETTES]>::try_from(palettes).map_or(PALETTES_BEFORE_ANDROID_12, |palettes| {
            const WITHOUT_ALPHA: u32 = 0xFFFFFF;
            let [primary, secondary, tertiary, neutral, neutral_variant] =
                palettes.map(|argb| TonalPalette::new(argb.map(|argb| argb as u32 & WITHOUT_ALPHA)));
            Palettes { primary, secondary, tertiary, neutral, neutral_variant }
        });
        Appearance { is_dark, palettes }
    }
}

#[cfg(target_os = "android")]
pub mod platform {
    use super::{Appearance, UNTIL_THE_PHONE_SAYS};
    use jni::JNIEnv;
    use jni::objects::{JIntArray, JObject};
    use jni::sys::jboolean;
    use std::sync::{Mutex, PoisonError};

    struct Phone {
        appearance: Appearance,
        listener: Option<Box<dyn Fn(Appearance) + Send>>,
    }

    static PHONE: Mutex<Phone> = Mutex::new(Phone { appearance: UNTIL_THE_PHONE_SAYS, listener: None });

    pub fn of_the_phone() -> Appearance {
        PHONE.lock().unwrap_or_else(PoisonError::into_inner).appearance
    }

    pub fn on_change(listener: impl Fn(Appearance) + Send + 'static) {
        PHONE.lock().unwrap_or_else(PoisonError::into_inner).listener = Some(Box::new(listener));
    }

    fn phone_looks_like(appearance: Appearance) {
        let mut phone = PHONE.lock().unwrap_or_else(PoisonError::into_inner);
        let is_news = std::mem::replace(&mut phone.appearance, appearance) != appearance;
        if let Some(listener) = phone.listener.as_ref().filter(|_| is_news) {
            listener(appearance);
        }
    }

    pub fn read(env: &JNIEnv, is_dark: jboolean, tones: &JIntArray) -> jni::errors::Result<Appearance> {
        let mut argb = vec![0; env.get_array_length(tones)? as usize];
        env.get_int_array_region(tones, 0, &mut argb)?;
        Ok(Appearance::reported(is_dark != 0, &argb))
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_io_github_bitmvk_weathernot_Appearance_tellTheApp(
        env: JNIEnv,
        _appearance: JObject,
        is_dark: jboolean,
        tones: JIntArray,
    ) {
        let exception_that_kotlin_sees_when_this_returns = read(&env, is_dark, &tones);
        if let Ok(appearance) = exception_that_kotlin_sees_when_this_returns {
            phone_looks_like(appearance);
        }
    }
}

#[cfg(not(target_os = "android"))]
mod platform {
    use super::{Appearance, UNTIL_THE_PHONE_SAYS};

    pub fn of_the_phone() -> Appearance {
        UNTIL_THE_PHONE_SAYS
    }

    pub fn on_change(_listener: impl Fn(Appearance) + Send + 'static) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tones_between_those_android_gives_match_the_ones_google_publishes() {
        let published = [
            (98.0, 0xFEF7FF),
            (96.0, 0xF7F2FA),
            (94.0, 0xF3EDF7),
            (92.0, 0xECE6F0),
            (24.0, 0x3B383E),
            (22.0, 0x36343B),
            (17.0, 0x2B2930),
            (12.0, 0x211F26),
            (6.0, 0x141218),
        ];
        for (tone, hex) in published {
            let ours = PALETTES_BEFORE_ANDROID_12.neutral.at(tone).bytes();
            let apart = ours.iter().zip(rgb(hex).bytes()).map(|(a, b)| a.abs_diff(b)).max();
            assert!(apart <= Some(5), "tone {tone}: {ours:?} and {:?}", rgb(hex).bytes());
        }
        assert_eq!(PALETTES_BEFORE_ANDROID_12.primary.at(40.0), rgb(0x6750A4));
    }

    #[test]
    fn colours_come_from_the_phone_or_from_google_if_it_has_none() {
        assert_eq!(Appearance::reported(true, &[]).palettes, PALETTES_BEFORE_ANDROID_12);
        let opaque = |i: usize| (0xFF00_0000_u32 | i as u32) as i32;
        let all: Vec<i32> = (0..Appearance::PALETTES * TONES_ANDROID_GIVES.len()).map(opaque).collect();
        let Palettes { primary, neutral_variant, .. } = Appearance::reported(false, &all).palettes;
        assert_eq!((primary.at(100.0), primary.at(0.0)), (rgb(0), rgb(12)));
        assert_eq!((neutral_variant.at(100.0), neutral_variant.at(0.0)), (rgb(52), rgb(64)));
    }
}
