use super::world::{Point, degrees, world};
use crate::angle::shortest_turn;
use crate::units::UnixSeconds;
use crate::weather::DAY;
use std::f64::consts::TAU;

const NOON_ON_THE_FIRST_DAY_OF_2000: UnixSeconds = 946_728_000;

pub struct Sun {
    lon_right_below: f64,
    lat_right_below: f64,
}

impl Sun {
    pub fn at(time: UnixSeconds) -> Sun {
        let [lon_right_below, lat_right_below] = place_right_below_by_the_astronomical_almanac(time);
        Sun { lon_right_below, lat_right_below }
    }

    pub fn is_down_at(&self, at: Point) -> bool {
        let [lon, lat] = degrees(at).map(f64::from);
        let ((sin, cos), (up, across)) = (lat.to_radians().sin_cos(), self.lat_right_below.to_radians().sin_cos());
        let sine_of_its_height = sin * up + cos * across * (lon - self.lon_right_below).to_radians().cos();
        sine_of_its_height < 0.0
    }
}

fn place_right_below_by_the_astronomical_almanac(time: UnixSeconds) -> [f64; 2] {
    let days = (time - NOON_ON_THE_FIRST_DAY_OF_2000) as f64 / DAY as f64;
    let angle = |at_noon: f64, each_day: f64| (at_noon + each_day * days).rem_euclid(360.0).to_radians();
    let anomaly = angle(357.528, 0.985_600_3);
    let along_the_ecliptic =
        angle(280.46, 0.985_647_4) + (1.915 * anomaly.sin() + 0.02 * (2.0 * anomaly).sin()).to_radians();
    let tilt_of_the_earth = (23.439 - 4e-7 * days).to_radians();
    let (sin, cos) = (along_the_ecliptic.sin(), along_the_ecliptic.cos());
    let right_ascension = (tilt_of_the_earth.cos() * sin).atan2(cos).to_degrees();
    let turn_of_the_earth = angle(280.460_618_37, 360.985_647_366_29).to_degrees();
    let lat = (tilt_of_the_earth.sin() * sin).asin().to_degrees();
    [shortest_turn(right_ascension - turn_of_the_earth), lat]
}

pub struct Dusk {
    pub line_from_west_to_east: Vec<Point>,
    pub is_night_to_the_north: bool,
}

impl Dusk {
    pub fn new(sun: &Sun, steps: usize) -> Dusk {
        let (up, across) = sun.lat_right_below.to_radians().sin_cos();
        let is_night_to_the_north = up < 0.0;
        let quarter_of_the_world_from_the_sun = |i: usize| {
            let from_the_far_side = (i as f64 / steps as f64 - 0.5) * TAU;
            let (aside, along) = from_the_far_side.sin_cos();
            let away = aside.atan2(up.abs() * along);
            let north = if is_night_to_the_north { along } else { -along } * across;
            [(sun.lon_right_below + away.to_degrees()) / 360.0 + 0.5, world(0.0, north.asin().to_degrees())[1]]
        };
        let line_from_west_to_east = (0..=steps).map(quarter_of_the_world_from_the_sun).collect();
        Dusk { line_from_west_to_east, is_night_to_the_north }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::HOUR;

    fn time(text: &str) -> UnixSeconds {
        text.parse::<jiff::Timestamp>().unwrap().as_second()
    }

    #[test]
    fn the_sun_is_where_the_almanac_has_it() {
        let midsummer_noon = Sun::at(time("2026-06-21T12:00:00Z"));
        assert!(midsummer_noon.lon_right_below.abs() < 1.0);
        assert!((midsummer_noon.lat_right_below - 23.44).abs() < 0.02);
        let equinox = Sun::at(time("2026-03-20T14:46:00Z"));
        let with_the_equation_of_time = -39.6;
        assert!((equinox.lon_right_below - with_the_equation_of_time).abs() < 0.5);
        assert!(equinox.lat_right_below.abs() < 0.02);
    }

    #[test]
    fn it_is_dark_at_five_in_a_scottish_winter() {
        let (glasgow, tahiti) = (world(-4.25, 55.86), world(-149.6, -17.5));
        let five = time("2026-12-22T17:00:00Z");
        assert!(Sun::at(five).is_down_at(glasgow) && !Sun::at(five).is_down_at(tahiti));
        assert!(!Sun::at(five - 4 * HOUR).is_down_at(glasgow));
    }

    #[test]
    fn dusk_has_day_on_one_side_and_night_on_the_other() {
        for text in ["2026-12-22T17:00:00Z", "2026-06-21T03:00:00Z", "2026-03-21T09:00:00Z", "2026-09-22T09:00:00Z"] {
            let sun = Sun::at(time(text));
            let Dusk { line_from_west_to_east: line, is_night_to_the_north: is_north } = Dusk::new(&sun, 720);
            assert!((line[720][0] - line[0][0] - 1.0).abs() < 1e-9, "it goes once around the world");
            assert!(line.windows(2).all(|pair| pair[0][0] <= pair[1][0]), "it turns back");
            for [x, y] in line.into_iter().filter(|at| (0.01..0.99).contains(&at[1])) {
                let night = |y: f64| sun.is_down_at([x, y]);
                assert_eq!([night(y - 0.002), night(y + 0.002)], [is_north, !is_north], "{x} {y}");
            }
        }
    }
}
