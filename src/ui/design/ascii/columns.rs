use super::block::{COLUMNS_OF_THE_STROKES, count};
use super::paper::{Column, Ink, Paper, Row};
use super::vignettes::{COLUMNS_OF_A_SKY, ROWS_OF_A_SKY};
use crate::report::{self, Report};
use crate::shown::Fact;
use crate::units::{ZeroToOne, initials_of_the_compass};
use crate::weather::Hour;

const SPACE: usize = 1;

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
pub struct ValueOfAnHour {
    pub value: String,
    pub below: Below,
    pub without_a_head: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FactOfTheHours {
    pub head: &'static str,
    pub stands: Stands,
    pub ink: Ink,
    pub of_every_hour: Vec<ValueOfAnHour>,
}

impl FactOfTheHours {
    fn of(says: report::Column, hours: &[Hour]) -> FactOfTheHours {
        let of_an_hour = |(i, hour): (usize, &Hour)| {
            let (value, named) = (says.values[i].clone(), says.value_that_needs_no_head(i));
            match says.fact {
                Fact::ChanceOfRain => {
                    ValueOfAnHour { value, without_a_head: named, below: Below::StrokesOfRain(hour.wetness()) }
                }
                Fact::Wind => {
                    let from = initials_of_the_compass(hour.wind_from);
                    ValueOfAnHour { without_a_head: format!("{named} {from}"), value, below: Below::Words(from) }
                }
                _ => ValueOfAnHour { value, without_a_head: named, below: Below::Nothing },
            }
        };
        FactOfTheHours {
            head: if says.has_nothing_to_say() { "" } else { says.head },
            stands: if says.fact.sits_beside_the_temperature() { Stands::UnderTheTime } else { Stands::BesideTheRange },
            ink: match says.fact {
                fact if fact.sits_beside_the_temperature() => Ink::Quiet,
                fact if fact.is_about_water() => Ink::Blue,
                _ => Ink::Black,
            },
            of_every_hour: hours.iter().enumerate().map(of_an_hour).collect(),
        }
    }

    fn widest(&self, columns_of_an_hour: impl Fn(&ValueOfAnHour) -> usize) -> usize {
        self.of_every_hour.iter().map(columns_of_an_hour).max().unwrap_or(0)
    }

    fn columns_with_its_head(&self) -> usize {
        let columns_of_an_hour = |hour: &ValueOfAnHour| {
            let below = match &hour.below {
                Below::Nothing => 0,
                Below::Words(words) => count(words),
                Below::StrokesOfRain(_) => COLUMNS_OF_THE_STROKES,
            };
            count(&hour.value).max(below)
        };
        self.widest(columns_of_an_hour).max(count(self.head))
    }

