//! Where the sun is, and with that where it is night.

use super::paint::{degrees, world};
use std::f64::consts::TAU;

/// Where the sun is right overhead, as longitude and latitude. Good to a hundredth of a degree or
/// two, by the short formula of the Astronomical Almanac.
fn sun(time: i64) -> [f64; 2] {
    let days = (time - 946_728_000) as f64 / 86_400.0;
    let turn = |at: f64, each: f64| (at + each * days).rem_euclid(360.0).to_radians();
    let anomaly = turn(357.528, 0.985_600_3);
    let along = turn(280.46, 0.985_647_4) + (1.915 * anomaly.sin() + 0.02 * (2.0 * anomaly).sin()).to_radians();
    let tilt = (23.439 - 4e-7 * days).to_radians();
    let east = (tilt.cos() * along.sin()).atan2(along.cos()).to_degrees();
    let lon = east - turn(280.460_618_37, 360.985_647_366_29).to_degrees();
    [(lon + 540.0).rem_euclid(360.0) - 180.0, (tilt.sin() * along.sin()).asin().to_degrees()]
}

/// Whether the sun is down at a point in the world.
pub fn is_night(time: i64, at: [f64; 2]) -> bool {
    let ([lon, lat], [east, north]) = (degrees(at).map(f64::from), sun(time));
    let ((sin, cos), (up, across)) = (lat.to_radians().sin_cos(), north.to_radians().sin_cos());
    sin * up + cos * across * (lon - east).to_radians().cos() < 0.0
}

/// The line where the sun rises and sets.
pub struct Dusk {
    /// Points in the world, from west to east and once around it.
    pub line: Vec<[f64; 2]>,
    /// Night is to the north of the line, and not to the south.
    pub is_north: bool,
}

impl Dusk {
    /// In this many steps, which are of the same length on the ground.
    pub fn new(time: i64, steps: usize) -> Dusk {
        let [lon, lat] = sun(time);
        let (up, across) = lat.to_radians().sin_cos();
        let is_north = up < 0.0;
        // Every point is a quarter of the way around the world from the sun. It starts and ends on the
        // far side.
        let line = (0..=steps).map(|i| {
            let (aside, along) = ((i as f64 / steps as f64 - 0.5) * TAU).sin_cos();
            let away = aside.atan2(up.abs() * along);
            let north = if is_north { along } else { -along } * across;
            [(lon + away.to_degrees()) / 360.0 + 0.5, world(0.0, north.asin().to_degrees())[1]]
        });
        Dusk { line: line.collect(), is_north }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> i64 {
        text.parse::<jiff::Timestamp>().unwrap().as_second()
    }

    #[test]
    fn night_is_where_the_sun_is_not() {
        // Midsummer at noon, and an equinox at midnight, on the other side of the world. The sun is
        // a few minutes early or late, which is the equation of time.
        let ([a, b], [c, d]) = (sun(at("2026-06-21T12:00:00Z")), sun(at("2026-03-20T14:46:00Z")));
        assert!(a.abs() < 1.0 && (b - 23.44).abs() < 0.02, "{a} {b}");
        assert!((c + 39.6).abs() < 0.5 && d.abs() < 0.02, "{c} {d}");
        // Winter in Glasgow: it is dark at five, and in Tahiti the day has begun.
        let five = at("2026-12-22T17:00:00Z");
        let dark = [world(-4.25, 55.86), world(-149.6, -17.5)].map(|at| is_night(five, at));
        assert_eq!((dark, is_night(five - 4 * 3600, world(-4.25, 55.86))), ([true, false], false));
    }

    #[test]
    fn dusk_has_day_on_one_side_and_night_on_the_other() {
        for time in ["2026-12-22T17:00:00Z", "2026-06-21T03:00:00Z", "2026-03-21T09:00:00Z", "2026-09-22T09:00:00Z"] {
            let time = at(time);
            let Dusk { line, is_north } = Dusk::new(time, 720);
            assert!((line[720][0] - line[0][0] - 1.0).abs() < 1e-9);
            assert!(line.windows(2).all(|pair| pair[0][0] <= pair[1][0]), "it turns back");
            for [x, y] in line.into_iter().filter(|at| (0.01..0.99).contains(&at[1])) {
                let night = |y: f64| is_night(time, [x, y]);
                assert_eq!([night(y - 0.002), night(y + 0.002)], [is_north, !is_north], "{x} {y}");
            }
        }
    }
}
