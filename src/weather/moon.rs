use super::sun::centuries_since_2000;
use crate::units::{UnixSeconds, ZeroToOne};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    New,
    Waxing,
    Full,
    Waning,
}

impl Phase {
    pub fn on_the_day_between(midnights: [UnixSeconds; 2]) -> Phase {
        let is_waxing_at = |time| degrees_past_the_new_moon_by_meeus(time) < 180.0;
        match midnights.map(is_waxing_at) {
            [true, true] => Phase::Waxing,
            [true, false] => Phase::Full,
            [false, false] => Phase::Waning,
            [false, true] => Phase::New,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Phase::New => "New moon",
            Phase::Waxing => "Waxing",
            Phase::Full => "Full moon",
            Phase::Waning => "Waning",
        }
    }
}

pub fn share_of_the_moon_that_is_lit(time: UnixSeconds) -> ZeroToOne {
    ((1.0 - degrees_past_the_new_moon_by_meeus(time).to_radians().cos()) / 2.0) as ZeroToOne
}

fn degrees_past_the_new_moon_by_meeus(time: UnixSeconds) -> f64 {
    let century = centuries_since_2000(time);
    let mean = 297.850_192_1 + 445_267.111_403_4 * century;
    let from_the_new_moon = mean.to_radians();
    let anomaly_of_the_sun = (357.529_109_2 + 35_999.050_290_9 * century).to_radians();
    let anomaly_of_the_moon = (134.963_396_4 + 477_198.867_505_5 * century).to_radians();
    let ahead_of_the_mean = 6.289 * anomaly_of_the_moon.sin() - 2.100 * anomaly_of_the_sun.sin()
        + 1.274 * (2.0 * from_the_new_moon - anomaly_of_the_moon).sin()
        + 0.658 * (2.0 * from_the_new_moon).sin()
        + 0.214 * (2.0 * anomaly_of_the_moon).sin()
        + 0.110 * from_the_new_moon.sin();
    (mean + ahead_of_the_mean).rem_euclid(360.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::{DAY, HOUR};

    fn phase_from(midnight: UnixSeconds) -> Phase {
        Phase::on_the_day_between([midnight, midnight + DAY])
    }

    fn time(text: &str) -> UnixSeconds {
        text.parse::<jiff::Timestamp>().unwrap().as_second()
    }

    #[test]
    fn reaches_every_quarter_when_the_almanac_does() {
        let by_the_almanac = [
            ("2024-04-08T18:21:00Z", 0.0),
            ("2025-03-14T06:55:00Z", 180.0),
            ("2026-01-10T15:48:00Z", 270.0),
            ("2026-01-26T04:47:00Z", 90.0),
            ("2026-08-12T17:37:00Z", 0.0),
        ];
        const GOOD_TO_HOURS: f64 = 2.0;
        const DEGREES_AN_HOUR: f64 = 12.19 / 24.0;
        for (at, degrees) in by_the_almanac {
            let off = crate::angle::shortest_turn(degrees_past_the_new_moon_by_meeus(time(at)) - degrees);
            assert!(off.abs() < GOOD_TO_HOURS * DEGREES_AN_HOUR, "{at} is {off} degrees off");
        }
    }

    #[test]
    fn a_full_moon_is_named_on_its_own_day_alone() {
        let day = |midnight: &str| phase_from(time(midnight));
        assert_eq!(day("2025-03-13T00:00:00Z"), Phase::Waxing);
        assert_eq!(day("2025-03-14T00:00:00Z"), Phase::Full);
        assert_eq!(day("2025-03-15T00:00:00Z"), Phase::Waning);
    }

    #[test]
    fn every_month_goes_through_every_phase_in_order() {
        let first = time("2026-01-01T00:00:00Z");
        let mut phases: Vec<Phase> = (0..365).map(|day| phase_from(first + day * DAY)).collect();
        phases.dedup();
        for pair in phases.windows(2) {
            assert_eq!(pair[1] as usize, (pair[0] as usize + 1) % 4, "{pair:?}");
        }
        assert!(phases.len() > 12 * 4, "{}", phases.len());
    }

    #[test]
    fn is_lit_by_half_at_a_quarter_and_whole_when_full() {
        assert!((share_of_the_moon_that_is_lit(time("2026-01-26T04:47:00Z")) - 0.5).abs() < 0.02);
        assert!(share_of_the_moon_that_is_lit(time("2025-03-14T06:55:00Z")) > 0.99);
        assert!(share_of_the_moon_that_is_lit(time("2026-08-12T17:37:00Z")) < 0.01);
        let waxing = time("2026-01-20T00:00:00Z");
        assert!(share_of_the_moon_that_is_lit(waxing) < share_of_the_moon_that_is_lit(waxing + 12 * HOUR));
    }
}
