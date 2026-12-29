use super::palette::{Mood, Paper, Rgb, WATER, rgb};
use super::shader::{Parameters, Source};
use crate::barry::Scene;
use crate::place::Place;
use crate::report::Report;
use crate::units::ZeroToOne;
use crate::weather::sun::SunHeight;
use crate::weather::{Day, Forecast, Hour, Sky};
use rune::{Color, El, Live, el};

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub mood: Mood,
    pub sky: Rgb,
    pub ink: Rgb,
    pub drops: Drops,
    pub sun: SunHeight,
    pub effects: Effects,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drops {
    pub streaks: Rgb,
    pub pool: Rgb,
}

impl Drops {
    const PALE: Drops = Drops { streaks: Rgb([0.84, 0.92, 0.97]), pool: WATER };
    const DEEP: Drops = Drops { streaks: rgb(0x35597A), pool: rgb(0x3E8BC6) };
}

pub struct SoftSky<'a> {
    pub from_the_top: [Rgb; 3],
    pub share_in_sight: &'a Live<f32>,
    pub below_the_clock: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effects {
    pub sun: ZeroToOne,
    pub stars: ZeroToOne,
    pub cloud: ZeroToOne,
    pub rain: ZeroToOne,
    pub snow: ZeroToOne,
    pub fog: ZeroToOne,
    pub wind: ZeroToOne,
    pub lightning: ZeroToOne,
    pub slant_of_the_rain: f32,
    heat: ZeroToOne,
}

fn one_if(is_so: bool) -> ZeroToOne {
    if is_so { 1.0 } else { 0.0 }
}

impl Effects {
    fn of(now: &Hour, scene: Scene, mood: Mood, sun: SunHeight) -> Effects {
        let is_bright = matches!(mood, Mood::Clear | Mood::Hot);
        let is_up = ((sun.degrees + 2.0) / 8.0).clamp(0.0, 1.0);
        let is_far_down = ((-sun.degrees - 4.0) / 6.0).clamp(0.0, 1.0);
        let cloud = now.cloud.unwrap_or(if is_bright { 0.3 } else { 0.9 });
        let is_raining = matches!(scene, Scene::Rain | Scene::Storm | Scene::Ice);
        let push_to_the_left_by_wind_from_the_east =
            now.wind_from.to_radians().sin() * (now.wind / 45.0).min(1.0) * 0.45;
        Effects {
            sun: one_if(is_bright) * is_up,
            stars: one_if(is_bright) * is_far_down,
            cloud: if is_bright { cloud * 0.5 } else { cloud },
            rain: one_if(is_raining) * (0.55 + (now.water / 4.0).min(0.45)),
            snow: match scene {
                Scene::Snow => 1.0,
                Scene::Ice => 0.5,
                _ => 0.0,
            },
            fog: one_if(mood == Mood::Fog),
            wind: one_if(scene == Scene::Wind).max(((now.wind - 28.0) / 25.0).clamp(0.0, 0.7)),
            lightning: one_if(scene == Scene::Storm),
            slant_of_the_rain: push_to_the_left_by_wind_from_the_east,
            heat: one_if(mood == Mood::Hot),
        }
    }
}

impl Look {
    pub fn of_report(report: &Report) -> Look {
        Look::of(&report.now, report.scene, report.sun)
    }

    pub fn of_day(place: &Place, forecast: &Forecast, day: &Day) -> Look {
        let hours = forecast.hours_of(day);
        let nearest = forecast.hour_nearest_to_noon(day);
        let water = if day.sky.is_wet() { hours.iter().map(|h| h.water).fold(0.0, f32::max) } else { 0.0 };
        let hour =
            Hour { sky: day.sky, temp: day.high, water, wind: day.wind, wind_from: day.wind_from, ..nearest.clone() };
        let is_dark_at_noon = false;
        let scene = Scene::most_noteworthy(&hour, std::slice::from_ref(&hour), is_dark_at_noon);
        Look::of(&hour, scene, place.sun_at(day.noon()))
    }

