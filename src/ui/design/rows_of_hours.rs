use super::kept::LastUsed;
use crate::interpolation::curve_past_hours;
use crate::report::Report;
use crate::weather::{HOUR, Hour};
use std::cell::RefCell;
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

    pub fn curve(&self, hours: &[Hour], value: fn(&Hour) -> f32) -> Vec<[f32; 2]> {
        const OF_A_FEW_PAGES: usize = 8;
        type PointsAndTallOfAnHour = (Vec<[f32; 2]>, f32);
        thread_local!(static CURVES: RefCell<LastUsed<PointsAndTallOfAnHour, Vec<[f32; 2]>>> =
            const { RefCell::new(LastUsed::at_most(OF_A_FEW_PAGES)) });
        let points: Vec<_> =
            self.hours.iter().zip(hours).map(|(top, hour)| [top + self.tall / 2.0, value(hour)]).collect();
        CURVES.with_borrow_mut(|curves| {
            curves.get(&(points, self.tall), |(points, tall)| curve_past_hours(points, *tall))
        })
    }

    pub fn likely_margins(&self, hours: &[Hour]) -> Vec<[f32; 2]> {
        self.curve(hours, |hour| hour.margin.unwrap_or(0.0))
    }
}

#[cfg(test)]
mod tests {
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
}
