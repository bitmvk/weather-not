//! Where the sun is, worked out from the place and the time. No source has to send it.
//!
//! Uses the short NOAA solar formulas, which are good to about a minute away from the poles.

const DAY: i64 = 86_400;

/// Sunrise and sunset on one day, Unix seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sun {
    Rises {
        rise: i64,
        set: i64,
    },
    /// Never sets that day.
    Up,
    /// Never rises that day.
    Down,
}

/// The sun's declination (radians) and the equation of time (minutes).
fn position(time: i64) -> (f64, f64) {
    let century = (time as f64 / 86_400.0 + 2_440_587.5 - 2_451_545.0) / 36_525.0;
    let mean = (280.46646 + century * 36_000.769_83).to_radians();
    let anomaly = (357.52911 + century * 35_999.050_29).to_radians();
    let eccentricity = 0.016_708_634;
    let centre = (1.914602 * anomaly.sin() + 0.019993 * (2.0 * anomaly).sin()).to_radians();
    let tilt = 23.439_f64.to_radians();
    let declination = (tilt.sin() * (mean + centre).sin()).asin();
    let y = (tilt / 2.0).tan().powi(2);
    let equation = y * (2.0 * mean).sin() - 2.0 * eccentricity * anomaly.sin()
        + 4.0 * eccentricity * y * anomaly.sin() * (2.0 * mean).cos()
        - 0.5 * y * y * (4.0 * mean).sin()
        - 1.25 * eccentricity * eccentricity * (2.0 * anomaly).sin();
    (declination, equation.to_degrees() * 4.0)
}

/// How high the sun stands, in degrees, and whether it is still climbing.
pub fn height(lat: f64, lon: f64, time: i64) -> (f32, bool) {
    let (declination, equation) = position(time);
    let minutes = (time.rem_euclid(DAY)) as f64 / 60.0 + equation + 4.0 * lon;
    let angle = ((minutes / 4.0 - 180.0 + 540.0).rem_euclid(360.0) - 180.0).to_radians();
    let lat = lat.to_radians();
    let sine = lat.sin() * declination.sin() + lat.cos() * declination.cos() * angle.cos();
    (sine.asin().to_degrees() as f32, angle < 0.0)
}

/// Sunrise and sunset for the local day that begins at `midnight`.
pub fn day(lat: f64, lon: f64, midnight: i64) -> Sun {
    let (declination, equation) = position(midnight + DAY / 2);
    // The sun's centre is 0.833° below the horizon at sunrise, from its size and the air's bending.
    let horizon = (-0.833_f64).to_radians().sin();
    let lat = lat.to_radians();
    let cosine = (horizon - lat.sin() * declination.sin()) / (lat.cos() * declination.cos());
    if cosine >= 1.0 {
        return Sun::Down;
    } else if cosine <= -1.0 {
        return Sun::Up;
    }
    let noon_utc = ((720.0 - 4.0 * lon - equation) * 60.0) as i64;
    // The solar noon that falls inside this local day.
    let noon = midnight + (noon_utc - midnight).rem_euclid(DAY);
    let half = (cosine.acos().to_degrees() * 240.0) as i64;
    Sun::Rises { rise: noon - half, set: noon + half }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(text: &str) -> i64 {
        text.parse::<jiff::Timestamp>().unwrap().as_second()
    }

    #[test]
    fn matches_an_almanac() {
        // London, 21 June 2024: sunrise 04:43, sunset 21:21 British summer time.
        let Sun::Rises { rise, set } = day(51.5074, -0.1278, time("2024-06-20T23:00:00Z")) else { panic!() };
        assert!((rise - time("2024-06-21T03:43:00Z")).abs() < 180, "{rise}");
        assert!((set - time("2024-06-21T20:21:00Z")).abs() < 180, "{set}");
        // Sydney, 22 December 2026: 05:41 to 20:05 local, UTC+11.
        let Sun::Rises { rise, set } = day(-33.87, 151.21, time("2026-12-21T13:00:00Z")) else { panic!() };
        assert!((rise - time("2026-12-21T18:41:00Z")).abs() < 180);
        assert!((set - time("2026-12-22T09:05:00Z")).abs() < 180);
    }

    #[test]
    fn knows_the_polar_seasons() {
        assert_eq!(day(69.65, 18.96, time("2026-12-21T23:00:00Z")), Sun::Down);
        assert_eq!(day(69.65, 18.96, time("2026-06-20T22:00:00Z")), Sun::Up);
    }

    #[test]
    fn climbs_in_the_morning() {
        let (morning, rising) = height(51.5, 0.0, time("2026-06-21T06:00:00Z"));
        let (evening, still) = height(51.5, 0.0, time("2026-06-21T18:00:00Z"));
        assert!(morning > 0.0 && evening > 0.0 && rising && !still);
        assert!(height(51.5, 0.0, time("2026-06-21T00:00:00Z")).0 < -10.0);
    }
}