    pub fn of(now: &Hour, scene: Scene, sun: SunHeight) -> Look {
        let mood = match (scene, Mood::of(now)) {
            (Scene::Rain, Mood::Clear) => Mood::Grey,
            (Scene::Storm, _) => Mood::Storm,
            (Scene::Snow | Scene::Ice, _) => Mood::Snow,
            (_, mood) => mood,
        };
        Look::over_dark_paper(mood, sun, Effects::of(now, scene, mood, sun))
    }

    fn over_dark_paper(mood: Mood, sun: SunHeight, effects: Effects) -> Look {
        let sky = mood.sky(sun, Paper::Dark);
        Look { mood, sky, ink: mood.ink(sky), drops: Drops::PALE, sun, effects }
    }

    pub fn over(self, paper: Paper) -> Look {
        match paper {
            Paper::Dark => Look::over_dark_paper(self.mood, self.sun, self.effects),
            Paper::Light => {
                let sky = self.mood.sky(self.sun, Paper::Light);
                let ink = self.mood.ink_for_small_words(sky);
                let look = Look { sky, ink, ..self };
                Look { drops: if look.is_dark() { Drops::PALE } else { Drops::DEEP }, ..look }
            }
        }
    }

    pub fn is_dark(&self) -> bool {
        self.ink.contrast(rgb(0)) >= self.sky.contrast(rgb(0))
    }

    pub fn sample(scene: Scene) -> Look {
        let (sky, temp, water, sun_height) = match scene {
            Scene::Storm => (Sky::Thunder, 17.0, 3.0, 25.0),
            Scene::Snow => (Sky::Snow, -3.0, 1.0, 2.0),
            Scene::Ice => (Sky::Ice, 0.0, 1.0, 3.0),
            Scene::Rain => (Sky::Rain, 9.0, 1.5, 25.0),
            Scene::RainLater => (Sky::Cloudy, 14.0, 0.0, 14.0),
            Scene::Fog => (Sky::Fog, 6.0, 0.0, 20.0),
            Scene::Wind => (Sky::Cloudy, 11.0, 0.0, 20.0),
            Scene::Hot => (Sky::Clear, 36.0, 0.0, 40.0),
            Scene::Cold => (Sky::Clear, -9.0, 0.0, 6.0),
            Scene::Sunny => (Sky::Clear, 21.0, 0.0, 40.0),
            Scene::Night => (Sky::Clear, 12.0, 0.0, -30.0),
            Scene::Cloudy => (Sky::Cloudy, 14.0, 0.0, 30.0),
        };
        let wind = if scene == Scene::Wind { 60.0 } else { 14.0 };
        let now = Hour { sky, temp, water, wind, wind_from: 250.0, ..Hour::default() };
        Look::of(&now, scene, SunHeight { degrees: sun_height, is_climbing: true })
    }

    #[cfg(test)]
    pub fn sample_under(scene: Scene, sun: SunHeight) -> Look {
        let Look { mood, effects, .. } = Look::sample(scene);
        Look::over_dark_paper(mood, sun, effects)
    }

    pub fn has_the_moon_out(&self) -> bool {
        self.effects.stars > 0.0 || (self.sun.is_down() && matches!(self.mood, Mood::Clear | Mood::Hot))
    }

