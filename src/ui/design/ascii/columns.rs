use super::block::count;
use super::paper::{Column, Ink, Paper};
use super::vignettes::{COLUMNS_OF_A_SKY, ROWS_OF_A_SKY};
use crate::report::Report;
use crate::units::{ZeroToOne, initials_of_the_compass};
use crate::weather::Hour;

const SPACE: usize = 1;
pub const COLUMNS_OF_THE_STROKES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    UnderTheTime,
    BesideTheRange,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Below {
    Nothing,
    Words(String),
    StrokesOfRain(ZeroToOne),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FactOfAnHour {
    pub value: String,
    pub below: Below,
    pub on_a_row_of_its_own: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
    pub head: &'static str,
    pub stands: Stands,
    pub ink: Ink,
    pub of_every_hour: Vec<FactOfAnHour>,
}

impl Fact {
    fn columns(&self) -> usize {
        let columns_of_an_hour = |hour: &FactOfAnHour| {
            let below = match &hour.below {
                Below::Nothing => 0,
                Below::Words(words) => count(words),
                Below::StrokesOfRain(_) => COLUMNS_OF_THE_STROKES,
            };
            count(&hour.value).max(below)
        };
        self.of_every_hour.iter().map(columns_of_an_hour).fold(count(self.head), usize::max)
    }
}

pub fn facts_shown(report: &Report, hours: &[Hour]) -> Vec<Fact> {
    let units = report.units;
    let fact = |head, stands, ink, of_an_hour: &dyn Fn(&Hour) -> FactOfAnHour| Fact {
        head,
        stands,
        ink,
        of_every_hour: hours.iter().map(of_an_hour).collect(),
    };
    let feels = fact("Feels", Stands::UnderTheTime, Ink::Quiet, &|hour| {
        let value = units.temp(hour.feels);
        FactOfAnHour { on_a_row_of_its_own: format!("Feels {value}"), value, below: Below::Nothing }
    });
    let falls = report.what_falls_in(hours).unwrap_or_default();
    let rain = fact(falls, Stands::BesideTheRange, Ink::Blue, &|hour| {
        let value = report.rain_of(hour, hours);
        FactOfAnHour { on_a_row_of_its_own: value.clone(), value, below: Below::StrokesOfRain(hour.wetness()) }
    });
    let wind = fact(units.wind_unit(), Stands::BesideTheRange, Ink::Black, &|hour| {
        let (value, from) = (units.wind(hour.wind), initials_of_the_compass(hour.wind_from));
        let on_a_row_of_its_own = format!("{} {from}", units.wind_with_unit(hour.wind));
        FactOfAnHour { on_a_row_of_its_own, value, below: Below::Words(from) }
    });
    vec![feels, rain, wind]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    Time,
    Sky,
    Temperature,
    Range,
    Fact(usize),
}

#[derive(Clone, Copy, Debug)]
enum Width {
    Columns(usize),
    WhatIsLeft { at_least: usize },
}

impl Width {
    fn least(self) -> usize {
        match self {
            Width::Columns(columns) | Width::WhatIsLeft { at_least: columns } => columns,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub shows: Shows,
    pub across: [Column; 2],
}

fn least_columns(columns: &[(Shows, Width)]) -> usize {
    columns.iter().map(|(_, width)| width.least() + SPACE).sum::<usize>() - SPACE
}

fn side_by_side(columns: &[(Shows, Width)], [first, end]: [Column; 2]) -> Option<Vec<Placed>> {
    let left_over = (end - first).checked_sub(least_columns(columns))?;
    let mut next = first;
    let place = |&(shows, width): &(Shows, Width)| {
        let wide = match width {
            Width::Columns(columns) => columns,
            Width::WhatIsLeft { at_least } => at_least + left_over,
        };
        let across = [next, next + wide];
        next = across[1] + SPACE;
        Placed { shows, across }
    };
    Some(columns.iter().map(place).collect())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Columns {
    pub placed: Vec<Placed>,
    pub are_facts_on_rows_of_their_own: bool,
    rows_of_the_facts: usize,
}

const TIME: &str = "Time";
const SKY: &str = "Sky";
const TEMPERATURE: &str = "Temp";

impl Columns {
    pub fn new(paper: &Paper, name: usize, temperature: usize, facts: &[Fact]) -> Columns {
        const NARROWEST_RANGE: usize = 6;
        let on_the_paper = [paper.first, paper.end];
        let under_the_time = facts.iter().filter(|fact| fact.stands == Stands::UnderTheTime);
        let name = under_the_time.map(Fact::columns).fold(name, usize::max);
        let time = (Shows::Time, Width::Columns(name));
        let sky = (Shows::Sky, Width::Columns(COLUMNS_OF_A_SKY));
        let temperature = (Shows::Temperature, Width::Columns(temperature.max(count(TEMPERATURE))));
        let range = |at_least| (Shows::Range, Width::WhatIsLeft { at_least });

        let beside = facts.iter().enumerate().filter(|(_, fact)| fact.stands == Stands::BesideTheRange);
        let beside = beside.enumerate().map(|(k, (i, fact))| {
            let away_from_the_fact_before = if k > 0 { SPACE } else { 0 };
            (Shows::Fact(i), Width::Columns(away_from_the_fact_before + fact.columns()))
        });
        let in_one_line: Vec<_> = [time, sky, temperature, range(NARROWEST_RANGE)].into_iter().chain(beside).collect();
        if let Some(placed) = side_by_side(&in_one_line, on_the_paper) {
            return Columns { placed, are_facts_on_rows_of_their_own: false, rows_of_the_facts: 0 };
        }
        let without_the_facts = [time, sky, range(1), temperature];
        let least = least_columns(&without_the_facts);
        let past_the_edge_of_a_tiny_window = [paper.first, paper.end.max(paper.first + least)];
        let placed = side_by_side(&without_the_facts, past_the_edge_of_a_tiny_window).expect("room for the least");
        Columns { placed, are_facts_on_rows_of_their_own: true, rows_of_the_facts: facts.len().div_ceil(2) }
    }

    pub fn across(&self, shows: Shows) -> [Column; 2] {
        self.placed.iter().find(|placed| placed.shows == shows).expect("a column that is always there").across
    }

    pub fn rows_of_an_hour(&self) -> usize {
        ROWS_OF_A_SKY + self.rows_of_the_facts
    }

    pub fn rows_of_the_heads(&self) -> usize {
        if self.are_facts_on_rows_of_their_own { 0 } else { 2 }
    }

    pub fn heads(&self, facts: &[Fact]) -> Vec<([usize; 2], &'static str)> {
        if self.are_facts_on_rows_of_their_own {
            return Vec::new();
        }
        let in_the_middle = |[from, to]: [Column; 2], head: &str| from + (to - from).saturating_sub(count(head)) / 2;
        let up_to_the_end = |[_, to]: [Column; 2], head: &str| to - count(head);
        let head_of = |placed: &Placed| {
            let across @ [from, to] = placed.across;
            let (column, head) = match placed.shows {
                Shows::Time => (from, TIME),
                Shows::Sky => (in_the_middle(across, SKY), SKY),
                Shows::Temperature => (up_to_the_end(across, TEMPERATURE), TEMPERATURE),
                Shows::Range => {
                    let head = if to - from >= count("Likely range") { "Likely range" } else { "Range" };
                    (in_the_middle(across, head), head)
                }
                Shows::Fact(i) => (up_to_the_end(across, facts[i].head), facts[i].head),
            };
            ([column, 0], head)
        };
        let [time, _] = self.across(Shows::Time);
        let under_the_time = facts.iter().filter(|fact| fact.stands == Stands::UnderTheTime);
        let under_the_time = under_the_time.enumerate().map(|(i, fact)| ([time, 1 + i], fact.head));
        self.placed.iter().map(head_of).chain(under_the_time).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::design::ascii::paper::tests::paper;

    fn fact(head: &'static str, stands: Stands, value: &str) -> Fact {
        let hour =
            FactOfAnHour { value: value.into(), below: Below::Nothing, on_a_row_of_its_own: format!("{head} {value}") };
        Fact { head, stands, ink: Ink::Black, of_every_hour: vec![hour] }
    }

    #[test]
    fn whatever_facts_are_shown_no_column_or_head_runs_into_the_next() {
        let all = [
            fact("Feels", Stands::UnderTheTime, "−12°"),
            fact("Rain", Stands::BesideTheRange, "100%"),
            fact("km/h", Stands::BesideTheRange, "104"),
            fact("UV", Stands::BesideTheRange, "11"),
            fact("Humid", Stands::BesideTheRange, "100%"),
        ];
        const NARROWEST_PHONE: usize = 320;
        for width in (1..=900).step_by(7) {
            for times in [0.85, 1.0, 1.3, 2.0] {
                for (temperature, shown) in [(2, 0), (3, 1), (4, 3), (4, 5)] {
                    let (paper, facts) = (paper(width as f32, times), &all[..shown]);
                    let columns = Columns::new(&paper, 5, temperature, facts);
                    let what = format!("{width} at {times}: {columns:?}");
                    assert!(columns.placed.windows(2).all(|pair| pair[0].across[1] < pair[1].across[0]), "{what}");
                    let end = columns.placed.last().expect("columns").across[1];
                    assert!(end == paper.end || width < NARROWEST_PHONE && end > paper.end, "{what}");
                    let mut heads = columns.heads(facts);
                    heads.sort_by_key(|&([column, row], _)| [row, column]);
                    for pair in heads.windows(2) {
                        let [([from, row], head), ([next, row_of_the_next], _)] = pair else { panic!("two heads") };
                        assert!(row != row_of_the_next || from + count(head) < *next, "{what}: {head}");
                    }
                }
            }
        }
    }

    #[test]
    fn facts_that_do_not_fit_beside_the_range_get_rows_of_their_own() {
        let facts = ["Rain", "km/h", "Gusts", "Cloud", "Humid"].map(|head| fact(head, Stands::BesideTheRange, "100%"));
        let columns = |facts: &[Fact]| Columns::new(&paper(360.0, 1.0), 5, 3, facts);
        assert_eq!(columns(&facts[..2]).rows_of_an_hour(), 2);
        let all = columns(&facts);
        assert!(all.are_facts_on_rows_of_their_own);
        assert_eq!(all.rows_of_an_hour(), 5);
    }
}
