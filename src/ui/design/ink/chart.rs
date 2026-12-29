use super::look::Colours;
use crate::shown::PlaceForFacts;
use crate::ui::design::floating_card::x_of_the_line;
use crate::ui::design::hours_on_a_page::{Marks, WordsInARow};
use crate::ui::design::numbers_in_pixels::{CONSTANTS, Samples};
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::{Parameters, Source};
use crate::units::ZeroToOne;
use rune::{El, ImageFilter, Pixels, el};

static CHART: Source = Source::new(
    concat!(
        include_str!("../numbers_in_pixels.wgsl"),
        include_str!("../edge_in_samples.wgsl"),
        include_str!("hills_of_chance.wgsl"),
        include_str!("night.wgsl"),
        include_str!("chart.wgsl")
    ),
    &[
        ("SAMPLES", SAMPLES as f32),
        ("MOST_TURNS", MOST_TURNS_IN_A_DAY as f32),
        ("MOST_FACTS", MOST_FACTS as f32),
        CONSTANTS[0],
        CONSTANTS[1],
        CONSTANTS[2],
    ],
);

static MARKS: Source = Source::new(
    concat!(
        include_str!("../numbers_in_pixels.wgsl"),
        include_str!("../edge_in_samples.wgsl"),
        include_str!("hills_of_chance.wgsl"),
        include_str!("night.wgsl"),
        include_str!("marks.wgsl")
    ),
    &[
        ("SAMPLES", SAMPLES as f32),
        ("MOST_TURNS", MOST_TURNS_IN_A_DAY as f32),
        CONSTANTS[0],
        CONSTANTS[1],
        CONSTANTS[2],
    ],
);

const SAMPLES: usize = 1024;
const MOST_FACTS: usize = PlaceForFacts::TheHours.most();
const MOST_TURNS_IN_A_DAY: usize = 4;
const RAIN_ON_PAPER: Rgb = rgb(0x6B7B82);
const RAIN_ON_INK: Rgb = rgb(0x7E929A);

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub until: f32,
    pub is_dark: bool,
    pub rain: ZeroToOne,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    pub from: f32,
    pub until: f32,
    pub is_into_the_dark: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub colours: Colours,
    pub width: f32,
    pub tall: f32,
    pub tall_of_an_hour: f32,
    pub panel: [f32; 2],
    pub line: Vec<[f32; 2]>,
    pub likely: Vec<[f32; 2]>,
    pub rows: Vec<Row>,
    pub turns: Vec<Turn>,
    pub end_of_the_words_of_a_turn: f32,
    pub where_it_rains: [f32; 2],
    pub words_in_the_rain: Vec<WordsInARow>,
}

impl Chart {
    fn samples(&self) -> Samples {
        Samples { count: SAMPLES, tall: self.tall }
    }

    pub fn pixels(&self) -> Pixels {
        let sampled = |edge: &[[f32; 2]]| self.samples().numbers(|y| x_of_the_line(edge, y));
        let rows = (0..SAMPLES).flat_map(|i| {
            let y = i as f32 * self.samples().between();
            let at = self.rows.partition_point(|row| row.until <= y).min(self.rows.len() - 1);
            let row = &self.rows[at];
            let below = ((row.until - y) / self.tall_of_an_hour).clamp(0.0, 1.0);
            let level = |share: ZeroToOne| (share * f32::from(u8::MAX)).round() as u8;
            [if row.is_dark { u8::MAX } else { 0 }, level(row.rain), level(below), u8::MAX]
        });
        let of_the_rows: Vec<u8> = rows.collect();
        let warm_edge = sampled(&self.likely);
        let cold_edge = self.samples().numbers(|y| 2.0 * x_of_the_line(&self.line, y) - x_of_the_line(&self.likely, y));
        Pixels::from_rgba(SAMPLES as u32, 4, [sampled(&self.line), warm_edge, cold_edge, of_the_rows].concat())
    }

    fn parameters_of_the_night(&self) -> Parameters {
        assert!(self.turns.len() <= MOST_TURNS_IN_A_DAY, "the sun rises and sets once a day");
        let mut turns = self.turns.clone();
        turns.resize(MOST_TURNS_IN_A_DAY, Turn::default());
        let numbers = |turn: &Turn| [turn.from, turn.until, turn.is_into_the_dark.into()];
        let turns: Vec<f32> = turns.iter().flat_map(numbers).collect();
        Parameters::default()
            .with("BETWEEN", &[self.samples().between()])
            .with("PANEL", &self.panel)
            .with("TURNS", &turns)
            .with("END_OF_THE_WORDS", &[self.end_of_the_words_of_a_turn])
            .with("INK", &self.colours.ink.0)
            .with("PAPER", &self.colours.paper.0)
    }

    pub fn in_the_ink_of_the_ground_below(&self, marks_in_ink_on_paper: Marks, pixels: &Pixels) -> El {
        let Marks { el, left, are_on_the_line } = marks_in_ink_on_paper;
        let shader = self
            .parameters_of_the_night()
            .with("LEFT_OF_THE_MARKS", &[left])
            .with("IS_ON_THE_LINE", &[are_on_the_line.into()])
            .of(&MARKS)
            .texture(pixels);
        el.image_filter(ImageFilter::Nearest).shader(shader)
    }

    pub fn view(&self, pixels: &Pixels) -> El {
        let sides = |words: &WordsInARow| [words.from_left_to_right, words.from_top_to_foot];
        let mut words_in_the_rain: Vec<[[f32; 2]; 2]> = self.words_in_the_rain.iter().map(sides).collect();
        words_in_the_rain.resize(MOST_FACTS, [[0.0; 2]; 2]);
        let shader = self
            .parameters_of_the_night()
            .with("TALL_OF_AN_HOUR", &[self.tall_of_an_hour])
            .with("SINCE_AND_UNTIL", &[self.line[0][0], self.line[self.line.len() - 1][0]])
            .with("WHERE_IT_RAINS", &self.where_it_rains)
            .with("WORDS_IN_THE_RAIN", words_in_the_rain.as_flattened().as_flattened())
            .with("RAIN_ON_PAPER", &RAIN_ON_PAPER.0)
            .with("RAIN_ON_INK", &RAIN_ON_INK.0)
            .of(&CHART)
            .texture(pixels);
        el().size(self.width, self.tall).image_filter(ImageFilter::Nearest).shader(shader)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_can_be_seen_by_day_and_at_night() {
        const LEAST_CONTRAST_OF_A_MARK: f32 = 3.0;
        for Colours { paper, ink, .. } in [false, true].map(Colours::of) {
            for (rain, ground) in [(RAIN_ON_PAPER, paper), (RAIN_ON_INK, ink)] {
                assert!(rain.contrast(ground) >= LEAST_CONTRAST_OF_A_MARK, "{rain:?} on {ground:?}");
            }
        }
    }
}
