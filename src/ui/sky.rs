//! What the shaders draw: the moving sky behind the headline, the water level for the next two
//! hours, the ground under the hours, and the card behind an hour's details.

use super::palette::{Mood, Rgb, WATER, rgb};
use crate::barry::Scene;
use crate::place::Place;
use crate::weather::{Day, Forecast, HOUR, Hour, Sky, sun};
use rune::{Color, El, ElementShader, Live, ShaderSpec, ShaderUniforms, el};
use std::sync::OnceLock;

/// Everything about the sky in one place, so a look can be made up for previews.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub mood: Mood,
    pub sky: Rgb,
    effects: [f32; 10],
}

impl Look {
    /// Conditions and sky over a place at a time, Unix seconds.
    pub fn over(place: &Place, forecast: &Forecast, time: i64) -> (Hour, Look) {
        let now = forecast.at(time);
        let sun = sun::height(place.lat, place.lon, time);
        let scene = Scene::read(&now, &forecast.hours[forecast.next_day(time)], sun.0 < -3.0);
        let look = Look::of(&now, scene, sun);
        (now, look)
    }

    /// The sky over a day's noon, with the day's main weather in it.
    pub fn of_day(place: &Place, forecast: &Forecast, day: &Day) -> Look {
        let hours = &forecast.hours[day.hours.clone()];
        let noon = day.start + 12 * HOUR;
        let nearest = hours.iter().min_by_key(|h| (h.time - noon).abs()).expect("a day has hours");
        let water = if day.sky.is_wet() { hours.iter().map(|h| h.water).fold(0.0, f32::max) } else { 0.0 };
        let hour =
            Hour { sky: day.sky, temp: day.high, water, wind: day.wind, wind_from: day.wind_from, ..nearest.clone() };
        let scene = Scene::read(&hour, std::slice::from_ref(&hour), false);
        Look::of(&hour, scene, sun::height(place.lat, place.lon, noon))
    }

    /// The sky for real conditions, with the sun at `sun` (height in degrees, and whether it is
    /// climbing).
    pub fn of(now: &Hour, scene: Scene, sun: (f32, bool)) -> Look {
        let mood = match scene {
            Scene::Rain if Mood::of(now) == Mood::Clear => Mood::Grey,
            Scene::Storm => Mood::Storm,
            Scene::Snow | Scene::Ice => Mood::Snow,
            _ => Mood::of(now),
        };
        let bright = matches!(mood, Mood::Clear | Mood::Hot);
        let up = ((sun.0 + 2.0) / 8.0).clamp(0.0, 1.0);
        let down = ((-sun.0 - 4.0) / 6.0).clamp(0.0, 1.0);
        let flag = |on| if on { 1.0 } else { 0.0 };
        let cloud = now.cloud.unwrap_or(if bright { 0.3 } else { 0.9 });
        // Wind from the west pushes the rain to the right.
        let push = -now.wind_from.to_radians().sin() * (now.wind / 45.0).min(1.0) * 0.45;
        Look {
            mood,
            sky: mood.sky(sun),
            effects: [
                flag(bright) * up,
                flag(bright) * down,
                if bright { cloud * 0.5 } else { cloud },
                flag(matches!(scene, Scene::Rain | Scene::Storm | Scene::Ice)) * (0.55 + (now.water / 4.0).min(0.45)),
                match scene {
                    Scene::Snow => 1.0,
                    Scene::Ice => 0.5,
                    _ => 0.0,
                },
                flag(mood == Mood::Fog),
                (flag(scene == Scene::Wind)).max(((now.wind - 28.0) / 25.0).clamp(0.0, 0.7)),
                flag(scene == Scene::Storm),
                -push,
                flag(mood == Mood::Hot),
            ],
        }
    }

    /// A made-up sky for a scene, for previews and for screens with no forecast yet.
    pub fn sample(scene: Scene) -> Look {
        let (sky, temp, water, height) = match scene {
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
        Look::of(&now, scene, (height, true))
    }

    pub fn ink(&self) -> Rgb {
        self.mood.ink(self.sky)
    }

    /// The wrong guess at this weather that Barry crosses out.
    pub fn slip(&self) -> &'static str {
        match self.mood {
            Mood::Clear | Mood::Hot => "Mild",
            Mood::Snow => "Fresh",
            _ => "Sunny",
        }
    }

    /// The moving sky. It holds still when `moving` is false, which saves power off screen.
    pub fn draw(&self, moving: bool) -> El {
        static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
        let [r, g, b] = self.sky.0;
        let mut values = ShaderUniforms::new().f32(r).f32(g).f32(b);
        for effect in self.effects {
            values = values.f32(effect);
        }
        let shader =
            ElementShader::new(SPEC.get_or_init(|| ShaderSpec::new(include_str!("sky.wgsl")))).uniforms(values);
        let shader = if moving { shader.with_clock() } else { shader };
        el().key("sky").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(self.sky.into()).shader(shader)
    }
}

/// The corners of the card.
pub const RADIUS: f32 = 18.0;
/// How many heights the ground's colours are given at.
pub const GROUND: usize = 31;

