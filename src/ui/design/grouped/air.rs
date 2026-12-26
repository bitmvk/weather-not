use crate::barry::Scene;
use crate::ui::app::State;
use crate::ui::palette::{Mood, Rgb, rgb};
use crate::ui::sky;
use crate::weather::sun::SunHeight;
use rune::{Cx, El, Live, ScrollPos, Tx};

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

pub fn sky_over(s: &State) -> sky::Look {
    s.look().unwrap_or_else(|| sky::Look::sample(Scene::Night))
}

pub struct WeatherBehindAPage {
    pub share_in_sight: Live<f32>,
    pub share_of_the_bar_over_the_page: Live<f32>,
    is_gone: bool,
}

impl Default for WeatherBehindAPage {
    fn default() -> WeatherBehindAPage {
        WeatherBehindAPage {
            share_in_sight: Live::new(1.0),
            share_of_the_bar_over_the_page: Live::new(0.0),
            is_gone: false,
        }
    }
}

#[derive(Default)]
pub struct WeatherBehindEveryPage {
    pub weather_of_home: WeatherBehindAPage,
    pub weather_of_the_day: WeatherBehindAPage,
}

impl WeatherBehindAPage {
    pub fn moves(&self, cx: &Cx<State>, is_covered: bool) -> bool {
        !self.is_gone && !is_covered && !cx.is_reduced_motion()
    }
}

pub type FindTheWeather = fn(&mut State) -> &mut WeatherBehindAPage;

pub fn weather_that_leaves_as_the_page_scrolls(scroll: El, weather: FindTheWeather) -> El {
    const GONE_AFTER: f32 = 200.0;
    const THE_BAR_IS_THERE_AFTER: f32 = 24.0;
    scroll.on_scroll_offset_state(move |s: &mut State, at: ScrollPos, tx: &mut Tx| {
        let weather = weather(s);
        let share = (1.0 - at.offset[1] / GONE_AFTER).clamp(0.0, 1.0);
        weather.share_in_sight.set(share);
        weather.share_of_the_bar_over_the_page.set((at.offset[1] / THE_BAR_IS_THERE_AFTER).clamp(0.0, 1.0));
        let is_gone = share == 0.0;
        if std::mem::replace(&mut weather.is_gone, is_gone) == is_gone {
            tx.live_only();
        }
    })
}
