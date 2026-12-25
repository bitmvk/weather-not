use super::interpolation::{lerp, smoothstep};
use super::palette::{Mood, Rgb, rgb};
use super::shader::{Constant, Parameters, Source};
use crate::units::ZeroToOne;
use crate::weather::{Hour, Sky};
use rune::{El, Live, el};

pub const RADIUS: f32 = 18.0;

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
    pub fn of(hour: &Hour, is_dark: bool) -> Tide {
        match hour.sky {
            Sky::Thunder => Tide::Storm,
            Sky::Snow => Tide::Snow,
            Sky::Ice => Tide::Ice,
            Sky::Rain => Tide::Rain,
            Sky::Drizzle => Tide::Drizzle,
            _ if hour.is_hot() => Tide::Heat,
            _ if hour.is_cold() => Tide::Cold,
            _ if hour.is_windy() => Tide::Wind,
            Sky::Fog => Tide::Fog,
            Sky::Cloudy => Tide::Cloudy,
            Sky::Clear | Sky::Partly if is_dark => Tide::Night,
            Sky::Clear | Sky::Partly => Tide::Sunny,
        }
    }

    pub fn color(self) -> Rgb {
        match self {
            Tide::Rain => rgb(0x142B3D),
            Tide::Drizzle => rgb(0x172C40),
            Tide::Storm => rgb(0x141A33),
            Tide::Snow => rgb(0x141D42),
            Tide::Ice => rgb(0x132C47),
            Tide::Fog => Mood::Fog.foot(),
            Tide::Wind => rgb(0x15343A),
            Tide::Heat => Mood::Hot.foot(),
            Tide::Sunny => rgb(0x1D3A5E),
            Tide::Night => rgb(0x0F1636),
            Tide::Cloudy => Mood::Grey.foot(),
            Tide::Cold => Mood::Snow.foot(),
        }
    }

    fn water(self) -> Water {
        let (color, opacity) = match self {
            Tide::Storm => (rgb(0x4C63B8), 0.55),
            Tide::Snow => (rgb(0xE8F2FF), 0.3),
            Tide::Ice => (rgb(0x8ED3F0), 0.32),
            Tide::Cold => (rgb(0x9AC8EE), 0.4),
            _ => (rgb(0x3B8FD6), 0.55),
        };
        Water { color, opacity }
    }

    fn waves(self, rough: f32) -> Waves {
        let calm = Waves { across: 4.0, height: 1.0 + rough * 1.6, speed: 1.0 + rough * 0.5, lean: 0.0 };
        match self {
            Tide::Drizzle => Waves { across: 9.0, height: calm.height * 0.5, ..calm },
            Tide::Storm => Waves { across: 5.0, height: calm.height * 1.5 + 1.0, speed: calm.speed * 1.6, ..calm },
            Tide::Wind => Waves { across: 2.0, speed: calm.speed * 2.0, lean: 12.0, ..calm },
            _ => calm,
        }
    }
}

