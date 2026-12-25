use crate::barry::{Conditions, Scene};
use crate::place::{Place, Zone};
use crate::report::Report;
use crate::ui::palette::{Rgb, rgb};
use crate::ui::tide::Tide;
use crate::units::UnixSeconds;
use crate::weather::sun::Daylight;
use crate::weather::{DAY as SECONDS_IN_A_DAY, Day, Hour, Sky};

const AT_NOON: f32 = 0.45;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Clear,
    Partly,
    Cloudy,
    Drizzle,
    Rain,
    Storm,
    Snow,
    Ice,
    Fog,
    Wind,
    Hot,
    Cold,
}

impl Weather {
    fn of(hour: &Hour) -> Weather {
        let the_dark_is_up_to_the_sight = false;
        match (Tide::of(hour, the_dark_is_up_to_the_sight), hour.sky) {
            (Tide::Rain, _) => Weather::Rain,
            (Tide::Drizzle, _) => Weather::Drizzle,
            (Tide::Storm, _) => Weather::Storm,
            (Tide::Snow, _) => Weather::Snow,
            (Tide::Ice, _) => Weather::Ice,
            (Tide::Wind, _) => Weather::Wind,
            (Tide::Heat, Sky::Clear | Sky::Partly) => Weather::Hot,
            (Tide::Cold, Sky::Clear | Sky::Partly) => Weather::Cold,
            (_, Sky::Fog) => Weather::Fog,
            (_, Sky::Clear) => Weather::Clear,
            (_, Sky::Partly) => Weather::Partly,
            _ => Weather::Cloudy,
        }
    }

    fn of_what_barry_talks_about(now: &Hour, scene: Scene) -> Weather {
        match (scene, Weather::of(now)) {
            (Scene::Storm, _) => Weather::Storm,
            (Scene::Snow, _) => Weather::Snow,
            (Scene::Ice, _) => Weather::Ice,
            (Scene::Rain, Weather::Drizzle) => Weather::Drizzle,
            (Scene::Rain, _) => Weather::Rain,
            (_, weather) => weather,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub weather: Weather,
    pub from_sunrise_to_sunset: f32,
    pub from_sunset_to_sunrise: f32,
    pub is_dark: bool,
}

impl Sight {
    pub fn under(conditions: &Conditions, place: &Place) -> Sight {
        let weather = Weather::of_what_barry_talks_about(&conditions.now, conditions.scene);
        Sight::at(place, &place.zone(), conditions.time, weather)
    }

    pub fn of_report(report: &Report) -> Sight {
        let weather = Weather::of_what_barry_talks_about(&report.now, report.scene);
        Sight::at(report.place, &report.zone, report.time, weather)
    }

    pub fn of_hour(report: &Report, hour: &Hour) -> Sight {
        Sight::at(report.place, &report.zone, hour.middle(), Weather::of(hour))
    }

    pub fn of_day(report: &Report, day: &Day) -> Sight {
        let nearest_to_noon = report.forecast.hour_nearest_to_noon(day).clone();
        let hour = Hour { sky: day.sky, temp: day.high, ..nearest_to_noon };
        Sight {
            weather: Weather::of(&hour),
            from_sunrise_to_sunset: AT_NOON,
            from_sunset_to_sunrise: 0.0,
            is_dark: false,
        }
    }

    fn at(place: &Place, zone: &Zone, time: UnixSeconds, weather: Weather) -> Sight {
        const DEGREES_BELOW_WHICH_THE_COLORS_ARE_THOSE_OF_THE_NIGHT: f32 = -4.0;
        const DUSK_ALL_DAY: f32 = 0.97;
        let midnight = zone.midnight(time);
        let from_midnight_to_midnight = (time - midnight) as f32 / SECONDS_IN_A_DAY as f32;
        let (from_sunrise_to_sunset, from_sunset_to_sunrise) = match place.daylight(midnight) {
            Daylight::Between { sunrise, sunset } => {
                let day = (sunset - sunrise).max(1) as f32;
                let night = SECONDS_IN_A_DAY as f32 - day;
                let last_sunset = if time > sunset { sunset } else { sunrise - night as i64 };
                ((time - sunrise) as f32 / day, ((time - last_sunset) as f32 / night.max(1.0)).clamp(0.0, 1.0))
            }
            Daylight::AllDay => (from_midnight_to_midnight, 0.0),
            Daylight::Never => (DUSK_ALL_DAY, from_midnight_to_midnight),
        };
        let is_dark = place.sun_at(time).degrees < DEGREES_BELOW_WHICH_THE_COLORS_ARE_THOSE_OF_THE_NIGHT;
        Sight { weather, from_sunrise_to_sunset, from_sunset_to_sunrise, is_dark }
    }

    pub fn sample(scene: Scene) -> Sight {
        let weather = match scene {
            Scene::Storm => Weather::Storm,
            Scene::Snow => Weather::Snow,
            Scene::Ice => Weather::Ice,
            Scene::Rain => Weather::Rain,
            Scene::RainLater | Scene::Cloudy => Weather::Cloudy,
            Scene::Fog => Weather::Fog,
            Scene::Wind => Weather::Wind,
            Scene::Hot => Weather::Hot,
            Scene::Cold => Weather::Cold,
            Scene::Sunny | Scene::Night => Weather::Clear,
        };
        Sight { weather, from_sunrise_to_sunset: AT_NOON, from_sunset_to_sunrise: 0.3, is_dark: scene == Scene::Night }
    }

    pub fn colors(&self) -> Colors {
        const DAWN_ENDS: f32 = 0.12;
        const MORNING_ENDS: f32 = 0.3;
        const DUSK_BEGINS: f32 = 0.88;
        let day = self.from_sunrise_to_sunset;
        match self.weather {
            Weather::Rain | Weather::Drizzle | Weather::Ice => RAIN,
            Weather::Storm => STORM,
            _ if self.is_dark => NIGHT,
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

    #[test]
    fn what_falls_from_the_sky_comes_before_the_heat_and_the_wind() {
        let weather = |sky, temp, wind| Weather::of(&Hour { sky, temp, feels: temp, wind, ..Hour::default() });
        assert_eq!(weather(Sky::Rain, 35.0, 60.0), Weather::Rain);
        assert_eq!(weather(Sky::Clear, 35.0, 60.0), Weather::Hot);
        assert_eq!(weather(Sky::Cloudy, 35.0, 10.0), Weather::Cloudy);
        assert_eq!(weather(Sky::Fog, 8.0, 60.0), Weather::Wind);
        assert_eq!(weather(Sky::Fog, 8.0, 5.0), Weather::Fog);
    }
}
