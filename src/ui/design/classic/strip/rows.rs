use crate::interpolation::lerp;
use crate::report::SunEvent;
use crate::weather::HOUR;

pub const ROW: f32 = 25.0;
pub const SUN_ROW: f32 = 20.0;
const SPACE_UNDER_THE_LAST_HOUR: f32 = 48.0;

pub type HoursFromTheFirst = f32;

pub struct SunRow {
    pub at: HoursFromTheFirst,
    pub event: SunEvent,
}

pub struct Rows {
    pub top: f32,
    pub count: usize,
    pub suns: Vec<SunRow>,
}

impl Rows {
    pub fn new(top: f32, count: usize, start: i64, suns: Vec<SunEvent>) -> Rows {
        let row = |event: SunEvent| SunRow { at: (event.time - start) as f32 / HOUR as f32, event };
        Rows { top, count, suns: suns.into_iter().map(row).collect() }
    }

    pub fn y(&self, at: HoursFromTheFirst) -> f32 {
        let part_that_is_above = |row: f32| (at - row).clamp(0.0, 1.0);
        let suns: f32 = self.suns.iter().map(|sun| SUN_ROW * part_that_is_above(sun.at.floor())).sum();
        self.top + at * ROW + suns
    }

    pub fn height(&self) -> f32 {
        self.y(self.count as f32) + SPACE_UNDER_THE_LAST_HOUR
    }

    pub fn middle_of_the_numbers(&self, at: HoursFromTheFirst) -> f32 {
        let row = at.floor();
        let here = self.y(row) + ROW / 2.0;
        lerp(here, self.y(row + 1.0) + ROW / 2.0, at - row)
    }

    pub fn hours_from_the_first(&self, y: f32) -> HoursFromTheFirst {
        let y = y.clamp(self.y(0.0), self.y(self.count as f32));
        let row = (0..self.count).rfind(|&i| self.y(i as f32) <= y).unwrap_or(0) as f32;
        row + (y - self.y(row)) / (self.y(row + 1.0) - self.y(row))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_make_room_for_the_sun() {
        let sunrise = SunEvent { time: 5 * HOUR + 24 * 60, is_sunset: false };
        let rows = Rows::new(100.0, 24, 0, vec![sunrise]);
        assert_eq!(rows.y(3.0), 100.0 + 3.0 * ROW);
        assert_eq!(rows.y(6.0), 100.0 + 6.0 * ROW + SUN_ROW);
        assert!((0..240).all(|k| rows.y(k as f32 / 10.0) < rows.y((k + 1) as f32 / 10.0)));
        for at in [0.0, 3.5, 5.7, 23.9] {
            assert!((rows.hours_from_the_first(rows.y(at)) - at).abs() < 0.001, "{at}");
        }
    }
}