/// The weather behind an hour's details, in the order tide.wgsl numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tide {
    Rain,
    Drizzle,
    Storm,
    Snow,
    Ice,
    Fog,
    Wind,
    Heat,
    Sunny,
    Night,
    Cloudy,
    Cold,
}

impl Tide {
    /// What falls from the sky comes first, then what is most worth noticing, as for a `Scene`.
    pub fn of(hour: &Hour, dark: bool) -> Tide {
        match hour.sky {
            Sky::Thunder => Tide::Storm,
            Sky::Snow => Tide::Snow,
            Sky::Ice => Tide::Ice,
            Sky::Rain => Tide::Rain,
            Sky::Drizzle => Tide::Drizzle,
            _ if hour.temp >= 30.0 || hour.feels >= 32.0 => Tide::Heat,
            _ if hour.temp <= -5.0 || hour.feels <= -8.0 => Tide::Cold,
            _ if hour.wind >= 45.0 || hour.gust.is_some_and(|g| g >= 72.0) => Tide::Wind,
            Sky::Fog => Tide::Fog,
            Sky::Cloudy => Tide::Cloudy,
            Sky::Clear | Sky::Partly if dark => Tide::Night,
            Sky::Clear | Sky::Partly => Tide::Sunny,
        }
    }

    fn color(self) -> Rgb {
        rgb(match self {
            Tide::Rain => 0x142B3D,
            Tide::Drizzle => 0x172C40,
            Tide::Storm => 0x141A33,
            Tide::Snow => 0x141D42,
            Tide::Ice => 0x132C47,
            Tide::Fog => 0x2C3742,
            Tide::Wind => 0x15343A,
            Tide::Heat => 0x4B2A3C,
            Tide::Sunny => 0x1D3A5E,
            Tide::Night => 0x0F1636,
            Tide::Cloudy => 0x26394A,
            Tide::Cold => 0x111A38,
        })
    }

    /// The water's colour and opacity.
    fn water(self) -> (Rgb, f32) {
        match self {
            Tide::Storm => (rgb(0x4C63B8), 0.55),
            Tide::Snow => (rgb(0xE8F2FF), 0.3),
            Tide::Ice => (rgb(0x8ED3F0), 0.32),
            Tide::Cold => (rgb(0x9AC8EE), 0.4),
            _ => (rgb(0x3B8FD6), 0.55),
        }
    }
}

/// Everything tide.wgsl draws a card from. All of it is numbers, so one card can turn into another.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Card {
    color: [f32; 3],
    /// The chance of rain, 0 to 1, which is how high the water stands.
    chance: f32,
    water: [f32; 3],
    opacity: f32,
    /// Waves across the card, their height in points, their speed, and how far the water leans.
    wave: [f32; 4],
    /// The square root of the amount expected.
    rough: f32,
    /// How much of each touch of weather there is, 0 to 1: a snow drift, ice, heat, sun, the
    /// moon, a cloud, frost, a bolt and fog.
    touches: [f32; 9],
}

impl Card {
    pub fn new(tide: Tide, chance: f32, amount: f32) -> Card {
        let (water, opacity) = tide.water();
        let rough = amount.clamp(0.0, 15.0).sqrt();
        let (mut waves, mut height, mut speed, mut lean) = (4.0, 1.0 + rough * 1.6, 1.0 + rough * 0.5, 0.0);
        match tide {
            Tide::Drizzle => (waves, height) = (9.0, height * 0.5),
            Tide::Storm => (waves, height, speed) = (5.0, height * 1.5 + 1.0, speed * 1.6),
            Tide::Wind => (waves, speed, lean) = (2.0, speed * 2.0, 12.0),
            _ => {}
        }
        let touch = [
            Tide::Snow,
            Tide::Ice,
            Tide::Heat,
            Tide::Sunny,
            Tide::Night,
            Tide::Cloudy,
            Tide::Cold,
            Tide::Storm,
            Tide::Fog,
        ];
        Card {
            color: tide.color().0,
            chance,
            water: water.0,
            opacity: if chance > 0.0 { opacity } else { 0.0 },
            wave: [waves, height, speed, lean],
            rough,
            touches: touch.map(|t| if t == tide { 1.0 } else { 0.0 }),
        }
    }

    /// Part of the way, `t` from 0 to 1, to another card. Waves don't blend: the shader draws both
    /// cards' waves, so they are taken from whichever card is nearer.
    fn mix(self, other: Card, t: f32) -> Card {
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        Card {
            color: std::array::from_fn(|i| lerp(self.color[i], other.color[i])),
            chance: lerp(self.chance, other.chance),
            water: std::array::from_fn(|i| lerp(self.water[i], other.water[i])),
            opacity: lerp(self.opacity, other.opacity),
            wave: if t < 0.5 { self.wave } else { other.wave },
            rough: lerp(self.rough, other.rough),
            touches: std::array::from_fn(|i| lerp(self.touches[i], other.touches[i])),
        }
    }

