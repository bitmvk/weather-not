use super::block::{Block, count};
use super::paper::{Column, Paper, Row};
use crate::report::Report;
use crate::ui::design::album::Album;
use crate::ui::design::wrapping::starting_with_a_capital;
use crate::ui::design::{button_that_closes_the_details, details_read_aloud};
use crate::ui::tide::Side;
use crate::weather::Hour;
use rune::{El, el};

const BESIDE_THE_WORDS: usize = 2;
const BORDERS: usize = 2;
pub const SHADOW: usize = 1;

type Fact = (String, String);

pub struct Card {
    pub across: [Column; 2],
    pub top: Row,
    pub rows: usize,
    pub line: Column,
    pub side: Side,
}

fn facts(report: &Report, hour: &Hour, wide: usize) -> Vec<Fact> {
    let fits = |(name, value): &Fact| count(name) + 1 + count(value) <= wide;
    let (sky, amount) = report.sky_and_amount(hour);
    let named = match &amount {
        Some(amount) => (sky.to_owned(), amount.clone()),
        None => ("Sky".to_owned(), sky.to_owned()),
    };
    let falls = if fits(&named) {
        vec![named]
    } else {
        let amount = amount.map(|amount| (starting_with_a_capital(report.fall_in(hour).name()), amount));
        std::iter::once((sky.to_owned(), String::new())).chain(amount).collect()
    };
    let facts = report.facts_of(hour).into_iter().map(|fact| {
        let whole = (fact.name.to_owned(), fact.value_with_unit());
        if fits(&whole) { whole } else { (starting_with_a_capital(fact.name_in_short), fact.value) }
    });
    let likely = report.likely_from_and_to(hour).map(|[least, most]| {
        let whole = ("Likely".to_owned(), format!("{least} to {most}"));
        if fits(&whole) { whole } else { ("Likely".to_owned(), report.units.margin(hour.margin.unwrap_or(0.0))) }
    });
    falls.into_iter().chain(facts).chain(likely).collect()
}

fn between_the_borders([from, to]: [Column; 2]) -> [Column; 2] {
    [from + BESIDE_THE_WORDS, to - BESIDE_THE_WORDS]
}

pub fn rows(report: &Report, hour: &Hour, across: [Column; 2]) -> usize {
    let [from, to] = between_the_borders(across);
    BORDERS + facts(report, hour, to - from).len()
}

impl Card {
    pub fn view(&self, paper: &Paper, album: &Album, report: &Report, hour: &Hour) -> El {
        let inverted = paper.with_inks(paper.inks.inverted());
        let (ink, shade) = (inverted.inks.black, paper.inks);
        let [from, to] = self.across;
        let mut block = Block::new(inverted, self.rows + SHADOW);
        block.boxed([from, to], [0, self.rows - 1], ink);
        let line = self.line.clamp(from + 1, to - 2);
        match self.side {
            Side::Below => block.draw([line, 0], "^", ink),
            Side::Above => block.draw([line, self.rows - 1], "v", ink),
        }
        let within = between_the_borders(self.across);
        let facts = facts(report, hour, within[1] - within[0]);
        let has_a_rule = self.rows > BORDERS + facts.len();
        for (i, (name, value)) in facts.iter().enumerate() {
            let below_the_rule = usize::from(has_a_rule && i > 0);
            let row = 1 + i + below_the_rule;
            if value.is_empty() {
                block.say([within[0], row], name, ink);
            } else {
                block.fact(row, within, name, value);
            }
        }
        if has_a_rule {
            block.rule_without_a_title(2, within, ink);
        }
        for row in SHADOW..self.rows {
            block.draw([to, row], ":", shade.quiet);
        }
        block.draw([from + SHADOW, self.rows], &":".repeat(to - from), shade.quiet);
        let ground = |[from, to]: [Column; 2], [top, foot]: [Row; 2]| {
            el().absolute(paper.x(from), paper.tall(top)).size(paper.wide(to - from), paper.tall(foot - top))
        };
        let in_the_shade = if shade.is_dark { shade.hole } else { shade.stripe };
        let shadow = ground([from, to + SHADOW], [0, self.rows + SHADOW]).fill(in_the_shade.into());
        let window = ground(self.across, [0, self.rows]);
        let button = button_that_closes_the_details()
            .key("bubble")
            .absolute(paper.x(from), 0.0)
            .size(paper.wide(to - from), paper.tall(self.rows))
            .child(details_read_aloud(report, hour));
        el().absolute(0.0, paper.tall(self.top))
            .size(paper.width, paper.tall(self.rows + SHADOW))
            .child(shadow)
            .child(window.fill(inverted.inks.paper.into()))
            .child(block.print(album, "card").absolute(0.0, 0.0).inert())
            .child(button)
    }
}
