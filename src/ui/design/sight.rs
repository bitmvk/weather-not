use crate::barry::{Conditions, Scene};
use crate::interpolation::smoothstep;
use crate::place::{Place, Zone};
use crate::report::Report;
use crate::ui::sky;
use crate::ui::tide::Tide;
use crate::ui::widget::Widget;
use crate::units::{UnixSeconds, ZeroToOne};
use crate::weather::sun::Daylight;
use crate::weather::{DAY as SECONDS_IN_A_DAY, Day, Forecast, Hour, Sky};
use std::f32::consts::PI;

const AT_NOON: f32 = 0.45;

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
    pub fn is_cloudless(self) -> bool {
        matches!(self, Weather::Clear | Weather::Hot | Weather::Cold)
    }

    pub fn is_fair(self) -> bool {
        self.is_cloudless() || self == Weather::Partly
    }

    pub fn shows_an_open_sky(self) -> bool {
        self.is_fair() || self == Weather::Wind
    }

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

    pub fn of_day(forecast: &Forecast, day: &Day) -> Sight {
        let nearest_to_noon = forecast.hour_nearest_to_noon(day).clone();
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

    pub fn height_of_the_sun(&self) -> ZeroToOne {
        (self.from_sunrise_to_sunset.clamp(0.0, 1.0) * PI).sin().max(0.0).sqrt()
    }

    pub fn warmth_of_the_evening(&self) -> ZeroToOne {
        const SHARE_OF_THE_DAY: f32 = 0.14;
        const THROUGH_CLOUDS: f32 = 0.25;
        let from_the_horizon = self.from_sunrise_to_sunset.min(1.0 - self.from_sunrise_to_sunset).max(0.0);
        let warmth = 1.0 - smoothstep((from_the_horizon / SHARE_OF_THE_DAY).min(1.0));
        match self.weather {
            _ if self.is_dark => 0.0,
            weather if weather.shows_an_open_sky() => warmth,
            _ => warmth * THROUGH_CLOUDS,
        }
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
}

pub struct WeatherInSight<'a>(Option<(&'a Place, Conditions)>);

impl<'a> WeatherInSight<'a> {
    pub const NONE: WeatherInSight<'static> = WeatherInSight(None);
    const SCENE_WITHOUT_WEATHER: Scene = Scene::Night;

    pub fn over(place: Option<&'a Place>, forecast: Option<&Forecast>, time: UnixSeconds) -> WeatherInSight<'a> {
        WeatherInSight(place.zip(forecast).map(|(place, forecast)| (place, Conditions::over(place, forecast, time))))
    }

    pub fn of_a_widget(widget: &'a Widget) -> WeatherInSight<'a> {
        WeatherInSight::over(widget.place.as_ref(), widget.forecast.as_deref(), widget.now)
    }

    pub fn is_unknown(&self) -> bool {
        self.0.is_none()
    }

    pub fn sight(&self) -> Sight {
        match &self.0 {
            Some((place, conditions)) => Sight::under(conditions, place),
            None => Sight::sample(Self::SCENE_WITHOUT_WEATHER),
        }
    }

    pub fn sky(&self) -> sky::Look {
        match &self.0 {
            Some((_, Conditions { now, scene, sun, .. })) => sky::Look::of(now, *scene, *sun),
            None => sky::Look::sample(Self::SCENE_WITHOUT_WEATHER),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
