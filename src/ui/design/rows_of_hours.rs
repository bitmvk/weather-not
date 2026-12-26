use crate::interpolation::curve_past_hours;
use crate::report::Report;
use crate::weather::{HOUR, Hour};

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

    pub fn top_and_bottom_of_every_line(&self, lines: &[f32]) -> Vec<[f32; 2]> {
        let around = (self.tall - lines.iter().sum::<f32>()) / 2.0;
        let lines_of_an_hour = self.hours.iter().flat_map(|&top| {
            lines.iter().scan(top + around, |top, tall| {
                let line = [*top, *top + tall];
                *top += tall;
                Some(line)
            })
        });
        let suns = self.suns.iter().map(|sun| [sun.top, sun.top + self.tall_for_a_sun]);
        lines_of_an_hour.chain(suns).collect()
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
