use super::hours::letters_that_fit;
use super::plate::{Letters, Plate, Row, Side, Tone, Words};
use super::stack::Sizes;
use crate::report::Report;
use crate::ui::design::{button_that_closes_the_details, details_read_aloud};
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::weather::Hour;
use rune::{El, Shape, canvas, el};
use std::f32::consts::PI;

const AROUND_THE_FLAPS: f32 = 6.0;
const BETWEEN: f32 = 3.0;
const TITLE: Letters = Letters::new(20.0, 600.0);
const NAME: Letters = Letters::new(11.0, 500.0);
const VALUE: Letters = Letters::new(17.0, 600.0);
const TALL_OF_THE_TITLE: f32 = 35.0;
const TALL_OF_A_FACT: f32 = 41.0;
const POINTER: f32 = 7.5;
pub const FROM_THE_ROW: f32 = 9.0;

pub struct Card {
    pub place: [f32; 4],
    pub x_of_the_line: f32,
    pub is_above_its_row: bool,
}

fn facts(report: &Report, hour: &Hour) -> Vec<(&'static str, String)> {
    let likely = report.likely_from_and_to(hour).map(|[least, most]| {
        let is_below_zero = !least.starts_with(|sign: char| sign.is_ascii_digit());
        let margin = report.units.margin(hour.margin.unwrap_or(0.0));
        ("Likely", if is_below_zero { margin } else { format!("{}\u{2013}{most}", least.trim_end_matches('°')) })
    });
    report.facts_of(hour).into_iter().map(|fact| (fact.name, fact.value)).chain(likely).collect()
}

fn facts_in_a_row(sizes: &Sizes, wide: f32) -> usize {
    const IN_A_ROW_WITH_USUAL_LETTERS: f32 = 3.0;
    const LEAST_FOR_A_FACT: f32 = 50.0;
    let fit = (wide - 2.0 * AROUND_THE_FLAPS) / (LEAST_FOR_A_FACT * sizes.times + BETWEEN);
    fit.clamp(1.0, IN_A_ROW_WITH_USUAL_LETTERS) as usize
}

pub fn tall(sizes: &Sizes, report: &Report, hour: &Hour, wide: f32) -> f32 {
    let rows = facts(report, hour).len().div_ceil(facts_in_a_row(sizes, wide)) as f32;
    2.0 * AROUND_THE_FLAPS + (TALL_OF_THE_TITLE + rows * TALL_OF_A_FACT) * sizes.times + rows * BETWEEN
}

impl Card {
    fn title(&self, sizes: &Sizes, report: &Report, hour: &Hour) -> Plate {
        const FROM_THE_EDGE: f32 = 10.0;
        let [left, _, wide, _] = self.place;
        let wide = wide - 2.0 * AROUND_THE_FLAPS;
        let (sky, amount) = report.sky_and_amount(hour);
        let room = wide - 2.0 * FROM_THE_EDGE;
        let both = amount.as_ref().map_or_else(|| sky.to_owned(), |amount| format!("{sky}  {amount}"));
        let letters = letters_that_fit(TITLE.times(sizes.times), &both, room);
        let plate = Plate::new(left + AROUND_THE_FLAPS, wide, Tone::Card);
        let plate = plate.saying(Words::new(sky, letters, Side::Left(FROM_THE_EDGE)));
        match amount {
            Some(amount) => plate.saying(Words::new(amount, letters, Side::Right(FROM_THE_EDGE))),
            None => plate,
        }
    }

    pub fn flaps(&self, sizes: &Sizes, report: &Report, hour: &Hour) -> Vec<Row> {
        const BESIDE_THE_WORDS: f32 = 3.0;
        const SHARE_ABOVE_THE_MIDDLE: f32 = 0.24;
        const SHARE_BELOW_IT: f32 = 0.18;
        let [left, top, wide, height] = self.place;
        let facts = facts(report, hour);
        let in_a_row = facts_in_a_row(sizes, wide);
        let rows = facts.len().div_ceil(in_a_row) as f32;
        let larger = (height - tall(sizes, report, hour, wide)) / (rows + 1.0);
        let title = Row {
            key: "card".to_owned(),
            y: top + AROUND_THE_FLAPS,
            tall: TALL_OF_THE_TITLE * sizes.times + larger,
            plates: vec![self.title(sizes, report, hour)],
        };
        let tall = TALL_OF_A_FACT * sizes.times + larger;
        let below_the_title = title.y + title.tall + BETWEEN;
        let rows = facts.chunks(in_a_row).enumerate().map(|(i, facts)| {
            let count = facts.len() as f32;
            let wide = (wide - 2.0 * AROUND_THE_FLAPS - (count - 1.0) * BETWEEN) / count;
            let plates = facts.iter().enumerate().map(|(k, (name, value))| {
                let words = |words: &str, letters: Letters, lower: f32| {
                    let letters = letters_that_fit(letters.times(sizes.times), words, wide - 2.0 * BESIDE_THE_WORDS);
                    Words::new(words, letters, Side::Middle).lower_by(lower * tall)
                };
                Plate::new(left + AROUND_THE_FLAPS + k as f32 * (wide + BETWEEN), wide, Tone::Fact)
                    .saying(words(name, NAME, -SHARE_ABOVE_THE_MIDDLE).quiet())
                    .saying(words(value, VALUE, SHARE_BELOW_IT))
            });
            let y = below_the_title + i as f32 * (tall + BETWEEN);
            Row { key: format!("card {i}"), y, tall, plates: plates.collect() }
        });
        std::iter::once(title).chain(rows).collect()
    }

    pub fn case(&self) -> El {
        const TOP: Rgb = rgb(0x3B3B3F);
        const FOOT: Rgb = rgb(0x2C2C2F);
        const CORNER: f32 = 7.0;
        const EDGE: f32 = 1.0;
        const WELL: f32 = 2.0;
        let [left, top, wide, tall] = self.place;
        let x = self.x_of_the_line - left;
        let (y, tip, color) =
            if self.is_above_its_row { (tall - EDGE, tall + POINTER, FOOT) } else { (EDGE, -POINTER, TOP) };
        let pointer = Shape::new().triangles([[x - POINTER, y], [x + POINTER, y], [x, tip]], [color.into()]);
        let well = AROUND_THE_FLAPS - WELL;
        let board = el()
            .size(wide, tall)
            .radius(CORNER)
            .linear_gradient(PI, [(0.0, TOP.into()), (1.0, FOOT.into())])
            .shadow(8.0, 22.0, rgb(0x000000).alpha(0.8))
            .border(EDGE, WHITE.alpha(0.16));
        let well = el()
            .absolute(well, well)
            .size(wide - 2.0 * well, tall - 2.0 * well)
            .radius(CORNER - WELL - EDGE)
            .fill(rgb(0x050505).into());
        el().absolute(left, top)
            .size(wide, tall)
            .inert()
            .child(board)
            .child(canvas(pointer).absolute(0.0, 0.0).size(wide, tall))
            .child(well)
    }

    pub fn button(&self, report: &Report, hour: &Hour) -> El {
        let [left, top, wide, tall] = self.place;
        button_that_closes_the_details()
            .key("bubble")
            .absolute(left, top)
            .size(wide, tall)
            .child(details_read_aloud(report, hour))
    }
}
