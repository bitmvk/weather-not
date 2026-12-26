use super::block::{Block, SignAt, count};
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
const SIGNS_OF_THE_POINTER: usize = 2;

type Fact = (String, String);

pub struct Card {
    pub across: [Column; 2],
    pub top: Row,
    pub rows: usize,
    pub sign_of_the_line: usize,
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
        let amount = amount.map(|amount| {
            let whole = (starting_with_a_capital(report.fall_in(hour).name()), amount);
            if fits(&whole) { whole } else { (String::new(), whole.1) }
        });
        std::iter::once((sky.to_owned(), String::new())).chain(amount).collect()
    };
    let facts = report.facts_of(hour).into_iter().flat_map(|fact| {
        let whole = (fact.name.to_owned(), fact.value_with_unit());
        let in_short = (starting_with_a_capital(fact.name_in_short), fact.value);
        match (fits(&whole), fits(&in_short)) {
            (true, _) => vec![whole],
            (false, true) => vec![in_short],
            (false, false) => vec![(whole.0, String::new()), (String::new(), whole.1)],
        }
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
        block.boxed([from, to], [0, self.rows], ink);
        let [left, right] = [from, to].map(|column| block.sign_at([column, 0]).column);
        let column = self.sign_of_the_line.clamp(left + 1, right - 1 - SIGNS_OF_THE_POINTER);
        match self.side {
            Side::Below => block.draw(SignAt { column, row: 0 }, r"/\", ink),
            Side::Above => {
                let on_the_lower_border = block.sign_at([0, self.rows]).row - 1;
                block.draw(SignAt { column, row: on_the_lower_border }, r"\/", ink);
            }
        }
        let within = between_the_borders(self.across);
        let facts = facts(report, hour, within[1] - within[0]);
        let has_a_rule = self.rows > BORDERS + facts.len();
        for (i, (name, value)) in facts.iter().enumerate() {
            let below_the_rule = usize::from(has_a_rule && i > 0);
            let row = 1 + i + below_the_rule;
            match (name.as_str(), value.as_str()) {
                (name, "") => block.say([within[0], row], name, ink),
                ("", value) => block.say_up_to([within[1], row], value, ink),
                (name, value) => block.fact(row, within, name, value),
            }
        }
        if has_a_rule {
            block.rule(2, within, ink);
        }
        let [beside, under] = [[to, SHADOW], [from + SHADOW, self.rows]].map(|at| block.sign_at(at));
        let [wide, tall] = [to - from, self.rows - SHADOW].map(|letters| letters * paper.finer());
        for row in 0..tall {
            block.draw(beside.down(row), &":".repeat(paper.finer()), shade.quiet);
        }
        for row in 0..paper.finer() {
            block.draw(under.down(row), &":".repeat(wide), shade.quiet);
        }
        let ground = |[from, to]: [Column; 2], foot: Row| {
            let under_the_words_above = paper.words_hang_below_their_row_by();
            el().absolute(paper.x(from), under_the_words_above)
                .size(paper.wide(to - from), paper.tall(foot) - under_the_words_above)
        };
        let in_the_shade = if shade.is_dark { shade.hole } else { shade.stripe };
        let shadow = ground([from, to + SHADOW], self.rows + SHADOW).fill(in_the_shade.into());
        let window = ground(self.across, self.rows);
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
