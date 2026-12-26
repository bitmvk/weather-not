use crate::ui::design::sight::{Sight, Weather};
use crate::ui::palette::{Rgb, rgb};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors(pub [Rgb; 4]);

impl Colors {
    const fn from_dark_to_light([ground, deep, quiet, ink]: [u32; 4]) -> Colors {
        Colors([rgb(ground), rgb(deep), rgb(quiet), rgb(ink)])
    }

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

    pub fn under(sight: &Sight) -> Colors {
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

pub const DAWN: Colors = Colors::from_dark_to_light([0x232A4A, 0xC04E58, 0xF59A76, 0xFDEBC8]);
pub const MORNING: Colors = Colors::from_dark_to_light([0x123F47, 0x1A868A, 0x86CDBC, 0xFBEFCF]);
pub const DAY: Colors = Colors::from_dark_to_light([0x0E3A4C, 0x1173AB, 0x79C4CC, 0xFCF3D9]);
pub const DUSK: Colors = Colors::from_dark_to_light([0x2A171F, 0xA63228, 0xF0913A, 0xFBE09A]);
pub const NIGHT: Colors = Colors::from_dark_to_light([0x0B1030, 0x36438C, 0x8191D2, 0xF2ECD0]);
pub const RAIN: Colors = Colors::from_dark_to_light([0x13212B, 0x36555F, 0x86A39C, 0xEBE7CB]);
pub const STORM: Colors = Colors::from_dark_to_light([0x151A2B, 0x4B4E7D, 0x9294B8, 0xF0EBCF]);
pub const SNOW: Colors = Colors::from_dark_to_light([0x1F2F4A, 0x5B7BAB, 0xB3CDE0, 0xFFFFFF]);
pub const HOT: Colors = Colors::from_dark_to_light([0x3B1420, 0xC93F2C, 0xF7A541, 0xFFF0B8]);
pub const FOG: Colors = Colors::from_dark_to_light([0x26333A, 0x647D80, 0xB3BEB2, 0xF2EEDB]);
pub const WIND: Colors = Colors::from_dark_to_light([0x17362F, 0x3F7A5F, 0xA9C48A, 0xF6F0CF]);
pub const CLOUDY: Colors = Colors::from_dark_to_light([0x1C2B3A, 0x4B6A82, 0x9FB4BD, 0xF1ECD6]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_is_read_can_be_read() {
        for colors in [DAWN, MORNING, DAY, DUSK, NIGHT, RAIN, STORM, SNOW, HOT, FOG, WIND, CLOUDY] {
            let Colors([ground, deep, quiet, ink]) = colors;
            assert!(ink.contrast(ground) >= 7.0 && quiet.contrast(ground) >= 4.5, "{colors:?}");
            assert!(deep.contrast(ground) >= 1.9, "{colors:?}");
        }
    }
}