struct Water {
    color: Rgb,
    opacity: ZeroToOne,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Waves {
    across: f32,
    height: f32,
    speed: f32,
    lean: f32,
}

const TOUCHES_OF_WEATHER: [(Tide, &str); 9] = [
    (Tide::Snow, "SNOW"),
    (Tide::Ice, "ICE"),
    (Tide::Heat, "HEAT"),
    (Tide::Sunny, "SUNNY"),
    (Tide::Night, "NIGHT"),
    (Tide::Cloudy, "CLOUDY"),
    (Tide::Cold, "COLD"),
    (Tide::Storm, "STORM"),
    (Tide::Fog, "FOG"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Card {
    color: [f32; 3],
    chance: ZeroToOne,
    water: [f32; 3],
    opacity: ZeroToOne,
    waves: Waves,
    rough: f32,
    touches: [ZeroToOne; TOUCHES_OF_WEATHER.len()],
}

impl Card {
    pub fn new(tide: Tide, chance: ZeroToOne, amount: f32) -> Card {
        const DOWNPOUR: f32 = 15.0;
        let water = tide.water();
        let rough = amount.clamp(0.0, DOWNPOUR).sqrt();
        Card {
            color: tide.color().0,
            chance,
            water: water.color.0,
            opacity: if chance > 0.0 { water.opacity } else { 0.0 },
            waves: tide.waves(rough),
            rough,
            touches: TOUCHES_OF_WEATHER.map(|(touch, _)| if touch == tide { 1.0 } else { 0.0 }),
        }
    }

    fn mix(self, other: Card, part: ZeroToOne) -> Card {
        let mix = |a: f32, b: f32| lerp(a, b, part);
        let the_nearer_waves_as_the_shader_draws_both = if part < 0.5 { self.waves } else { other.waves };
        Card {
            color: std::array::from_fn(|i| mix(self.color[i], other.color[i])),
            chance: mix(self.chance, other.chance),
            water: std::array::from_fn(|i| mix(self.water[i], other.water[i])),
            opacity: mix(self.opacity, other.opacity),
            waves: the_nearer_waves_as_the_shader_draws_both,
            rough: mix(self.rough, other.rough),
            touches: std::array::from_fn(|i| mix(self.touches[i], other.touches[i])),
        }
    }

    fn color_of_the_edge(self, edge: Edge) -> Rgb {
        const LEAST_CHANCE_THAT_WETS_THE_EDGE: ZeroToOne = 0.05;
        let color = Rgb(self.color);
        let is_under_water = edge == Edge::Bottom && self.chance >= LEAST_CHANCE_THAT_WETS_THE_EDGE;
        if is_under_water { color.mix(Rgb(self.water), self.opacity) } else { color }
    }

    fn named_for_the_shader(&self) -> Vec<(&'static str, Vec<f32>)> {
        let Waves { across, height, speed, lean } = self.waves;
        let mut named = vec![
            ("COLOR", self.color.to_vec()),
            ("CHANCE", vec![self.chance]),
            ("WATER", self.water.to_vec()),
            ("OPACITY", vec![self.opacity]),
            ("WAVE", vec![across, height, speed, lean]),
            ("ROUGH", vec![self.rough]),
        ];
        named.extend(TOUCHES_OF_WEATHER.iter().zip(self.touches).map(|((_, name), touch)| (*name, vec![touch])));
        named
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    Top,
    Bottom,
}

#[derive(Default)]
pub struct Blend {
    from: Card,
    to: Card,
    done: ZeroToOne,
    set_off_at: Option<f64>,
    is_shown: bool,
    pub edge_the_arrow_points_out_of: Edge,
}

impl Blend {
    fn eased(&self) -> ZeroToOne {
        smoothstep(self.done)
    }

    pub fn aim(&mut self, card: Card, animate: bool) {
        let has_something_to_blend_from = self.is_shown;
        if !has_something_to_blend_from || !animate {
            (self.from, self.to, self.done, self.is_shown) = (card, card, 1.0, true);
        } else if card != self.to {
            (self.from, self.to, self.done, self.set_off_at) = (self.from.mix(self.to, self.eased()), card, 0.0, None);
        }
    }

    pub fn forget_the_card(&mut self) {
        self.is_shown = false;
    }

    pub fn step(&mut self, clock: f64) -> bool {
        const SECONDS: f64 = 0.35;
        let has_arrived = !self.is_shown || self.done >= 1.0;
        if has_arrived {
            return false;
        }
        let since = *self.set_off_at.get_or_insert(clock);
        self.done = ((clock - since) / SECONDS).clamp(0.0, 1.0) as f32;
        true
    }

    pub fn share_and_color_of_the_arrow(&self) -> (ZeroToOne, Rgb) {
        let card = self.from.mix(self.to, self.eased());
        (self.eased(), card.color_of_the_edge(self.edge_the_arrow_points_out_of))
    }

    pub fn draw(&self, share_that_redraws_only_the_card: &Live<f32>, size: [f32; 2], is_moving: bool) -> El {
        static SOURCE: Source = Source::new(include_str!("tide.wgsl"), &[Constant("RADIUS", RADIUS)]);
        let from = self.from.named_for_the_shader();
        let to: Vec<f32> = self.to.named_for_the_shader().into_iter().flat_map(|(_, values)| values).collect();
        let shader = from
            .iter()
            .fold(Parameters::default(), |all, (name, values)| all.with(name, values))
            .with("NEXT", &to)
            .with_live("SHARE", share_that_redraws_only_the_card)
            .of(&SOURCE);
        let shader = if is_moving { shader.with_clock() } else { shader };
        let until_the_shader_is_ready = Rgb(self.to.color);
        el().key("tide").size(size[0], size[1]).radius(RADIUS).fill(until_the_shader_is_ready.into()).shader(shader)
    }
}
