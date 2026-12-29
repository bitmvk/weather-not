use super::paper::{STOPS, paper};
use super::scene::scene;
use super::sheets::Box;
use crate::ui::app::State;
use crate::ui::design::grouped::{Letters, Size};
use crate::ui::design::sight::Sight;
use crate::ui::design::times_the_letters;
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::ui::parts::family;
use crate::units::ZeroToOne;
use rune::{Color, Cx, El, el};

pub const MARGIN: f32 = 24.0;
pub const FOOT_OF_THE_SCENE: f32 = 578.0;
pub const LEAST_CONTRAST_OF_WORDS: f32 = 4.7;

pub const HEADLINE: Size = Size::new(33.0, 37.0, 400.0);
pub const TITLE: Size = Size::new(23.0, 27.0, 400.0);
pub const TITLE_OF_THE_WEEK: Size = Size::new(29.0, 33.0, 400.0);
pub const BODY: Size = Size::new(18.0, 25.0, 400.0);
pub const VALUE: Size = Size::new(21.0, 26.0, 400.0);
pub const SMALLEST_HEADLINE: Size = Size::new(16.0, 20.0, 400.0);
pub const NAME: Size = Size::new(14.0, 20.0, 500.0);
pub const HEAD_OF_A_COLUMN: Size = Size::new(13.0, 18.0, 500.0);

pub const DARK_INK: Rgb = rgb(0x0F1B21);
pub const LIGHT_INK: Rgb = rgb(0xF6F3EA);
pub const DARK: Rgb = rgb(0x05090C);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    pub ink: Rgb,
    pub quiet: Rgb,
}

impl Inks {
    pub fn on(grounds: &[Rgb], tint: Rgb) -> Inks {
        const MOST_OF_THE_TINT: f32 = 0.62;
        let least = |ink: Rgb| grounds.iter().map(|&ground| ink.contrast(ground)).fold(f32::INFINITY, f32::min);
        let ink = if least(DARK_INK) >= least(LIGHT_INK) { DARK_INK } else { LIGHT_INK };
        let share = |step: i32| ink.mix(tint, MOST_OF_THE_TINT / 8.0 * step as f32);
        let is_readable = |quiet: &Rgb| least(*quiet) >= LEAST_CONTRAST_OF_WORDS;
        let quiet = (0..=8).rev().map(share).find(is_readable).unwrap_or(ink);
        Inks { ink, quiet }
    }

