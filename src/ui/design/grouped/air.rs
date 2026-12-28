use crate::ui::palette::{Mood, Rgb, rgb};
use crate::ui::sky;
use crate::weather::sun::SunHeight;

pub const WEATHER_IS_GONE_AFTER: f32 = 200.0;

pub struct Climate<const N: usize> {
    pub clear: [u32; N],
    pub hot: [u32; N],
    pub grey: [u32; N],
    pub fog: [u32; N],
    pub snow: [u32; N],
    pub storm: [u32; N],
    pub sun_on_the_horizon: [u32; N],
    pub night: [u32; N],
}

impl<const N: usize> Climate<N> {
    pub fn under(&self, look: &sky::Look) -> [Rgb; N] {
        let shows_the_sky_itself = matches!(look.mood, Mood::Clear | Mood::Hot);
        let [most_of_the_horizon, most_of_the_night] = if shows_the_sky_itself { [0.9, 1.0] } else { [0.35, 0.6] };
        let SunHeight { degrees, .. } = look.sun;
        let horizon = (1.0 - (degrees + 1.0).abs() / 9.0).clamp(0.0, 1.0) * most_of_the_horizon;
        let night = ((-degrees - 3.0) / 8.0).clamp(0.0, 1.0) * most_of_the_night;
        let by_day = match look.mood {
            Mood::Clear => self.clear,
            Mood::Hot => self.hot,
            Mood::Grey => self.grey,
            Mood::Fog => self.fog,
            Mood::Snow => self.snow,
            Mood::Storm => self.storm,
        };
        std::array::from_fn(|i| {
            rgb(by_day[i]).mix(rgb(self.sun_on_the_horizon[i]), horizon).mix(rgb(self.night[i]), night)
        })
    }
}
