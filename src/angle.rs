pub fn shortest_turn(degrees: f64) -> f64 {
    (degrees + 540.0).rem_euclid(360.0) - 180.0
}

pub fn turn_towards(from_degrees: f32, to_degrees: f32) -> f32 {
    shortest_turn(f64::from(to_degrees - from_degrees)) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_goes_the_short_way_around() {
        assert_eq!(turn_towards(350.0, 10.0), 20.0);
        assert_eq!(turn_towards(10.0, 350.0), -20.0);
        assert_eq!(shortest_turn(725.0), 5.0);
        assert_eq!(shortest_turn(-190.0), 170.0);
    }
}