    pub fn are_light(self) -> bool {
        self.ink == LIGHT_INK
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Colours {
    pub front: Rgb,
    pub on_the_front: Inks,
    pub on_the_scene: Inks,
    pub box_behind: Rgb,
    pub on_the_box: Inks,
    pub likely: Rgb,
    pub edge: Rgb,
    pub light: Rgb,
    pub card: Rgb,
    pub on_the_card: Inks,
    pub warning: Rgb,
    pub on_a_warning: Inks,
    pub tint: Rgb,
    pub is_dark: bool,
    pub dark: Rgb,
}

impl Colours {
    fn of(scene: &Box) -> Colours {
        const WHERE_THE_WORDS_ARE: [[f32; 2]; 6] =
            [[30.0, 70.0], [170.0, 70.0], [30.0, 170.0], [160.0, 170.0], [30.0, 215.0], [160.0, 215.0]];
        const CONTRAST_WITH_THE_BOX: f32 = 8.0;
        const LEAST_CONTRAST_OF_LIGHT: f32 = 3.0;
        const LEAST_CONTRAST_OF_A_SLIT: f32 = 4.0;
        const LIGHT_OF_THE_BOX_BESIDE_A_DARK_FRONT: f32 = 0.5;
        let across = front_from_left_to_right(scene, [0.0, 360.0]);
        let front = across[STOPS / 2];
        let hills = scene.color_of_the_nearest_hill();
        let is_dark = Inks::on(&across, hills).are_light();
        let tint = if is_dark { hills.mix(rgb(0xDCE6F8), 0.62) } else { hills };
        let on_the_front = Inks::on(&across, tint);
        let on_the_scene = Inks::on(&WHERE_THE_WORDS_ARE.map(|at| scene.color_at(at)), tint);
        let is_dark_enough = |ground: &Rgb| {
            let light = |color: Rgb| color.linear().iter().sum::<f32>();
            LIGHT_INK.contrast(*ground) >= CONTRAST_WITH_THE_BOX
                && (!is_dark || light(*ground) <= light(front) * LIGHT_OF_THE_BOX_BESIDE_A_DARK_FRONT)
        };
        let darker = (0..=20).map(|step| hills.mix(rgb(0x05070B), 0.05 * step as f32));
        let box_behind = darker.into_iter().find(is_dark_enough).unwrap_or(rgb(0x05070B));
        let likely = box_behind.mix(front, if is_dark { 0.5 } else { 0.36 });
        let is_bright = !is_dark && WHITE.contrast(front) < LEAST_CONTRAST_OF_LIGHT;
        let paler = (0..=12).rev().map(|step| hills.mix(front, 0.05 * step as f32));
        let palest_that_shows = paler.into_iter().find(|&paper| paper.contrast(front) >= LEAST_CONTRAST_OF_A_SLIT);
        let light = if is_bright { palest_that_shows.unwrap_or(hills) } else { WHITE };
        let card = front.mix(WHITE, if is_dark { 0.13 } else { 0.72 });
        let warning = if is_dark { rgb(0x7A2A1C) } else { rgb(0x9C3118) };
        Colours {
            front,
            on_the_front,
            on_the_scene,
            box_behind,
            on_the_box: Inks::on(&[box_behind], front.mix(LIGHT_INK, 0.45)),
            likely,
            edge: front.mix(WHITE, 0.14),
            light,
            card,
            on_the_card: Inks::on(&[card], tint),
            warning,
            on_a_warning: Inks::on(&[warning], LIGHT_INK),
            tint,
            is_dark,
            dark: DARK,
        }
    }

    pub fn shadow(&self, strength: ZeroToOne) -> Color {
        self.dark.alpha(if self.is_dark { (strength * 1.7).min(1.0) } else { strength })
    }
}

fn front_from_left_to_right(scene: &Box, [from, to]: [f32; 2]) -> [Rgb; STOPS] {
    std::array::from_fn(|i| {
        let share = i as f32 / (STOPS - 1) as f32;
        scene.color_of_the_front([from + (to - from) * share, FOOT_OF_THE_SCENE])
    })
}

pub struct Shown {
    pub sight: Sight,
    pub is_in_dark_mode: bool,
    pub scene: Box,
    pub colours: Colours,
}

impl Shown {
    pub fn of(sight: &Sight, is_in_dark_mode: bool) -> Shown {
        let scene = scene(sight, is_in_dark_mode);
        let colours = Colours::of(&scene);
        Shown { sight: *sight, is_in_dark_mode, scene, colours }
    }
}

#[derive(Clone, Copy)]
pub struct Look {
    pub width: f32,
    pub news: Letters,
    pub label: Letters,
    pub colours: Colours,
}

impl Look {
    pub fn new(colours: Colours, cx: &Cx<State>) -> Look {
        Look::with_letters(colours, cx.window_size().0, times_the_letters(cx))
    }

    pub fn with_letters(colours: Colours, width: f32, times: f32) -> Look {
        let letters = |family| Letters { family, times };
        Look { width, news: letters(family::NEWS), label: letters(family::LABEL_IN_THE_NEWS), colours }
    }

    pub fn for_a_bar(self) -> Look {
        const LARGEST_LETTERS: f32 = 1.4;
        Look::with_letters(self.colours, self.width, self.news.times.min(LARGEST_LETTERS))
    }

    pub fn inner(&self) -> f32 {
        (self.width - 2.0 * MARGIN).max(1.0)
    }

    pub fn has_large_letters(&self) -> bool {
        self.news.times > 1.25
    }

    pub fn tell(&self, words: impl Into<String>, size: Size) -> El {
        self.news.tell_within(self.inner(), words, size, self.colours.on_the_front.ink)
    }

    pub fn note(&self, words: impl Into<String>) -> El {
        self.label.tell(words, NAME, self.colours.on_the_front.quiet)
    }

    pub fn front(&self, shown: &Shown, zoom: f32) -> El {
        let half = self.width / zoom / 2.0;
        paper(&front_from_left_to_right(&shown.scene, [180.0 - half, 180.0 + half]))
    }

    pub fn floating(&self) -> El {
        el().radius(2.0).fill(self.colours.card.into()).shadow(14.0, 26.0, self.colours.shadow(0.42))
    }
}
