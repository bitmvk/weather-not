use super::floating_card::Line;
use super::slide::{Grip, PlaceOfAnHour, RoomForABubble, Screen};
use crate::interpolation::curve_past_hours;
use crate::report::{Column, Report};
use crate::shown::Fact;
use crate::weather::{HOUR, Hour};
use std::ops::Range;

pub struct Sun {
    pub top: f32,
    pub words: String,
}

pub struct Rows {
    pub suns: Vec<Sun>,
    pub hours: Vec<f32>,
    pub tall: f32,
    pub tall_for_a_sun: f32,
    pub height: f32,
}

pub struct FactInALine {
    pub wide: f32,
    pub starts_with_a_drop: bool,
}

impl FactInALine {
    pub fn of(column: &Column, wide: f32) -> FactInALine {
        FactInALine { wide, starts_with_a_drop: column.fact == Fact::ChanceOfRain }
    }
}

pub fn two_in_a_line_where_they_fit(facts: &[FactInALine], room: f32) -> Vec<Range<usize>> {
    const BEFORE_A_DROP_AS_ITS_PICTURE_HAS_ROOM: f32 = 0.0;
    const BEFORE_WORDS: f32 = 12.0;
    let mut lines: Vec<Range<usize>> = Vec::new();
    for (i, fact) in facts.iter().enumerate() {
        let gap = if fact.starts_with_a_drop { BEFORE_A_DROP_AS_ITS_PICTURE_HAS_ROOM } else { BEFORE_WORDS };
        match lines.last_mut() {
            Some(line) if line.len() == 1 && facts[line.start].wide + gap + fact.wide <= room => line.end = i + 1,
            _ => lines.push(i..i + 1),
        }
    }
    lines
}

#[derive(Clone, Copy)]
pub struct NumbersBesideTheLine {
    pub width: fn(&str, f32, f32) -> f32,
    pub size_of_a_number: f32,
    pub size_of_a_head: f32,
    pub width_of_the_chance_of_rain: f32,
    pub width_of_the_wind: f32,
    pub line_after_the_temperature: f32,
    pub line_after_the_feeling: f32,
    pub beside_the_line: f32,
}

impl NumbersBesideTheLine {
    fn width_of(&self, column: &Column) -> f32 {
        const CLEAR_OF_THE_NEXT: f32 = 10.0;
        const WEIGHT: f32 = 400.0;
        match column.fact {
            Fact::ChanceOfRain => self.width_of_the_chance_of_rain,
            Fact::Wind => self.width_of_the_wind,
            _ => {
                let values = column.values.iter().map(|value| (self.width)(value, self.size_of_a_number, WEIGHT));
                values.fold((self.width)(column.head, self.size_of_a_head, WEIGHT), f32::max) + CLEAR_OF_THE_NEXT
            }
        }
    }
}

pub struct AtTheRight<C> {
    pub column: C,
    pub ends_at: f32,
}

pub struct ColumnsBesideTheLine<C = Column> {
    pub feels: Option<C>,
    pub at_the_right: Vec<AtTheRight<C>>,
    pub below: Vec<C>,
    pub line: [f32; 2],
}

impl ColumnsBesideTheLine {
    pub fn of_the_hours(columns: Vec<Column>, numbers: NumbersBesideTheLine, end: f32) -> Self {
        let (feels, others): (Vec<_>, Vec<_>) =
            columns.into_iter().partition(|column| column.fact.sits_beside_the_temperature());
        ColumnsBesideTheLine::of(feels.into_iter().next(), others, |column| numbers.width_of(column), numbers, end)
    }

    pub fn facts_below(&self, i: usize, between: &str) -> String {
        let facts = self.below.iter().map(|column| column.value_that_needs_no_head(i));
        facts.filter(|fact| !fact.is_empty()).collect::<Vec<_>>().join(between)
    }
}

impl<C> ColumnsBesideTheLine<C> {
    fn of(
        feels: Option<C>,
        others: Vec<C>,
        width_of: impl Fn(&C) -> f32,
        numbers: NumbersBesideTheLine,
        end: f32,
    ) -> Self {
        const NARROWEST_LINE: f32 = 40.0;
        let NumbersBesideTheLine { line_after_the_temperature, line_after_the_feeling, beside_the_line, .. } = numbers;
        let left = if feels.is_some() { line_after_the_feeling } else { line_after_the_temperature };
        let (mut end, mut at_the_right, mut below) = (end, Vec::new(), Vec::new());
        for column in others {
            let wide = width_of(&column);
            if below.is_empty() && end - wide - beside_the_line - left >= NARROWEST_LINE {
                at_the_right.push((column, wide));
                end -= wide;
            } else {
                below.push(column);
            }
        }
        let line = [left, (end - beside_the_line).max(left)];
        let at_the_right = at_the_right.into_iter().map(|(column, wide)| {
            end += wide;
            AtTheRight { column, ends_at: end }
        });
        ColumnsBesideTheLine { feels, at_the_right: at_the_right.collect(), below, line }
    }
}

