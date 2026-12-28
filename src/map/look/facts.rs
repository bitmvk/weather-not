use super::{PixelsToALine, Terrain, part};
use crate::map::filled_in_parallel;
use crate::ui::palette::Rgb;
use crate::units::ZeroToOne;

const SHORTEST_DISTANCE_TOLD_APART: f64 = 2.5e-6;
const DOUBLINGS_UNTIL_THE_LONGEST_DISTANCE: f64 = 14.0;

const MOST_IN_A_BYTE: f32 = 255.0;

const NO_STREETS_KNOWN: ZeroToOne = 0.0;
const NO_STREETS_KNOWN_BESIDE_A_DISPUTED_BORDER: ZeroToOne = 0.2;
const BUILT_UP: ZeroToOne = 0.5;
const OPEN_COUNTRY: ZeroToOne = 0.75;
const GREEN: ZeroToOne = 1.0;

pub const HOW_FACTS_ARE_WRITTEN: [(&str, f32); 6] = [
    ("SHORTEST_DISTANCE_TOLD_APART", SHORTEST_DISTANCE_TOLD_APART as f32),
    ("DOUBLINGS_UNTIL_THE_LONGEST_DISTANCE", DOUBLINGS_UNTIL_THE_LONGEST_DISTANCE as f32),
    ("NO_STREETS_KNOWN_BESIDE_A_DISPUTED_BORDER", NO_STREETS_KNOWN_BESIDE_A_DISPUTED_BORDER),
    ("BUILT_UP", BUILT_UP),
    ("OPEN_COUNTRY", OPEN_COUNTRY),
    ("GREEN", GREEN),
];

pub struct Facts {
    pub land: Vec<[u8; 4]>,
    pub streets: Option<Vec<[u8; 4]>>,
}

pub fn facts(terrain: &Terrain, zoom: f64) -> Facts {
    Facts { land: land(terrain, zoom), streets: streets(terrain) }
}

fn land(terrain: &Terrain, zoom: f64) -> Vec<[u8; 4]> {
    let inland = terrain.points_inland();
    let widths_of_the_world_in_a_pixel = 1.0 / (zoom * f64::from(terrain.pixels_per_point));
    for_every_pixel_shown(terrain, |x, y| {
        let pixel = terrain.pixel(x, y);
        let far_inland = doublings_as_a_part(f64::from(inland.at(x as f32, y as f32)) / zoom);
        let to_a_border = terrain.borders.recognised.at(pixel).min(terrain.borders.disputed.at(pixel));
        let to_a_border = doublings_as_a_part(f64::from(to_a_border) * widths_of_the_world_in_a_pixel);
        let [far_inland, to_a_border] = [0.5 + 0.5 * far_inland, to_a_border].map(|part| rounded_by_chance(part, x, y));
        [far_inland, to_a_border, (what_covers_the_ground(terrain, pixel) * MOST_IN_A_BYTE).round() as u8]
    })
}

fn rounded_by_chance(part: ZeroToOne, x: usize, y: usize) -> u8 {
    const EVENLY_SPREAD_OVER_NEIGHBOURS: [f32; 3] = [0.067_110_56, 0.005_837_15, 52.982_918];
    let [across, down, times] = EVENLY_SPREAD_OVER_NEIGHBOURS;
    let chance = ((x as f32 * across + y as f32 * down).fract() * times).fract();
    (part * MOST_IN_A_BYTE + chance) as u8
}

fn streets(terrain: &Terrain) -> Option<Vec<[u8; 4]>> {
    const A_SMALL_STREET_BESIDE_A_WIDER_ONE: ZeroToOne = 0.5;
    let streets = terrain.streets.as_ref()?;
    Some(for_every_pixel_shown(terrain, |x, y| {
        let pixel = terrain.pixel(x, y);
        let small = part(&streets.small, pixel) * A_SMALL_STREET_BESIDE_A_WIDER_ONE;
        let narrow = small.max(part(&streets.side, pixel));
        let covers_that_blend_evenly = [narrow, part(&streets.main, pixel), part(&streets.motorway, pixel)];
        Rgb::from_linear(covers_that_blend_evenly).bytes()
    }))
}

fn for_every_pixel_shown(terrain: &Terrain, facts: impl Fn(usize, usize) -> [u8; 3] + Sync) -> Vec<[u8; 4]> {
    let [columns, rows] = &terrain.shown;
    filled_in_parallel([0; 4], [columns.len(), rows.len()], |x, y| {
        let [r, g, b] = facts(columns.start + x, rows.start + y);
        [r, g, b, u8::MAX]
    })
}

fn doublings_as_a_part(widths_of_the_world: f64) -> f32 {
    let doublings = (1.0 + widths_of_the_world.abs() / SHORTEST_DISTANCE_TOLD_APART).log2();
    (doublings / DOUBLINGS_UNTIL_THE_LONGEST_DISTANCE).min(1.0).copysign(widths_of_the_world) as f32
}

fn what_covers_the_ground(terrain: &Terrain, pixel: usize) -> ZeroToOne {
    let Some(streets) = &terrain.streets else {
        let to_a_disputed_border = terrain.borders.disputed.at(pixel);
        let is_beside_one = to_a_disputed_border < PixelsToALine::OUT_OF_REACH
            && to_a_disputed_border <= terrain.borders.recognised.at(pixel);
        return if is_beside_one { NO_STREETS_KNOWN_BESIDE_A_DISPUTED_BORDER } else { NO_STREETS_KNOWN };
    };
    let towards = |from: f32, to: f32, cover: f32| from + (to - from) * cover;
    let country_or_town = towards(OPEN_COUNTRY, BUILT_UP, part(&streets.built, pixel));
    towards(country_or_town, GREEN, part(&streets.green, pixel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_distance_is_written_alike_at_every_zoom_and_grows_away_from_the_coast() {
        let distances = [-0.03, -1e-3, -1e-5, 0.0, 1e-5, 1e-3, 0.03];
        assert!(distances.map(doublings_as_a_part).is_sorted_by(|a, b| a < b));
        assert_eq!([-1.0, 0.0, 1.0, f64::INFINITY].map(doublings_as_a_part), [-1.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn neighbours_that_are_rounded_differently_keep_what_lies_between_two_bytes() {
        for between in [0.1, 0.5, 0.8] {
            let part = (128.0 + between) / MOST_IN_A_BYTE;
            let bytes = (0..64).flat_map(|y| (0..64).map(move |x| f32::from(rounded_by_chance(part, x, y))));
            let mean = bytes.sum::<f32>() / (64.0 * 64.0);
            assert!((mean - 128.0 - between).abs() < 0.03, "{mean} for {between}");
        }
        assert_eq!([0.0, 1.0].map(|part| rounded_by_chance(part, 5, 9)), [0, u8::MAX]);
    }
}
