use super::block::{Block, count};
use super::paper::{Column, Paper};
use crate::report::{MOST_FACTS_OF_AN_HOUR, Report};
use crate::ui::design::album::Album;
use crate::ui::design::button_that_closes_the_details;
use crate::ui::design::wrapping::{starting_with_a_capital, wrap};
use crate::ui::tide::Side;
use crate::weather::Hour;
use rune::{El, el};

const INSIDE_THE_BORDER: usize = 2;
const LARGE: usize = 2;
const BETWEEN_TWO_FACTS: usize = 3;

pub struct Card {
    block: Block,
}

fn inside(paper: &Paper) -> [Column; 2] {
    [paper.first + INSIDE_THE_BORDER, paper.end - INSIDE_THE_BORDER]
}

fn margin_beside_the_temperature(paper: &Paper, report: &Report, hour: &Hour) -> Option<String> {
    let [from, to] = inside(paper);
    let large = LARGE * (count(&report.name_of(hour)) + count(&report.units.temp(hour.temp)));
    let margin = report.units.margin(hour.margin?);
    (from + large + count(&margin) + 2 <= to).then_some(margin)
}

fn sentences(paper: &Paper, report: &Report, hour: &Hour) -> Vec<String> {
    let fall = report.fall_in(hour);
    let chance = fall.chance.as_ref().map_or(String::new(), |chance| format!(" {chance}"));
    let falls = format!("{}{chance}, {}", starting_with_a_capital(fall.name()), fall.amount_with_unit);
    let feels = format!("feels like {}", report.units.temp(hour.feels));
    let is_said_already = hour.sky.name().to_lowercase() == fall.name();
    let sky = if is_said_already { starting_with_a_capital(&feels) } else { format!("{}, {feels}", hour.sky.name()) };
    let margin = hour.margin.filter(|_| margin_beside_the_temperature(paper, report, hour).is_none());
    let likely = margin.map(|margin| format!("Likely {}", report.units.margin_in_words(margin)));
    let [from, to] = inside(paper);
    [falls, sky].iter().chain(&likely).flat_map(|words| wrap(words, to - from)).collect()
}

fn facts_in_a_row(paper: &Paper) -> usize {
    const LEAST_FOR_A_FACT: usize = 14;
    let [from, to] = inside(paper);
    if to - from >= 2 * LEAST_FOR_A_FACT + BETWEEN_TWO_FACTS { 2 } else { 1 }
}

pub fn rows(paper: &Paper, report: &Report, hour: &Hour) -> usize {
    const BORDERS_AND_RULE: usize = 3;
    BORDERS_AND_RULE
        + LARGE
        + sentences(paper, report, hour).len()
        + MOST_FACTS_OF_AN_HOUR.div_ceil(facts_in_a_row(paper))
}

pub fn card(paper: &Paper, report: &Report, hour: &Hour, line: Column, side: Side, rows: usize) -> Card {
    let ink = paper.inks.black;
    let [from, to] = inside(paper);
    let mut block = Block::new(*paper, rows);
    block.boxed([paper.first, paper.end], [0, rows - 1], ink);
    match side {
        Side::Below => block.draw([line, 0], "^", ink),
        Side::Above => block.draw([line, rows - 1], "v", ink),
    }
    let name = report.name_of(hour);
    let temperature = report.units.temp(hour.temp);
    let margin = margin_beside_the_temperature(paper, report, hour);
    let end_of_the_temperature = to - margin.as_deref().map_or(0, |margin| count(margin) + 1);
    block.say_large([from, 1], name, ink);
    block.say_large_degrees_up_to([end_of_the_temperature, 1], &temperature, ink);
    if let Some(margin) = margin {
        block.say_up_to([to, 2], margin, ink);
    }
    let sentences = sentences(paper, report, hour);
    for (i, words) in sentences.iter().enumerate() {
        block.say([from, 1 + LARGE + i], words, ink);
    }
    let rule = 1 + LARGE + sentences.len();
    block.rule_without_a_title(rule, [from, to], paper.inks.quiet);
    let in_a_row = facts_in_a_row(paper);
    let wide = (to - from - (in_a_row - 1) * BETWEEN_TWO_FACTS) / in_a_row;
    for (i, fact) in report.facts_of(hour).into_iter().enumerate() {
        let left = from + i % in_a_row * (wide + BETWEEN_TWO_FACTS);
        let whole = (fact.name.to_owned(), fact.value_with_unit());
        let fits = count(&whole.0) + 1 + count(&whole.1) <= wide;
        let (name, value) = if fits { whole } else { (starting_with_a_capital(fact.name_in_short), fact.value) };
        block.fact(rule + 1 + i / in_a_row, [left, left + wide], &name, &value);
    }
    Card { block }
}

impl Card {
    pub fn view(self, album: &Album) -> El {
        let (paper, rows) = (self.block.paper, self.block.rows());
        let ground = el()
            .absolute(paper.x(paper.first), 0.0)
            .size(paper.wide(paper.inside()), paper.tall(rows))
            .fill(paper.inks.paper.into());
        button_that_closes_the_details()
            .key("bubble")
            .size(paper.width, paper.tall(rows))
            .child(ground)
            .child(self.block.print(album, "card").absolute(0.0, 0.0))
    }
}