    pub fn wrong_guess_that_barry_crosses_out(&self) -> &'static str {
        match self.mood {
            Mood::Clear | Mood::Hot => "Mild",
            Mood::Snow => "Fresh",
            _ => "Sunny",
        }
    }

    pub fn draw(&self, is_moving: bool) -> El {
        let whole = |all: Parameters| all.with("SHARE_IN_SIGHT", &[1.0]).with("BELOW_THE_CLOCK", &[0.0]);
        self.draw_on([self.sky; 3], 0.0, whole, is_moving)
    }

    pub fn draw_in_soft_colours(&self, behind: SoftSky, is_moving: bool) -> El {
        let SoftSky { from_the_top, share_in_sight, below_the_clock } = behind;
        let live = |all: Parameters| {
            all.with_live("SHARE_IN_SIGHT", share_in_sight).with("BELOW_THE_CLOCK", &[below_the_clock])
        };
        self.draw_on(from_the_top, 1.0, live, is_moving)
    }

    fn draw_on(
        &self,
        [top, middle, foot]: [Rgb; 3],
        softness: ZeroToOne,
        with_the_rest: impl FnOnce(Parameters) -> Parameters,
        is_moving: bool,
    ) -> El {
        static SOURCE: Source = Source::new(include_str!("sky.wgsl"), &[]);
        let effects = &self.effects;
        let shader = with_the_rest(Parameters::default())
            .with("TOP", &top.0)
            .with("MIDDLE", &middle.0)
            .with("FOOT", &foot.0)
            .with("SOFTNESS", &[softness])
            .with("SUN", &[effects.sun])
            .with("STARS", &[effects.stars])
            .with("MOON", &[one_if(self.has_the_moon_out())])
            .with("CLOUD", &[effects.cloud])
            .with("RAIN", &[effects.rain])
            .with("RAIN_INK", &self.drops.streaks.0)
            .with("SNOW", &[effects.snow])
            .with("FOG", &[effects.fog])
            .with("WIND", &[effects.wind])
            .with("LIGHTNING", &[effects.lightning])
            .with("SLANT", &[effects.slant_of_the_rain])
            .with("HEAT", &[effects.heat])
            .of(&SOURCE);
        let shader = if is_moving { shader.with_clock() } else { shader };
        el().key("sky").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(middle.into()).shader(shader)
    }
}

pub const ROUND_TOP_OF_THE_GROUND: f32 = 28.0;
const STOPS_OF_THE_GROUND: usize = 31;

pub fn ground_running_down(color_at: impl Fn(ZeroToOne) -> [Rgb; 2]) -> El {
    ground(color_at, false)
}

pub fn ground_running_right(color_at: impl Fn(ZeroToOne) -> [Rgb; 2]) -> El {
    ground(color_at, true)
}

fn ground(color_at: impl Fn(ZeroToOne) -> [Rgb; 2], runs_to_the_right: bool) -> El {
    static SOURCE: Source = Source::new(include_str!("ground.wgsl"), &[("RADIUS", ROUND_TOP_OF_THE_GROUND)]);
    let colors: [[Rgb; 2]; STOPS_OF_THE_GROUND] =
        std::array::from_fn(|i| color_at(i as f32 / (STOPS_OF_THE_GROUND - 1) as f32));
    let packed = |k: usize| colors.map(|pair| pair[k].as_one_number_for_a_shader());
    let shader = Parameters::default()
        .with("LIGHTS", &packed(0))
        .with("GROUNDS", &packed(1))
        .with("RUNS_TO_THE_RIGHT", &[one_if(runs_to_the_right)])
        .of(&SOURCE);
    let until_the_shader_is_ready = colors[0][1];
    el().fill(until_the_shader_is_ready.into()).shader(shader)
}

pub fn water(millimetres_per_hour_by_quarter: &[f32], color: Rgb, size: [f32; 2], is_moving: bool) -> El {
    static SOURCE: Source = Source::new(include_str!("water.wgsl"), &[]);
    const LEVELS_FROM_NOW_TO_TWO_HOURS_AHEAD: usize = 9;
    const DRY_BELOW: f32 = 0.1;
    const DOWNPOUR: f32 = 9.0;
    const LEVEL_OF_A_DRIZZLE: ZeroToOne = 0.12;
    let levels: [ZeroToOne; LEVELS_FROM_NOW_TO_TWO_HOURS_AHEAD] =
        std::array::from_fn(|i| match millimetres_per_hour_by_quarter.get(i) {
            Some(&rate) if rate >= DRY_BELOW => (rate / DOWNPOUR).sqrt().clamp(LEVEL_OF_A_DRIZZLE, 1.0),
            _ => 0.0,
        });
    let last = millimetres_per_hour_by_quarter.len().clamp(2, LEVELS_FROM_NOW_TO_TWO_HOURS_AHEAD) - 1;
    let shader = Parameters::default()
        .with("LEVELS", &levels)
        .with("LAST_LEVEL", &[last as f32])
        .with("COLOR", &color.0)
        .of(&SOURCE);
    let shader = if is_moving { shader.with_clock() } else { shader };
    let almost_nothing_until_the_shader_is_ready = Color::WHITE.alpha(0.01);
    el().key("water").size(size[0], size[1]).fill(almost_nothing_until_the_shader_is_ready).shader(shader)
}
