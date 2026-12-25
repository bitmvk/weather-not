pub const DRAG_AFTER_A_FLICK: f64 = 4.2;
pub const POINTS_OF_A_TAP: f32 = 8.0;

#[derive(Clone, Copy, Default)]
pub struct Stopwatch {
    last: f64,
}

impl Stopwatch {
    pub fn started_at(clock: f64) -> Stopwatch {
        Stopwatch { last: clock }
    }

    pub fn lap(&mut self, clock: f64, longest: f64) -> f64 {
        let passed = (clock - self.last).clamp(0.0, longest);
        self.last = clock;
        passed
    }
}

pub fn left_after(seconds: f64, rate: f64) -> f64 {
    (-rate * seconds).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_does_not_count_as_a_long_frame() {
        let mut stopwatch = Stopwatch::started_at(10.0);
        assert_eq!([10.5, 60.0, 59.0].map(|clock| stopwatch.lap(clock, 1.0)), [0.5, 1.0, 0.0]);
    }
}
