use super::plate::{Letters, Plate, Side, Tone, Words};
use super::stack::{Sizes, rows_that_fit};
use crate::report::{MOST_FACTS_OF_AN_HOUR, Report};
use crate::ui::design::button_that_closes_the_details;
use crate::weather::Hour;
use rune::El;

const FROM_THE_EDGE: f32 = 14.0;
const ABOVE: f32 = 11.0;
const TITLE: f32 = 30.0;
const SENTENCE: f32 = 20.0;
const FACT: f32 = 19.0;
const BESIDE_THE_HINGE: f32 = 9.0;
const BETWEEN_TWO_FACTS: f32 = 26.0;
const THE_LIKELY_RANGE: usize = 1;

fn sentences(sizes: &Sizes, report: &Report, hour: &Hour) -> Vec<String> {
    let fall = report.fall_in(hour);
    let chance = fall.chance.as_ref().map_or(String::new(), |chance| format!("{chance} chance, "));
    let words = format!(
        "{}, {chance}{} of {}. Feels {}.",
        hour.sky.name(),
        fall.amount_with_unit,
        fall.name(),
        report.units.temp(hour.feels)
    );
    rows_that_fit(&words, letters_of_a_sentence(sizes), sizes.inner() - 2.0 * FROM_THE_EDGE)
}

fn letters_of_a_sentence(sizes: &Sizes) -> Letters {
    sizes.letters(14.5, 500.0)
}

fn facts(report: &Report, hour: &Hour) -> Vec<(&'static str, String)> {
    let likely = hour.margin.map(|margin| {
        let [least, most] = [hour.temp - margin, hour.temp + margin].map(|celsius| report.units.temp(celsius));
        ("Likely", format!("{least} to {most}"))
    });
    let facts = report.facts_of(hour).into_iter().map(|fact| (fact.name, fact.value_with_unit()));
    facts.chain(likely).collect()
}

fn facts_in_a_row(sizes: &Sizes) -> usize {
    const LEAST_FOR_A_FACT: f32 = 132.0;
    let room = sizes.inner() - 2.0 * FROM_THE_EDGE;
    if room >= 2.0 * LEAST_FOR_A_FACT * sizes.times + BETWEEN_TWO_FACTS { 2 } else { 1 }
}

pub fn tall(sizes: &Sizes, report: &Report, hour: &Hour) -> f32 {
    let above = ABOVE + (TITLE + SENTENCE * sentences(sizes, report, hour).len() as f32) * sizes.times;
    let rows = (MOST_FACTS_OF_AN_HOUR + THE_LIKELY_RANGE).div_ceil(facts_in_a_row(sizes)) as f32;
    let below = BESIDE_THE_HINGE + rows * FACT * sizes.times;
    2.0 * (above.max(below) + BESIDE_THE_HINGE)
}

pub fn plate(sizes: &Sizes, report: &Report, hour: &Hour, tall: f32) -> Plate {
    let times = sizes.times;
    let title = sizes.letters(28.0, 600.0);
    let from_the_middle = |y: f32| y - tall / 2.0;
    let title_at = from_the_middle(ABOVE + TITLE * times / 2.0);
    let mut plate = Plate::new(sizes.margin, sizes.inner(), Tone::Card)
        .in_strips()
        .saying(Words::new(report.name_of(hour), title, Side::Left(FROM_THE_EDGE)).lower_by(title_at));
    plate =
        plate.saying(Words::new(report.units.temp(hour.temp), title, Side::Right(FROM_THE_EDGE)).lower_by(title_at));
    for (i, words) in sentences(sizes, report, hour).into_iter().enumerate() {
        let y = ABOVE + (TITLE + SENTENCE * (i as f32 + 0.5)) * times;
        let words = Words::new(words, letters_of_a_sentence(sizes), Side::Left(FROM_THE_EDGE));
        plate = plate.saying(words.lower_by(from_the_middle(y)));
    }
    let in_a_row = facts_in_a_row(sizes);
    let wide = (sizes.inner() - 2.0 * FROM_THE_EDGE - (in_a_row - 1) as f32 * BETWEEN_TWO_FACTS) / in_a_row as f32;
    for (i, (name, value)) in facts(report, hour).into_iter().enumerate() {
        let left = FROM_THE_EDGE + (i % in_a_row) as f32 * (wide + BETWEEN_TWO_FACTS);
        let y = BESIDE_THE_HINGE + ((i / in_a_row) as f32 + 0.5) * FACT * times;
        let name = Words::new(name, sizes.letters(14.0, 500.0), Side::Left(left));
        let value = Words::new(value, sizes.letters(14.0, 600.0), Side::Right(sizes.inner() - left - wide));
        plate = plate.saying(name.quiet().lower_by(y)).saying(value.lower_by(y));
    }
    plate
}

pub fn button() -> El {
    button_that_closes_the_details().key("bubble")
}
