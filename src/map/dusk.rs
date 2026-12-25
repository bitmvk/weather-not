use super::world::{Point, degrees, world};
use crate::weather::sun::Sun;
use std::f64::consts::TAU;

pub fn is_night_at(sun: &Sun, at: Point) -> bool {
    let [lon, lat] = degrees(at).map(f64::from);
    sun.height_over(lat, lon).is_down()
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
    use crate::units::UnixSeconds;
    use crate::weather::HOUR;

    fn time(text: &str) -> UnixSeconds {
        text.parse::<jiff::Timestamp>().unwrap().as_second()
    }

    #[test]
    fn it_is_dark_at_five_in_a_scottish_winter() {
        let (glasgow, tahiti) = (world(-4.25, 55.86), world(-149.6, -17.5));
        let five = time("2026-12-22T17:00:00Z");
        assert!(is_night_at(&Sun::at(five), glasgow) && !is_night_at(&Sun::at(five), tahiti));
        assert!(!is_night_at(&Sun::at(five - 4 * HOUR), glasgow));
    }

    #[test]
    fn dusk_has_day_on_one_side_and_night_on_the_other() {
        for text in ["2026-12-22T17:00:00Z", "2026-06-21T03:00:00Z", "2026-03-21T09:00:00Z", "2026-09-22T09:00:00Z"] {
            let sun = Sun::at(time(text));
            let Dusk { line_from_west_to_east: line, is_night_to_the_north: is_north } = Dusk::new(&sun, 720);
            assert!((line[720][0] - line[0][0] - 1.0).abs() < 1e-9, "it goes once around the world");
            assert!(line.windows(2).all(|pair| pair[0][0] <= pair[1][0]), "it turns back");
            for [x, y] in line.into_iter().filter(|at| (0.01..0.99).contains(&at[1])) {
                let night = |y: f64| is_night_at(&sun, [x, y]);
                assert_eq!([night(y - 0.002), night(y + 0.002)], [is_north, !is_north], "{x} {y}");
            }
        }
    }
}
