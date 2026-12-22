//! What the shaders draw: the moving sky behind the headline, the water level for the next two
//! hours, the ground under the hours, and the card behind an hour's details.

use super::marks::RADIUS;
use super::palette::{Mood, Rgb, WATER, rgb};
use crate::barry::Scene;
use crate::weather::{Hour, Sky};
use rune::{Color, El, ElementShader, ShaderSpec, ShaderUniforms, el};
use std::sync::OnceLock;

/// Everything about the sky in one place, so a look can be made up for previews.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub mood: Mood,
    pub sky: Rgb,
    effects: [f32; 10],
}

impl Look {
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

/// How many heights the ground's colours are given at.
pub const GROUND: usize = 32;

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

    fn card(self) -> Rgb {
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

    /// The colour along the card's top edge, or along its bottom edge under this much water.
    pub fn edge(self, chance: f32) -> Rgb {
        let (water, opacity) = self.water();
        if chance >= 0.05 { self.card().mix(water, opacity) } else { self.card() }
    }

    /// The card, with water as high as the chance of rain, rougher the more is expected.
    pub fn draw(self, chance: f32, amount: f32, size: [f32; 2], moving: bool) -> El {
        static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
        let (water, opacity) = self.water();
        let values = ShaderUniforms::new()
            .f32(self as u32 as f32)
            .f32(chance)
            .f32(amount.clamp(0.0, 15.0).sqrt())
            .f32(self.card().packed())
            .f32(water.packed())
            .f32(opacity);
        let shader =
            ElementShader::new(SPEC.get_or_init(|| ShaderSpec::new(include_str!("tide.wgsl")))).uniforms(values);
        let shader = if moving { shader.with_clock() } else { shader };
        // The fill is only shown until the shader is ready.
        el().key("tide").size(size[0], size[1]).radius(RADIUS).fill(self.card().into()).shader(shader)
    }
}

/// The ground under the hours. `colors` run evenly down it: the light at the left edge, and the
/// colour it fades to.
pub fn ground(colors: [[Rgb; 2]; GROUND]) -> El {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let packed = [0, 1].map(|part| colors.map(|pair| pair[part].packed()));
    let values = packed.as_flattened().iter().fold(ShaderUniforms::new(), |values, &color| values.f32(color));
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