    /// The colour along the card's top edge, or along its bottom edge when `under` is set.
    fn edge(self, under: bool) -> Rgb {
        let color = Rgb(self.color);
        if under && self.chance >= 0.05 { color.mix(Rgb(self.water), self.opacity) } else { color }
    }

    fn pack(self, values: ShaderUniforms) -> ShaderUniforms {
        let [r, g, b] = self.color;
        let [wr, wg, wb] = self.water;
        let values = values.vec4([r, g, b, self.chance]).vec4([wr, wg, wb, self.opacity]).vec4(self.wave);
        let [snow, ice, heat, sunny, night, cloudy, cold, storm, fog] = self.touches;
        values.vec4([self.rough, snow, ice, heat]).vec4([sunny, night, cloudy, cold]).vec4([storm, fog, 0.0, 0.0])
    }
}

/// How long one hour's card takes to turn into another's, in seconds.
const BLEND: f64 = 0.35;

/// The card in the bubble, on its way from what it showed to what it should.
#[derive(Default)]
pub struct Blend {
    from: Card,
    to: Card,
    /// How far along it is, 0 to 1.
    done: f32,
    /// The clock when it set off.
    since: Option<f64>,
    /// Whether a card is up. The first one has nothing to blend from.
    shown: bool,
    /// The bubble is above its row, so its arrow points out of the card's bottom edge.
    pub above: bool,
}

impl Blend {
    fn eased(&self) -> f32 {
        self.done * self.done * (3.0 - 2.0 * self.done)
    }

    /// Sets off towards a card, from wherever it has got to.
    pub fn aim(&mut self, card: Card, animate: bool) {
        if !self.shown || !animate {
            (self.from, self.to, self.done, self.shown) = (card, card, 1.0, true);
        } else if card != self.to {
            (self.from, self.to, self.done, self.since) = (self.from.mix(self.to, self.eased()), card, 0.0, None);
        }
    }

    /// Forgets the card, so that the next one starts as itself.
    pub fn clear(&mut self) {
        self.shown = false;
    }

    /// Moves on to the time `clock`. False when there was nowhere left to go.
    pub fn step(&mut self, clock: f64) -> bool {
        if !self.shown || self.done >= 1.0 {
            return false;
        }
        let since = *self.since.get_or_insert(clock);
        self.done = ((clock - since) / BLEND).clamp(0.0, 1.0) as f32;
        true
    }

    /// The shader's share of the new card, and the colour of the edge the arrow points out of.
    pub fn now(&self) -> (f32, Rgb) {
        (self.eased(), self.from.mix(self.to, self.eased()).edge(self.above))
    }

    /// The card. `share` follows [`Blend::now`], and only moving it draws the card again.
    pub fn draw(&self, share: &Live<f32>, size: [f32; 2], moving: bool) -> El {
        static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
        let values = self.to.pack(self.from.pack(ShaderUniforms::new())).live_f32(share);
        let shader =
            ElementShader::new(SPEC.get_or_init(|| ShaderSpec::new(include_str!("tide.wgsl")))).uniforms(values);
        let shader = if moving { shader.with_clock() } else { shader };
        // The fill is only shown until the shader is ready.
        el().key("tide").size(size[0], size[1]).radius(RADIUS).fill(Rgb(self.to.color).into()).shader(shader)
    }
}

/// The ground under the hours. `colors` run evenly down it: the light at the left edge, and the
/// colour it fades to. When `turned`, they run to the right instead, and the light is at the top.
pub fn ground(colors: [[Rgb; 2]; GROUND], turned: bool) -> El {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let packed = [0, 1].map(|part| colors.map(|pair| pair[part].packed()));
    let values = packed.as_flattened().iter().fold(ShaderUniforms::new(), |values, &color| values.f32(color));
    let values = values.f32(if turned { 1.0 } else { 0.0 });
    let shader = ElementShader::new(SPEC.get_or_init(|| ShaderSpec::new(include_str!("ground.wgsl")))).uniforms(values);
    // The shader rounds the top corners. The fill is only shown until it is ready.
    el().fill(colors[0][1].into()).shader(shader)
}

/// Draws rain rates (mm per hour, evenly spaced over the next two hours) as water.
pub fn water(rates: &[f32], size: [f32; 2], moving: bool) -> El {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let mut values = ShaderUniforms::new();
    for i in 0..9 {
        let rate = rates.get(i).copied().unwrap_or(0.0);
        // A square root, so drizzle still shows and a downpour still fits.
        values = values.f32(if rate < 0.1 { 0.0 } else { (rate / 9.0).sqrt().clamp(0.12, 1.0) });
    }
    let [r, g, b] = WATER.0;
    let values = values.f32((rates.len().clamp(2, 9) - 1) as f32).f32(r).f32(g).f32(b);
    let shader = ElementShader::new(SPEC.get_or_init(|| ShaderSpec::new(include_str!("water.wgsl")))).uniforms(values);
    let shader = if moving { shader.with_clock() } else { shader };
    // The fill only marks out the area; the shader replaces it.
    el().key("water").size(size[0], size[1]).fill(Color::WHITE.alpha(0.01)).shader(shader)
}
