use super::dots::{DARKEST, LIGHTEST, Tone};
use crate::appearance::Appearance;
use crate::ui::design::sight::{Sight, Weather};
use crate::ui::palette::{Rgb, rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Light,
    Dark,
}

impl Mode {
    pub fn of(appearance: Appearance) -> Mode {
        if appearance.is_dark { Mode::Dark } else { Mode::Light }
    }

    pub fn tone_of_the_page(self) -> Tone {
        match self {
            Mode::Light => LIGHTEST,
            Mode::Dark => DARKEST,
        }
    }

    pub fn ink_of_the_picked_hour(self) -> Rgb {
        const NEARLY_WHITE: Rgb = rgb(0xFFFDF0);
        const NEARLY_BLACK: Rgb = rgb(0x0B1020);
        match self {
            Mode::Light => NEARLY_BLACK,
            Mode::Dark => NEARLY_WHITE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors(pub [Rgb; 4]);

impl Colors {
    pub fn ground(self) -> Rgb {
        self.0[0]
    }

    pub fn deep(self) -> Rgb {
        self.0[1]
    }

    pub fn quiet(self) -> Rgb {
        self.0[2]
    }

    pub fn ink(self) -> Rgb {
        self.0[3]
    }

    pub fn ground_of_a_box(self) -> Rgb {
        const SHARE_OF_THE_DEEP: f32 = 0.3;
        self.ground().mix(self.deep(), SHARE_OF_THE_DEEP)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub landscape: Colors,
    pale_page: Colors,
}

impl Palette {
    const fn new([darkest, dark, light, lightest]: [u32; 4], [deep, quiet]: [u32; 2]) -> Palette {
        Palette {
            landscape: Colors([rgb(darkest), rgb(dark), rgb(light), rgb(lightest)]),
            pale_page: Colors([rgb(lightest), rgb(deep), rgb(quiet), rgb(darkest)]),
        }
    }

    pub fn has_a_pale_sky(self) -> bool {
        self == FOG
    }

    pub fn page(self, mode: Mode) -> Colors {
        match mode {
            Mode::Light => self.pale_page,
            Mode::Dark => self.landscape,
        }
    }

    pub fn under(sight: &Sight) -> Palette {
        const DAWN_ENDS: f32 = 0.12;
        const MORNING_ENDS: f32 = 0.3;
        const DUSK_BEGINS: f32 = 0.88;
        let day = sight.from_sunrise_to_sunset;
        match sight.weather {
            Weather::Rain | Weather::Drizzle | Weather::Ice => RAIN,
            Weather::Storm => STORM,
            _ if sight.is_dark => NIGHT,
            Weather::Snow | Weather::Cold => SNOW,
            Weather::Hot => HOT,
            Weather::Wind => WIND,
            Weather::Cloudy => CLOUDY,
            _ if day < DAWN_ENDS => DAWN,
            _ if day > DUSK_BEGINS => DUSK,
            Weather::Fog => FOG,
            _ if day < MORNING_ENDS => MORNING,
            Weather::Clear | Weather::Partly => DAY,
        }
    }
}

const DAWN: Palette = Palette::new([0x232A4A, 0xC04E58, 0xF59A76, 0xFDEBC8], [0xF59A76, 0xA33A43]);
const MORNING: Palette = Palette::new([0x123F47, 0x1A868A, 0x86CDBC, 0xFBEFCF], [0x75C6B2, 0x156B6F]);
const DAY: Palette = Palette::new([0x0E3A4C, 0x1173AB, 0x79C4CC, 0xFCF3D9], [0x79C4CC, 0x0F689A]);
const DUSK: Palette = Palette::new([0x2A171F, 0xA63228, 0xF0913A, 0xFBE09A], [0xF0933E, 0x9F3026]);
const NIGHT: Palette = Palette::new([0x0B1030, 0x36438C, 0x8191D2, 0xF2ECD0], [0x9BA7DB, 0x36438C]);
const RAIN: Palette = Palette::new([0x13212B, 0x36555F, 0x86A39C, 0xEBE7CB], [0x96AFA9, 0x36555F]);
const STORM: Palette = Palette::new([0x151A2B, 0x4B4E7D, 0x9294B8, 0xF0EBCF], [0xA6A7C5, 0x4B4E7D]);
const SNOW: Palette = Palette::new([0x1F2F4A, 0x5B7BAB, 0xB3CDE0, 0xFFFFFF], [0xAAC7DC, 0x4E6B98]);
const HOT: Palette = Palette::new([0x3B1420, 0xC93F2C, 0xF7A541, 0xFFF0B8], [0xF7A541, 0xAE3726]);
const FOG: Palette = Palette::new([0x26333A, 0x647D80, 0xB3BEB2, 0xF2EEDB], [0xACB8AB, 0x4F6366]);
const WIND: Palette = Palette::new([0x17362F, 0x3F7A5F, 0xA9C48A, 0xF6F0CF], [0xA3C082, 0x376A52]);
const CLOUDY: Palette = Palette::new([0x1C2B3A, 0x4B6A82, 0x9FB4BD, 0xF1ECD6], [0x9FB4BD, 0x456278]);

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Palette; 12] = [DAWN, MORNING, DAY, DUSK, NIGHT, RAIN, STORM, SNOW, HOT, FOG, WIND, CLOUDY];

    #[test]
    fn everything_that_is_read_can_be_read() {
        for (palette, mode) in ALL.into_iter().flat_map(|palette| [(palette, Mode::Light), (palette, Mode::Dark)]) {
            let colors = palette.page(mode);
            let Colors([ground, deep, quiet, ink]) = colors;
            assert!(ink.contrast(ground) >= 7.0 && quiet.contrast(ground) >= 4.5, "{mode:?} {colors:?}");
            assert!(deep.contrast(ground) >= 1.7, "{mode:?} {colors:?}");
            assert!(quiet.contrast(colors.ground_of_a_box()) >= 4.5, "{mode:?} {colors:?}");
        }
    }

    #[test]
    fn words_on_a_pale_page_can_be_read_where_the_light_of_any_hour_falls() {
        for page in ALL.map(|palette| palette.page(Mode::Light)) {
            for hour in ALL.map(|palette| palette.page(Mode::Light)) {
                for ink in [page.ink(), Mode::Light.ink_of_the_picked_hour()] {
                    assert!(ink.contrast(hour.deep()) >= 4.5, "{page:?} {hour:?}");
                }
            }
        }
    }
}
