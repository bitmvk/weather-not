use super::camera::Camera;
use crate::map::dusk::is_night_at;
use crate::map::world::Point;
use crate::map::{DARK_SEA, Layer, Style};
use crate::ui::app::State;
use crate::ui::palette::{Rgb, WHITE};
use crate::ui::parts::print;
use crate::weather::sun::Sun;
use rune::{Color, El, el};

#[derive(Clone, Copy)]
pub struct Ink {
    pub ink: Rgb,
    pub around: Rgb,
}

impl Ink {
    const LIGHT: Ink = Ink { ink: WHITE, around: DARK_SEA };
    const DARK: Ink = Ink { ink: DARK_SEA, around: WHITE };

    fn on(style: Style) -> Ink {
        if style.is_light() { Ink::DARK } else { Ink::LIGHT }
    }

    pub fn words(self, words: &str, size: f32, weight: f32) -> El {
        let words = |color: Color| print(words, size, weight, color);
        let shadow = words(self.around.alpha(0.85)).absolute(0.6, 0.9);
        el().child(shadow).child(words(self.ink.into()))
    }
}

pub fn dot(size: f32, color: impl Into<Color>) -> El {
    el().absolute(-size / 2.0, -size / 2.0).size(size, size).radius(size / 2.0).fill(color.into())
}

pub fn pinned(camera: &Camera, at: Point) -> El {
    let [x, y] = camera.place_on_page(at);
    let keeps_its_size_while_the_map_is_zoomed = true;
    el().absolute(x, y).size(1.0, 1.0).origin(0.0, 0.0).screen_box(keeps_its_size_while_the_map_is_zoomed)
}

pub struct Inks {
    pub on_ground: Ink,
    sun_if_night_is_drawn: Option<Sun>,
}

impl Inks {
    pub fn now(s: &State, style: Style) -> Inks {
        let has_night = s.settings.map_layers.has(Layer::Night, s.map.kind.topic());
        Inks { on_ground: Ink::on(style), sun_if_night_is_drawn: has_night.then(|| Sun::at(s.map.head(s.now))) }
    }

    pub fn at(&self, at: Point) -> Ink {
        let lies_in_the_night = self.sun_if_night_is_drawn.as_ref().is_some_and(|sun| is_night_at(sun, at));
        if lies_in_the_night { Ink::LIGHT } else { self.on_ground }
    }
}
