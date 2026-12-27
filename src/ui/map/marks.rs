use super::camera::Camera;
use crate::map::dusk::is_night_at;
use crate::map::look::{Edge, Lettering, StandsOut};
use crate::map::world::Point;
use crate::map::{LIGHT_LETTERS, Layer, Style};
use crate::ui::app::State;
use crate::ui::brush::Brush;
use crate::ui::fonts;
use crate::ui::palette::rgb;
use crate::ui::parts::style;
use crate::ui::theme::Surface;
use crate::weather::sun::Sun;
use rune::{Color, El, el, row, text};

pub const SIZE_OF_A_NAME: f32 = 12.5;
pub const WEIGHT_OF_A_NAME: f32 = 600.0;
pub const FROM_A_TOWN_TO_ITS_NAME: f32 = 7.0;
pub const SHADOW_FALLS_BY: [f32; 2] = [0.6, 0.9];
pub const WIDTH_OF_AN_OUTLINE: f32 = 1.6;

pub fn write(letters: &Lettering, words: &str, size: f32, weight: f32) -> El {
    let font = fonts::that_has_every_letter_of(words, letters.font);
    stand_out(letters, words, unlined(letters, words, font, size, weight))
}

pub fn write_a_name_and_a_number(letters: &Lettering, name: Option<&str>, number: Option<&str>) -> El {
    const WEIGHT_OF_A_NUMBER: f32 = 850.0;
    let font = [name, number]
        .into_iter()
        .flatten()
        .fold(letters.font, |font, words| fonts::that_has_every_letter_of(words, font));
    let words = [(name, WEIGHT_OF_A_NAME), (number, WEIGHT_OF_A_NUMBER)];
    let words =
        words.into_iter().filter_map(|(words, weight)| Some(unlined(letters, words?, font, SIZE_OF_A_NAME, weight)));
    let shape = name.or(number).unwrap_or_default();
    stand_out(letters, shape, row().gap(4.0).children(words))
}

fn unlined(letters: &Lettering, words: &str, font: &'static str, size: f32, weight: f32) -> El {
    let font = style(font, size * letters.times_the_size, weight.min(letters.heaviest));
    let words = |color: Color| text(words.to_owned()).font(font).color(color);
    match letters.stands_out {
        StandsOut::ByItsShadow => {
            let [right, down] = SHADOW_FALLS_BY;
            let shadow = words(letters.around.alpha(0.85)).absolute(right, down);
            el().child(shadow).child(words(letters.ink.into()))
        }
        StandsOut::ByItsOutline => {
            words(letters.ink.into()).text_stroke(WIDTH_OF_AN_OUTLINE, letters.around.alpha(0.9))
        }
        StandsOut::OnAPlate { .. } => words(letters.ink.into()),
    }
}

fn stand_out(letters: &Lettering, name: &str, words: El) -> El {
    let StandsOut::OnAPlate { edge, corner, padding, is_lifted } = letters.stands_out else { return words };
    const WIDTH_OF_AN_EDGE: f32 = 1.0;
    let ground = Surface::filled(letters.around);
    let (surface, brush) = match edge {
        Edge::None => (ground, None),
        Edge::Line(color) => (ground.with_an_edge(WIDTH_OF_AN_EDGE, color), None),
        Edge::DrawnWithABrush(color) => (ground.with_an_edge(WIDTH_OF_AN_EDGE, color), Some(Brush::CALM)),
    };
    let plate = surface.under(el().px(padding).radius(corner).child(words), one_of_a_few_plates(name), brush);
    if is_lifted { plate.shadow(2.0, 4.0, rgb(0).alpha(0.4)) } else { plate }
}

fn one_of_a_few_plates(name: &str) -> &'static str {
    const PLATES_WHOSE_EDGES_ARE_DRAWN_ONCE: [&str; 8] =
        ["plate 1", "plate 2", "plate 3", "plate 4", "plate 5", "plate 6", "plate 7", "plate 8"];
    let sum_of_its_letters = name.bytes().map(usize::from).sum::<usize>();
    PLATES_WHOSE_EDGES_ARE_DRAWN_ONCE[sum_of_its_letters % PLATES_WHOSE_EDGES_ARE_DRAWN_ONCE.len()]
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
    pub on_ground: &'static Lettering,
    sun_if_night_darkens_the_ground_of_the_letters: Option<Sun>,
}

impl Inks {
    pub fn now(s: &State, style: Style) -> Inks {
        let on_ground = style.lettering();
        let has_night = s.settings.map_layers.has(Layer::Night, s.map.kind.topic());
        let lies_on_the_bare_map = on_ground.stands_out == StandsOut::ByItsShadow;
        let sun = (has_night && lies_on_the_bare_map).then(|| Sun::at(s.map.head(s.now)));
        Inks { on_ground, sun_if_night_darkens_the_ground_of_the_letters: sun }
    }

    pub fn at(&self, at: Point) -> &'static Lettering {
        let sun = self.sun_if_night_darkens_the_ground_of_the_letters.as_ref();
        let lies_in_the_night = sun.is_some_and(|sun| is_night_at(sun, at));
        if lies_in_the_night { &LIGHT_LETTERS } else { self.on_ground }
    }
}
