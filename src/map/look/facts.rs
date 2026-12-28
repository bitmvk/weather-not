use super::{Terrain, part};
use crate::map::filled_in_parallel;
use crate::ui::palette::Rgb;
use crate::units::ZeroToOne;

const SHORTEST_DISTANCE_TOLD_APART: f64 = 2.5e-6;
const DOUBLINGS_UNTIL_THE_LONGEST_DISTANCE: f64 = 14.0;

const NO_STREETS_KNOWN: ZeroToOne = 0.0;
const BESIDE_THE_STREETS: ZeroToOne = 0.25;
const SMALL_STREET: ZeroToOne = 0.5;
const SIDE_STREET: ZeroToOne = 0.75;
const WIDE_STREET: ZeroToOne = 1.0;

pub const HOW_FACTS_ARE_WRITTEN: [(&str, f32); 6] = [
    ("SHORTEST_DISTANCE_TOLD_APART", SHORTEST_DISTANCE_TOLD_APART as f32),
    ("DOUBLINGS_UNTIL_THE_LONGEST_DISTANCE", DOUBLINGS_UNTIL_THE_LONGEST_DISTANCE as f32),
    ("BESIDE_THE_STREETS", BESIDE_THE_STREETS),
    ("SMALL_STREET", SMALL_STREET),
    ("SIDE_STREET", SIDE_STREET),
    ("WIDE_STREET", WIDE_STREET),
];

pub fn facts(terrain: &Terrain, zoom: f64) -> Vec<[u8; 4]> {
    let inland = terrain.points_inland();
    let [columns, rows] = &terrain.shown;
    filled_in_parallel([0; 4], [columns.len(), rows.len()], |x, y| {
        let (x, y) = (columns.start + x, rows.start + y);
        let far_inland = distance_as_a_part(f64::from(inland.at(x as f32, y as f32)) / zoom);
        let pixel = terrain.pixel(x, y);
        let borders_or_green = terrain.streets.as_ref().map_or(&terrain.borders, |streets| &streets.green);
        as_a_color_that_blends_evenly([far_inland, part(borders_or_green, pixel), street(terrain, pixel)])
    })
}

fn distance_as_a_part(widths_of_the_world: f64) -> ZeroToOne {
    let doublings = (1.0 + widths_of_the_world.abs() / SHORTEST_DISTANCE_TOLD_APART).log2();
    let part = (doublings / DOUBLINGS_UNTIL_THE_LONGEST_DISTANCE).min(1.0).copysign(widths_of_the_world);
    (0.5 + 0.5 * part) as ZeroToOne
}

fn street(terrain: &Terrain, pixel: usize) -> ZeroToOne {
    const LEAST_COVER: ZeroToOne = 0.4;
    let Some(streets) = &terrain.streets else { return NO_STREETS_KNOWN };
    let from_the_widest = [
        (&streets.motorway, WIDE_STREET),
        (&streets.main, WIDE_STREET),
        (&streets.side, SIDE_STREET),
        (&streets.small, SMALL_STREET),
    ];
    let widest = from_the_widest.into_iter().find(|(cover, _)| part(cover, pixel) > LEAST_COVER);
    widest.map_or(BESIDE_THE_STREETS, |(_, street)| street)
}

fn as_a_color_that_blends_evenly(facts: [ZeroToOne; 3]) -> [u8; 4] {
    let [r, g, b] = Rgb::from_linear(facts).bytes();
    [r, g, b, u8::MAX]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_distance_is_written_alike_at_every_zoom_and_grows_away_from_the_coast() {
        let distances = [-0.03, -1e-3, -1e-5, 0.0, 1e-5, 1e-3, 0.03];
        assert!(distances.map(distance_as_a_part).is_sorted_by(|a, b| a < b));
        assert_eq!(distance_as_a_part(0.0), 0.5);
        assert_eq!([-1.0, 1.0].map(distance_as_a_part), [0.0, 1.0]);
    }
}
