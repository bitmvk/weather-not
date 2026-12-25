use super::DAY;
use crate::angle::shortest_turn;
use crate::units::UnixSeconds;

const DEGREES_BELOW_WHICH_IT_IS_DARK: f32 = -3.0;
const DEGREES_OF_THE_CENTRE_AT_SUNRISE: f64 = -0.833;
const SECONDS_PER_DEGREE_OF_TURN: f64 = 240.0;
const MINUTES_PER_DEGREE_OF_TURN: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunHeight {
    pub degrees: f32,
    pub is_climbing: bool,
}

impl SunHeight {
    pub fn is_down(self) -> bool {
        self.degrees < 0.0
    }

    pub fn is_dark(self) -> bool {
        self.degrees < DEGREES_BELOW_WHICH_IT_IS_DARK
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Daylight {
    Between { sunrise: UnixSeconds, sunset: UnixSeconds },
    AllDay,
    Never,
}

struct SolarPosition {
    declination_radians: f64,
    equation_of_time_minutes: f64,
}

fn noaa_solar_position(time: UnixSeconds) -> SolarPosition {
    const JULIAN_DAY_OF_1970: f64 = 2_440_587.5;
    const JULIAN_DAY_OF_2000: f64 = 2_451_545.0;
    const DAYS_IN_A_CENTURY: f64 = 36_525.0;
    let century = (time as f64 / DAY as f64 + JULIAN_DAY_OF_1970 - JULIAN_DAY_OF_2000) / DAYS_IN_A_CENTURY;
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
    SolarPosition {
        declination_radians: declination,
        equation_of_time_minutes: equation.to_degrees() * MINUTES_PER_DEGREE_OF_TURN,
    }
}

pub fn height(lat: f64, lon: f64, time: UnixSeconds) -> SunHeight {
    const DEGREES_AT_SOLAR_NOON: f64 = 180.0;
    let SolarPosition { declination_radians: declination, equation_of_time_minutes } = noaa_solar_position(time);
    let solar_minutes =
        time.rem_euclid(DAY) as f64 / 60.0 + equation_of_time_minutes + MINUTES_PER_DEGREE_OF_TURN * lon;
    let from_noon = shortest_turn(solar_minutes / MINUTES_PER_DEGREE_OF_TURN - DEGREES_AT_SOLAR_NOON).to_radians();
    let lat = lat.to_radians();
    let sine = lat.sin() * declination.sin() + lat.cos() * declination.cos() * from_noon.cos();
    SunHeight { degrees: sine.asin().to_degrees() as f32, is_climbing: from_noon < 0.0 }
}

pub fn daylight(lat: f64, lon: f64, local_midnight: UnixSeconds) -> Daylight {
    const MINUTES_AT_NOON: f64 = 720.0;
    let SolarPosition { declination_radians: declination, equation_of_time_minutes } =
        noaa_solar_position(local_midnight + DAY / 2);
    let horizon = DEGREES_OF_THE_CENTRE_AT_SUNRISE.to_radians().sin();
    let lat = lat.to_radians();
    let cosine = (horizon - lat.sin() * declination.sin()) / (lat.cos() * declination.cos());
    if cosine >= 1.0 {
        return Daylight::Never;
    } else if cosine <= -1.0 {
        return Daylight::AllDay;
    }
    let noon_utc = ((MINUTES_AT_NOON - MINUTES_PER_DEGREE_OF_TURN * lon - equation_of_time_minutes) * 60.0) as i64;
    let noon_of_this_day = local_midnight + (noon_utc - local_midnight).rem_euclid(DAY);
    let half = (cosine.acos().to_degrees() * SECONDS_PER_DEGREE_OF_TURN) as i64;
    Daylight::Between { sunrise: noon_of_this_day - half, sunset: noon_of_this_day + half }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD_TO_SECONDS: i64 = 180;

    fn time(text: &str) -> UnixSeconds {
        text.parse::<jiff::Timestamp>().unwrap().as_second()
    }

    fn assert_matches(daylight: Daylight, almanac_sunrise: &str, almanac_sunset: &str) {
        let Daylight::Between { sunrise, sunset } = daylight else { panic!("{daylight:?}") };
        assert!((sunrise - time(almanac_sunrise)).abs() < GOOD_TO_SECONDS, "{sunrise}");
        assert!((sunset - time(almanac_sunset)).abs() < GOOD_TO_SECONDS, "{sunset}");
    }

    #[test]
    fn matches_the_almanac_in_london_at_midsummer() {
        let day = daylight(51.5074, -0.1278, time("2024-06-20T23:00:00Z"));
        assert_matches(day, "2024-06-21T03:43:00Z", "2024-06-21T20:21:00Z");
    }

    #[test]
    fn matches_the_almanac_in_sydney_at_midsummer() {
        let day = daylight(-33.87, 151.21, time("2026-12-21T13:00:00Z"));
        assert_matches(day, "2026-12-21T18:41:00Z", "2026-12-22T09:05:00Z");
    }

    #[test]
    fn knows_the_polar_seasons() {
        assert_eq!(daylight(69.65, 18.96, time("2026-12-21T23:00:00Z")), Daylight::Never);
        assert_eq!(daylight(69.65, 18.96, time("2026-06-20T22:00:00Z")), Daylight::AllDay);
    }

    #[test]
    fn climbs_in_the_morning() {
        let morning = height(51.5, 0.0, time("2026-06-21T06:00:00Z"));
        let evening = height(51.5, 0.0, time("2026-06-21T18:00:00Z"));
        assert!(!morning.is_down() && !evening.is_down() && morning.is_climbing && !evening.is_climbing);
        assert!(height(51.5, 0.0, time("2026-06-21T00:00:00Z")).degrees < -10.0);
    }
}