    fn columns_without_a_head(&self) -> usize {
        self.widest(|hour| count(&hour.without_a_head))
    }
}

pub fn facts_from_under_the_time_on(report: &Report, hours: &[Hour]) -> Vec<FactOfTheHours> {
    let mut facts: Vec<_> = report.columns(hours).into_iter().map(|says| FactOfTheHours::of(says, hours)).collect();
    facts.sort_by_key(|fact| fact.stands == Stands::BesideTheRange);
    facts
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnderTheHour {
    pub fact: usize,
    pub row: Row,
    pub is_at_the_end: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Columns {
    pub placed: Vec<Placed>,
    pub under_the_hour: Vec<UnderTheHour>,
    pub have_heads: bool,
}

const TIME: &str = "Time";
const SKY: &str = "Sky";
const TEMPERATURE: &str = "Temp";

impl Columns {
    pub fn new(paper: &Paper, name: usize, temperature: usize, facts: &[FactOfTheHours]) -> Columns {
        Columns::with_heads(paper, name, temperature, facts)
            .unwrap_or_else(|| Columns::without_heads(paper, name, temperature, facts))
    }

    fn with_heads(paper: &Paper, name: usize, temperature: usize, facts: &[FactOfTheHours]) -> Option<Columns> {
        const NARROWEST_RANGE: usize = 5;
        const FEWEST_BESIDE_THE_RANGE_WHILE_OTHERS_ARE_NOT: usize = 2;
        let first_beside = facts.iter().take_while(|fact| fact.stands == Stands::UnderTheTime).count();
        let name = facts[..first_beside].iter().map(FactOfTheHours::columns_with_its_head).fold(name, usize::max);
        let always = [
            (Shows::Time, Width::Columns(name)),
            (Shows::Sky, Width::Columns(COLUMNS_OF_A_SKY)),
            (Shows::Temperature, Width::Columns(temperature.max(count(TEMPERATURE)))),
            (Shows::Range, Width::WhatIsLeft { at_least: NARROWEST_RANGE }),
        ];
        let place_all_before = |end: usize, between_the_facts: usize| {
            let beside = facts[first_beside..end].iter().enumerate().map(|(k, fact)| {
                let away_from_the_fact_before = if k > 0 { between_the_facts - SPACE } else { 0 };
                let columns = away_from_the_fact_before + fact.columns_with_its_head();
                (Shows::Fact(first_beside + k), Width::Columns(columns))
            });
            let columns: Vec<_> = always.into_iter().chain(beside).collect();
            side_by_side(&columns, [paper.first, paper.end])
        };
        let is_a_table =
            |end: usize| end == facts.len() || end - first_beside >= FEWEST_BESIDE_THE_RANGE_WHILE_OTHERS_ARE_NOT;
        let (end, placed) = (first_beside..=facts.len())
            .rev()
            .filter(|&end| is_a_table(end))
            .find_map(|end| Some((end, place_all_before(end, 2 * SPACE).or_else(|| place_all_before(end, SPACE))?)))?;
        let those_left = (end..facts.len()).filter(|&fact| !facts[fact].head.is_empty());
        let under_the_hour = those_left
            .enumerate()
            .map(|(k, fact)| UnderTheHour { fact, row: ROWS_OF_A_SKY + k, is_at_the_end: false })
            .collect();
        Some(Columns { placed, under_the_hour, have_heads: true })
    }

    fn without_heads(paper: &Paper, name: usize, temperature: usize, facts: &[FactOfTheHours]) -> Columns {
        const COLUMNS_OF_A_SKY_THAT_TOUCHES_THE_RANGE: usize = COLUMNS_OF_A_SKY - SPACE;
        let columns_with = |sky: usize| {
            [
                (Shows::Time, Width::Columns(name)),
                (Shows::Sky, Width::Columns(sky)),
                (Shows::Range, Width::WhatIsLeft { at_least: 1 }),
                (Shows::Temperature, Width::Columns(temperature)),
            ]
        };
        let [apart, touching] = [COLUMNS_OF_A_SKY, COLUMNS_OF_A_SKY_THAT_TOUCHES_THE_RANGE].map(columns_with);
        let past_the_edge_of_a_tiny_window = [paper.first, paper.end.max(paper.first + least_columns(&touching))];
        let placed = side_by_side(&apart, [paper.first, paper.end])
            .or_else(|| side_by_side(&touching, past_the_edge_of_a_tiny_window))
            .expect("room for the least");
        Columns { placed, under_the_hour: in_pairs_where_they_fit(facts, paper.inside()), have_heads: false }
    }

    pub fn across(&self, shows: Shows) -> [Column; 2] {
        self.placed.iter().find(|placed| placed.shows == shows).expect("a column that is always there").across
    }

    pub fn rows_of_an_hour(&self) -> usize {
        self.under_the_hour.last().map_or(ROWS_OF_A_SKY, |last| last.row + 1)
    }

    pub fn rows_of_the_range(&self) -> usize {
        if self.have_heads { self.rows_of_an_hour() } else { ROWS_OF_A_SKY }
    }

    pub fn heads(&self, facts: &[FactOfTheHours]) -> Vec<([usize; 2], &'static str)> {
        if !self.have_heads {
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

fn in_pairs_where_they_fit(facts: &[FactOfTheHours], columns: usize) -> Vec<UnderTheHour> {
    const LEAST_BETWEEN: usize = 2;
    let mut under: Vec<UnderTheHour> = Vec::new();
    for fact in (0..facts.len()).filter(|&fact| !facts[fact].head.is_empty()) {
        let wide = |fact: usize| facts[fact].columns_without_a_head();
        let fits_beside =
            |last: &&UnderTheHour| !last.is_at_the_end && wide(last.fact) + LEAST_BETWEEN + wide(fact) <= columns;
        let next_row = under.last().map_or(ROWS_OF_A_SKY, |last| last.row + 1);
        under.push(match under.last().filter(fits_beside) {
            Some(last) => UnderTheHour { fact, row: last.row, is_at_the_end: true },
            None => UnderTheHour { fact, row: next_row, is_at_the_end: false },
        });
    }
    under
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::design::ascii::paper::tests::paper;

    fn fact(head: &'static str, stands: Stands, value: &str) -> FactOfTheHours {
        let hour = ValueOfAnHour {
            value: value.into(),
            below: Below::Nothing,
            without_a_head: format!("{head} {value}").trim_end().to_owned(),
        };
        FactOfTheHours { head, stands, ink: Ink::Black, of_every_hour: vec![hour] }
    }

    fn feels_and(others: &[(&'static str, &str)]) -> Vec<FactOfTheHours> {
        let others = others.iter().map(|(head, value)| fact(head, Stands::BesideTheRange, value));
        std::iter::once(fact("Feels", Stands::UnderTheTime, "−12°")).chain(others).collect()
    }

    const NARROWEST_PHONE: usize = 320;

    fn assert_nothing_runs_into_the_next(paper: &Paper, columns: &Columns, facts: &[FactOfTheHours], what: &str) {
        assert!(columns.placed.windows(2).all(|pair| pair[0].across[1] < pair[1].across[0]), "{what}");
        let mut heads = columns.heads(facts);
        heads.sort_by_key(|&([column, row], _)| [row, column]);
        for pair in heads.windows(2) {
            let [([from, row], head), ([next, row_of_the_next], _)] = pair else { panic!("two heads") };
            assert!(row != row_of_the_next || from + count(head) < *next, "{what}: {head}");
        }
        for under in &columns.under_the_hour {
            if under.is_at_the_end {
                continue;
            }
            let ends = paper.first + facts[under.fact].columns_without_a_head();
            let is_beside = |other: &&UnderTheHour| other.row == under.row && other.is_at_the_end;
            let the_next_starts = match columns.under_the_hour.iter().find(is_beside) {
                _ if columns.have_heads => columns.across(Shows::Range)[0],
                Some(other) => paper.end - facts[other.fact].columns_without_a_head(),
                None => paper.end + 1,
            };
            assert!(ends < the_next_starts, "{what}: {under:?}");
        }
    }

    #[test]
    fn whatever_facts_are_shown_no_column_head_or_fact_runs_into_the_next() {
        const STEP: usize = 7;
        let widest = [
            [("Rain", "100%"), ("km/h", "104"), ("Gusts", "104")],
            [("Hum", "100%"), ("hPa", "1012"), ("Likely", "±2.5°")],
            [("in", "0.42"), ("miles", "10"), ("Dew", "−12°")],
            [("", ""), ("UV", "11"), ("Cloud", "100%")],
        ];
        for width in (NARROWEST_PHONE % STEP..=900).step_by(STEP) {
            for times in [0.85, 1.0, 1.3, 2.0] {
                for others in &widest {
                    let paper = paper(width as f32, times);
                    let facts = feels_and(others);
                    for shown in [&facts[..], &facts[1..], &facts[..2], &facts[..1], &[]] {
                        let columns = Columns::new(&paper, 5, 4, shown);
                        let what = format!("{width} at {times}: {columns:?}");
                        assert_nothing_runs_into_the_next(&paper, &columns, shown, &what);
                        let end = columns.placed.last().expect("columns").across[1];
                        assert!(end == paper.end || width < NARROWEST_PHONE && end > paper.end, "{what}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_fact_that_does_not_fit_beside_the_range_stands_under_the_hour() {
        let facts = feels_and(&[("Rain", "100%"), ("km/h", "104"), ("Gusts", "104"), ("Hum", "100%")]);
        let rows_and_facts_under = |width, times, facts: &[FactOfTheHours]| {
            let columns = Columns::new(&paper(width, times), 5, 4, facts);
            (columns.rows_of_an_hour(), columns.under_the_hour.iter().map(|under| under.fact).collect::<Vec<_>>())
        };
        assert_eq!(rows_and_facts_under(360.0, 1.0, &facts[..4]), (2, vec![]));
        assert_eq!(rows_and_facts_under(360.0, 1.0, &facts), (3, vec![4]));
        assert_eq!(rows_and_facts_under(320.0, 1.0, &facts[..4]), (3, vec![3]));
        assert_eq!(rows_and_facts_under(360.0, 2.0, &facts[..4]), (5, vec![0, 1, 2, 3]));
    }

    #[test]
    fn a_fact_with_nothing_to_say_takes_no_row_under_the_hour() {
        let facts = feels_and(&[("", ""), ("km/h", "12")]);
        let columns = Columns::new(&paper(360.0, 2.0), 5, 4, &facts);
        assert!(!columns.have_heads);
        assert_eq!(columns.under_the_hour.iter().map(|under| under.fact).collect::<Vec<_>>(), [0, 2]);
    }

    type Pinned = (Vec<(Shows, Column)>, [Column; 3], Vec<(usize, Row, bool)>);

    fn pinned(width: f32, times: f32, facts: &[FactOfTheHours]) -> Pinned {
        let columns = Columns::new(&paper(width, times), 5, 4, facts);
        let ends = columns.placed.iter().map(|placed| (placed.shows, placed.across[1])).collect();
        let starts = [Shows::Time, Shows::Sky, Shows::Range].map(|shows| columns.across(shows)[0]);
        let under = columns.under_the_hour.iter().map(|under| (under.fact, under.row, under.is_at_the_end)).collect();
        (ends, starts, under)
    }

    fn eight_facts() -> Vec<FactOfTheHours> {
        let others = [("Rain", "100%"), ("km/h", "104"), ("Gusts", "104"), ("Hum", "100%"), ("", ""), ("hPa", "1012")];
        let mut facts = feels_and(&[others.as_slice(), &[("UV", "11")]].concat());
        facts[1].of_every_hour[0].below = Below::StrokesOfRain(0.5);
        facts[2].of_every_hour[0].below = Below::Words("NNW".into());
        facts
    }

    #[test]
    fn the_columns_of_the_hours_stay_where_they_are_at_every_width_and_size_of_the_letters() {
        use Shows::*;
        let facts = eight_facts();
        let beside_the_range = |range, ends: &[usize]| {
            let facts = ends.iter().enumerate().map(|(i, &end)| (Fact(i + 1), end));
            [(Time, 7), (Sky, 13), (Temperature, 18), (Range, range)].into_iter().chain(facts).collect::<Vec<_>>()
        };
        let in_a_list = |ends: [Column; 4]| [Time, Sky, Range, Temperature].into_iter().zip(ends).collect::<Vec<_>>();
        let under = |under: &[(usize, Row, bool)]| under.to_vec();
        assert_eq!(
            pinned(360.0, 1.0, &facts),
            (beside_the_range(24, &[29, 34, 40]), [2, 8, 19], under(&[(4, 2, false), (6, 3, false), (7, 4, false)]))
        );
        assert_eq!(
            pinned(900.0, 1.0, &facts),
            (beside_the_range(60, &[65, 71, 78, 84, 86, 92, 96]), [2, 8, 19], under(&[]))
        );
        assert_eq!(pinned(360.0, 1.0, &[]), (beside_the_range(40, &[]), [2, 8, 19], under(&[])));
        let in_pairs =
            [(0, 2, false), (1, 2, true), (2, 3, false), (3, 3, true), (4, 4, false), (6, 4, true), (7, 5, false)];
        assert_eq!(pinned(360.0, 1.3, &facts), (in_a_list([7, 13, 26, 31]), [2, 8, 14], under(&in_pairs)));
        let one_by_one =
            [(0, 2, false), (1, 3, false), (2, 4, false), (3, 5, false), (4, 6, false), (6, 7, false), (7, 7, true)];
        let sky_against_the_range = in_a_list([7, 12, 14, 19]);
        assert_eq!(pinned(320.0, 2.0, &facts), (sky_against_the_range.clone(), [2, 8, 13], under(&one_by_one)));
        let past_the_edge = (sky_against_the_range, [2, 8, 13], under(&[(0, 2, false), (1, 3, false)]));
        assert_eq!(pinned(160.0, 2.0, &facts[..2]), past_the_edge);
    }
}
