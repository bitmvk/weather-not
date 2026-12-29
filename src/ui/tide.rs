use super::palette::{Mood, Paper, Rgb, rgb};
use super::shader::{Parameters, Source};
use crate::interpolation::{lerp, smoothstep};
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

    pub fn color(self, paper: Paper) -> Rgb {
        let (on_light_paper, on_dark_paper) = match self {
            Tide::Rain => (0xE1EDF6, 0x142B3D),
            Tide::Drizzle => (0xE6F0F6, 0x172C40),
            Tide::Storm => (0xE4E5F3, 0x141A33),
            Tide::Snow => (0xF1F5FD, 0x141D42),
            Tide::Ice => (0xE6F3F9, 0x132C47),
            Tide::Wind => (0xE2F1F0, 0x15343A),
            Tide::Sunny => (0xE4F1FC, 0x1D3A5E),
            Tide::Night => (0xE2E4F6, 0x0F1636),
            Tide::Fog => return Mood::Fog.foot(paper),
            Tide::Heat => return Mood::Hot.foot(paper),
            Tide::Cloudy => return Mood::Grey.foot(paper),
            Tide::Cold => return Mood::Snow.foot(paper),
        };
        rgb(match paper {
            Paper::Light => on_light_paper,
            Paper::Dark => on_dark_paper,
        })
    }

    fn color_and_opacity_of_the_water(self, paper: Paper) -> (Rgb, ZeroToOne) {
        match (paper, self) {
            (Paper::Light, Tide::Storm) => (rgb(0x8C9CE0), 0.4),
            (Paper::Light, Tide::Snow) => (rgb(0xB9CFEE), 0.6),
            (Paper::Light, Tide::Ice) => (rgb(0x8ED3F0), 0.55),
            (Paper::Light, Tide::Cold) => (rgb(0x9AC8EE), 0.6),
            (Paper::Light, _) => (rgb(0x74B7EA), 0.5),
            (Paper::Dark, Tide::Storm) => (rgb(0x4C63B8), 0.55),
            (Paper::Dark, Tide::Snow) => (rgb(0xE8F2FF), 0.3),
            (Paper::Dark, Tide::Ice) => (rgb(0x8ED3F0), 0.32),
            (Paper::Dark, Tide::Cold) => (rgb(0x9AC8EE), 0.4),
            (Paper::Dark, _) => (rgb(0x3B8FD6), 0.55),
        }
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
    lightness_of_the_paper: ZeroToOne,
    color: [f32; 3],
    chance: ZeroToOne,
    water: [f32; 3],
    opacity: ZeroToOne,
    waves: Waves,
    rough: f32,
    touches: [ZeroToOne; TOUCHES_OF_WEATHER.len()],
}

impl Card {
    pub fn new(tide: Tide, paper: Paper, chance: ZeroToOne, amount: f32) -> Card {
        const DOWNPOUR: f32 = 15.0;
        let (water, opacity) = tide.color_and_opacity_of_the_water(paper);
        let rough = amount.clamp(0.0, DOWNPOUR).sqrt();
        Card {
            lightness_of_the_paper: if paper == Paper::Light { 1.0 } else { 0.0 },
            color: tide.color(paper).0,
            chance,
            water: water.0,
            opacity: if chance > 0.0 { opacity } else { 0.0 },
            waves: tide.waves(rough),
            rough,
            touches: TOUCHES_OF_WEATHER.map(|(touch, _)| if touch == tide { 1.0 } else { 0.0 }),
        }
    }

    fn mix(self, other: Card, part: ZeroToOne) -> Card {
        let mix = |a: f32, b: f32| lerp(a, b, part);
        let the_nearer_waves_as_the_shader_draws_both = if part < 0.5 { self.waves } else { other.waves };
        Card {
            lightness_of_the_paper: mix(self.lightness_of_the_paper, other.lightness_of_the_paper),
            color: std::array::from_fn(|i| mix(self.color[i], other.color[i])),
            chance: mix(self.chance, other.chance),
            water: std::array::from_fn(|i| mix(self.water[i], other.water[i])),
            opacity: mix(self.opacity, other.opacity),
            waves: the_nearer_waves_as_the_shader_draws_both,
            rough: mix(self.rough, other.rough),
            touches: std::array::from_fn(|i| mix(self.touches[i], other.touches[i])),
        }
    }

    fn add_to(&self, all: Parameters) -> Parameters {
        let Waves { across, height, speed, lean } = self.waves;
        let all = all
            .with("LIGHTNESS_OF_THE_PAPER", &[self.lightness_of_the_paper])
            .with("COLOR", &self.color)
            .with("CHANCE", &[self.chance])
            .with("WATER", &self.water)
            .with("OPACITY", &[self.opacity])
            .with("WAVE", &[across, height, speed, lean])
            .with("ROUGH", &[self.rough]);
        TOUCHES_OF_WEATHER.iter().zip(self.touches).fold(all, |all, ((_, name), touch)| all.with(name, &[touch]))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Above,
    Below,
}

#[derive(Default)]
pub struct Blend {
    from: Card,
    to: Card,
    done: ZeroToOne,
    set_off_at: Option<f64>,
    is_shown: bool,
    pub side_of_the_row: Side,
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
        const LEAST_CHANCE_THAT_WETS_THE_EDGE: ZeroToOne = 0.05;
        let card = self.from.mix(self.to, self.eased());
        let color = Rgb(card.color);
        let is_under_water = self.side_of_the_row == Side::Above && card.chance >= LEAST_CHANCE_THAT_WETS_THE_EDGE;
        let edge = if is_under_water { color.mix(Rgb(card.water), card.opacity) } else { color };
        (self.eased(), edge)
    }

    pub fn draw(&self, share_that_redraws_only_the_card: &Live<f32>, size: [f32; 2], is_moving: bool) -> El {
        static SOURCE: Source = Source::new(include_str!("tide.wgsl"), &[("RADIUS", RADIUS)]);
        let shader = self
            .from
            .add_to(Parameters::default())
            .with_the_same_again("NEXT", |all| self.to.add_to(all))
            .with_live("SHARE", share_that_redraws_only_the_card)
            .of(&SOURCE);
        let shader = if is_moving { shader.with_clock() } else { shader };
        let until_the_shader_is_ready = Rgb(self.to.color);
        el().key("tide").size(size[0], size[1]).radius(RADIUS).fill(until_the_shader_is_ready.into()).shader(shader)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::palette::LEAST_CONTRAST_OF_WORDS;

    #[test]
    fn quiet_words_are_readable_above_and_under_the_water_on_light_paper() {
        const OPACITY_OF_QUIET_WORDS: ZeroToOne = 0.75;
        let without_a_touch = [Tide::Rain, Tide::Drizzle, Tide::Wind];
        for tide in TOUCHES_OF_WEATHER.map(|(tide, _)| tide).into_iter().chain(without_a_touch) {
            let (water, opacity) = tide.color_and_opacity_of_the_water(Paper::Light);
            let dry = tide.color(Paper::Light);
            for ground in [dry, dry.mix(water, opacity)] {
                let contrast = ground.mix(Paper::Light.ink(), OPACITY_OF_QUIET_WORDS).contrast(ground);
                assert!(contrast >= LEAST_CONTRAST_OF_WORDS, "{tide:?}: {contrast}");
            }
        }
    }
}