impl Rows {
    pub fn new(report: &Report, hours: &[Hour], tall: f32, tall_for_a_sun: f32) -> Rows {
        let (mut suns, mut tops) = (Vec::new(), Vec::new());
        let mut top = 0.0;
        for hour in hours {
            tops.push(top);
            top += tall;
            for sun in report.suns(hour.time, hour.time + HOUR) {
                suns.push(Sun { top, words: report.words_of(&sun) });
                top += tall_for_a_sun;
            }
        }
        Rows { suns, hours: tops, tall, tall_for_a_sun, height: top }
    }

    pub fn top_and_bottom_of_the_lines_in_a_row(&self, lines: &[f32]) -> Vec<[f32; 2]> {
        let around = (self.tall - lines.iter().sum::<f32>()) / 2.0;
        let top_and_bottom = lines.iter().scan(around, |top, tall| {
            let line = [*top, *top + tall];
            *top += tall;
            Some(line)
        });
        top_and_bottom.collect()
    }

    pub fn top_and_bottom_of_every_line(&self, lines: &[f32]) -> Vec<[f32; 2]> {
        let in_a_row = self.top_and_bottom_of_the_lines_in_a_row(lines);
        let lines_of_an_hour =
            self.hours.iter().flat_map(|&top| in_a_row.iter().map(move |line| line.map(|y| top + y)));
        let suns = self.suns.iter().map(|sun| [sun.top, sun.top + self.tall_for_a_sun]);
        lines_of_an_hour.chain(suns).collect()
    }

    pub fn grip(
        &self,
        hours: &[Hour],
        marks: Line,
        room: impl Fn(f32) -> RoomForABubble,
        screen: Screen,
    ) -> Grip<Line> {
        let place = |(hour, &y): (&Hour, &f32)| PlaceOfAnHour { time: hour.time, y, room: room(y) };
        Grip { hours: hours.iter().zip(&self.hours).map(place).collect(), row: self.tall, marks, screen }
    }

    pub fn curve(&self, hours: &[Hour], value: fn(&Hour) -> f32) -> Vec<[f32; 2]> {
        let points: Vec<_> =
            self.hours.iter().zip(hours).map(|(top, hour)| [top + self.tall / 2.0, value(hour)]).collect();
        curve_past_hours(&points, self.tall)
    }

    pub fn likely_margins(&self, hours: &[Hour]) -> Vec<[f32; 2]> {
        self.curve(hours, |hour| hour.margin.unwrap_or(0.0))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn facts_stand_two_in_a_line_unless_they_are_too_wide() {
        let lines = |widths: &[f32]| {
            let facts: Vec<_> = widths.iter().map(|&wide| FactInALine { wide, starts_with_a_drop: false }).collect();
            two_in_a_line_where_they_fit(&facts, 110.0)
        };
        assert_eq!(lines(&[50.0, 40.0, 60.0]), [0..2, 2..3]);
        assert_eq!(lines(&[50.0, 90.0, 60.0, 20.0]), [0..1, 1..2, 2..4]);
        assert!(lines(&[]).is_empty());
    }

    #[test]
    fn a_drop_may_stand_closer_to_the_fact_before_it_than_words() {
        let lines = |starts_with_a_drop| {
            let facts =
                [FactInALine { wide: 50.0, starts_with_a_drop: false }, FactInALine { wide: 54.0, starts_with_a_drop }];
            two_in_a_line_where_they_fit(&facts, 110.0).len()
        };
        assert_eq!((lines(true), lines(false)), (1, 2));
    }

    pub fn facts_at_the_right_and_below(numbers: NumbersBesideTheLine, end: f32) -> [Vec<&'static str>; 2] {
        let others = vec![
            ("Rain", numbers.width_of_the_chance_of_rain),
            ("km/h", numbers.width_of_the_wind),
            ("UV", 30.0),
            ("Hum", 40.0),
            ("Gusts", 45.0),
        ];
        let columns = ColumnsBesideTheLine::of(Some(("Feels", 0.0)), others, |&(_, wide)| wide, numbers, end);
        let at_the_right = columns.at_the_right.iter().map(|at| at.column.0).collect();
        [at_the_right, columns.below.iter().map(|column| column.0).collect()]
    }
}
