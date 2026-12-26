use crate::ui::design::noise::grain;
use crate::ui::design::sight::{Sight, Weather};
use crate::units::ZeroToOne;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_3, TAU};

const SPOTS_DOWN: f32 = 28.0;
const SPOTS_ACROSS: f32 = 30.0;
const TALL_PER_WIDE: f32 = 0.925;

pub fn lines_of_a_whole_picture(columns: usize) -> f32 {
    const SHARE_OF_THE_COLUMNS: f32 = SPOTS_DOWN * TALL_PER_WIDE / SPOTS_ACROSS / 2.0;
    columns as f32 * SHARE_OF_THE_COLUMNS
}

type Point = [f32; 2];

const SUN: Point = [17.5, 12.0];
const FIRST_SPOT_UNDER_THE_CLOUD: f32 = 15.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    pub weather: Weather,
    pub is_dark: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tip {
    pub up: ZeroToOne,
    pub is_signal: bool,
}

#[derive(Clone, Copy)]
struct Print {
    spots_of_a_leaf: [f32; 2],
    left: f32,
}

impl Print {
    fn as_large_as_fits([across, down]: [usize; 2]) -> Print {
        let tall = SPOTS_DOWN / down as f32;
        let wide = tall * TALL_PER_WIDE;
        Print { spots_of_a_leaf: [wide, tall], left: (SPOTS_ACROSS - across as f32 * wide) / 2.0 }
    }

    fn spot(self, [column, row]: Point) -> Point {
        [self.left + column * self.spots_of_a_leaf[0], row * self.spots_of_a_leaf[1]]
    }
}

#[derive(Clone, Copy)]
struct Leaf {
    column: i32,
    row: i32,
    middle: Point,
}

impl Picture {
    pub fn of(sight: &Sight) -> Picture {
        Picture { weather: sight.weather, is_dark: sight.is_dark }
    }

    pub fn moves(self) -> bool {
        use Weather::*;
        matches!(self.weather, Drizzle | Rain | Storm | Snow | Ice | Fog | Wind)
            || self.is_dark && matches!(self.weather, Clear | Hot | Cold | Partly)
    }

    pub fn tips(self, size: [usize; 2], beat: i32) -> Vec<Tip> {
        let print = Print::as_large_as_fits(size);
        let [across, down] = size.map(|count| count as i32);
        let leaves = (0..down).flat_map(|row| (0..across).map(move |column| [column, row]));
        leaves.map(|leaf| self.tip(print, leaf, beat)).collect()
    }

    fn tip(self, print: Print, [column, row]: [i32; 2], beat: i32) -> Tip {
        const ACROSS: usize = 5;
        let points = (0..ACROSS * ACROSS).map(|k| {
            let within = |k: usize| (k as f32 + 0.5) / ACROSS as f32;
            print.spot([column as f32 + within(k % ACROSS), row as f32 + within(k / ACROSS)])
        });
        let count = (ACROSS * ACROSS) as f32;
        if self.weather == Weather::Storm {
            const UP_FOR_THE_BOLT: ZeroToOne = 0.96;
            let inside = points.clone().filter(|&point| is_in_the_bolt(point)).count() as f32;
            if inside > count / 2.0 {
                return Tip { up: UP_FOR_THE_BOLT, is_signal: true };
            }
        }
        let shape = points.map(|point| self.shape(point, beat)).sum::<f32>() / count;
        let leaf = Leaf { column, row, middle: print.spot([column as f32 + 0.5, row as f32 + 0.5]) };
        Tip { up: self.what_falls_or_shines(leaf, beat, shape).clamp(0.0, 1.0), is_signal: false }
    }

    fn shape(self, p: Point, beat: i32) -> f32 {
        const LARGE_CLOUD: (Point, f32) = ([15.0, 11.2], 1.28);
        let is_dark = self.is_dark;
        let sky = if is_dark { 0.04 } else { 0.10 };
        let shades = if is_dark { [0.74, 0.38] } else { [0.98, 0.46] };
        let sun_or_moon = |at, radius| if is_dark { moon(p, at, radius) } else { sun(p, at, radius) };
        let large_cloud = |shades| cloud(p, LARGE_CLOUD, shades);
        match self.weather {
            Weather::Hot if !is_dark => sun_with_rays(p),
            Weather::Clear | Weather::Cold | Weather::Hot => sun_or_moon(SUN, 7.0),
            Weather::Partly => {
                let at = if is_dark { [21.5, 7.6] } else { [19.5, 8.6] };
                let (cloud_at, times, gap) = ([12.5, 20.0], 1.12, 0.14);
                let is_beside_the_cloud = cloud(p, (cloud_at, times + gap), shades).is_some();
                let behind = || if is_beside_the_cloud { sky } else { sun_or_moon(at, 6.0) };
                cloud(p, (cloud_at, times), shades).unwrap_or_else(behind)
            }
            Weather::Cloudy => cloud(p, ([12.6, 19.6], 1.25), shades)
                .or_else(|| cloud(p, ([20.0, 9.6], 0.95), shades.map(|shade| shade * 0.5)))
                .unwrap_or(sky),
            Weather::Drizzle | Weather::Rain | Weather::Ice => large_cloud(shades).unwrap_or(sky * 0.6),
            Weather::Storm => large_cloud(shades.map(|shade| shade * 0.65)).unwrap_or(sky * 0.4),
            Weather::Snow if is_in_the_large_flake(p) => 0.98,
            Weather::Snow => sky * 0.7,
            Weather::Fog => fog(p, is_dark, beat),
            Weather::Wind => {
                let blows = if is_dark { 0.80 } else { 0.98 };
                if is_in_the_wind(p) { blows * gust(p, beat) } else { sky * 0.7 }
            }
        }
    }

    fn what_falls_or_shines(self, leaf: Leaf, beat: i32, shape: f32) -> f32 {
        let Leaf { column, row, middle } = leaf;
        let is_under_the_cloud = middle[1] >= FIRST_SPOT_UNDER_THE_CLOUD;
        let light = if self.is_dark { 0.92 } else { 1.0 };
        match self.weather {
            Weather::Clear | Weather::Hot | Weather::Cold | Weather::Partly if self.is_dark => {
                const DARK_ENOUGH_FOR_A_STAR: f32 = 0.2;
                if shape < DARK_ENOUGH_FOR_A_STAR { shape.max(star(leaf, beat)) } else { shape }
            }
            Weather::Rain if is_under_the_cloud => shape.max(light * streak([column, row], beat, [4, 6, 9])),
            Weather::Drizzle if is_under_the_cloud => shape.max(light * 0.80 * streak([column, row], beat, [4, 2, 7])),
            Weather::Ice if is_under_the_cloud => hail(column, row, beat).map_or_else(
                || shape.max(light * 0.8 * streak([column, row], beat, [3, 4, 7])),
                |hail| shape.max(light * hail),
            ),
            Weather::Snow => light * if is_in_a_small_flake(middle, beat) { shape.max(0.62) } else { shape },
            _ => shape,
        }
    }
}

fn apart(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn apart_as_seen(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot((a[1] - b[1]) * TALL_PER_WIDE)
}

fn rings_around(p: Point, at: Point, radius: f32, [brightest, darkest]: [f32; 2]) -> f32 {
    const FALLS_WITH_EVERY_FLAP: f32 = 0.055;
    const RINGS: f32 = 0.20;
    const RINGS_FADE_OVER: f32 = 9.0;
    let beyond = (apart_as_seen(p, at) - radius).max(0.0);
    let rings = RINGS * (beyond * 1.35).cos() * (-beyond / RINGS_FADE_OVER).exp();
    (brightest * (1.0 - FALLS_WITH_EVERY_FLAP * beyond + rings)).max(darkest)
}

fn sun(p: Point, at: Point, radius: f32) -> f32 {
    if apart_as_seen(p, at) < radius { 1.0 } else { rings_around(p, at, radius, [0.52, 0.06]) }
}

fn sun_with_rays(p: Point) -> f32 {
    const RAYS: f32 = 12.0;
    const RADIUS: f32 = 5.8;
    let from = [p[0] - SUN[0], (p[1] - SUN[1]) * TALL_PER_WIDE];
    let far = from[0].hypot(from[1]);
    let from_the_middle_of_a_ray = (from[1].atan2(from[0]) * RAYS / TAU).rem_euclid(1.0) - 0.5;
    let is_in_a_ray = (7.3..11.2).contains(&far) && from_the_middle_of_a_ray.abs() * far * TAU / RAYS < 0.85;
    match far {
        far if far < RADIUS => 1.0,
        _ if is_in_a_ray => 0.92,
        _ => rings_around(p, SUN, RADIUS, [0.36, 0.06]),
    }
}

fn moon(p: Point, at: Point, radius: f32) -> f32 {
    let bite = [at[0] + radius * 0.5, at[1] - radius * 0.24];
    let is_lit = apart_as_seen(p, at) < radius && apart_as_seen(p, bite) > radius * 0.88;
    if is_lit { 0.96 } else { rings_around(p, at, radius, [0.24, 0.04]) }
}

fn star(Leaf { column, row, middle }: Leaf, beat: i32) -> f32 {
    const RARE: f32 = 0.955;
    const CLEAR_OF_THE_MOON: f32 = 8.6;
    const BEATS_BETWEEN_TWINKLES: i32 = 11;
    let of_this_one = |salt: i32| grain(column * 3 + salt, row * 7 + 5 * salt);
    if of_this_one(1) < RARE || apart_as_seen(middle, SUN) < CLEAR_OF_THE_MOON {
        return 0.0;
    }
    let twinkles =
        (beat + (of_this_one(4) * BEATS_BETWEEN_TWINKLES as f32) as i32).rem_euclid(BEATS_BETWEEN_TWINKLES) == 1;
    let light = 0.35 + 0.6 * of_this_one(9);
    if twinkles { light * 0.4 } else { light }
}

fn cloud(p: Point, (at, times): (Point, f32), [top, foot]: [f32; 2]) -> Option<f32> {
    const PUFFS: [[f32; 3]; 4] = [[-6.6, -1.0, 3.6], [-2.2, -4.2, 5.0], [4.0, -3.0, 4.4], [8.0, -0.4, 3.0]];
    const FOOT: f32 = 2.6;
    const TALL: f32 = 11.6;
    let q = [(p[0] - at[0]) / times, (p[1] - at[1]) / times];
    let is_in_the_base = q[1] > -1.5 && q[0].abs() < 8.0;
    let is_in_an_end = apart(q, [-7.4, 0.0]) < FOOT || apart(q, [8.4, 0.0]) < FOOT;
    let is_in_a_puff = PUFFS.iter().any(|&[x, y, radius]| apart(q, [x, y]) < radius);
    (q[1] <= FOOT && (is_in_the_base || is_in_an_end || is_in_a_puff)).then(|| {
        let down = ((q[1] + TALL - FOOT) / TALL).clamp(0.0, 1.0);
        top + (foot - top) * down.powf(1.6)
    })
}

fn from_a_line(p: Point, a: Point, b: Point) -> f32 {
    let (along, from) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let length = along[0] * along[0] + along[1] * along[1];
    let part = ((along[0] * from[0] + along[1] * from[1]) / length).clamp(0.0, 1.0);
    apart(p, [a[0] + along[0] * part, a[1] + along[1] * part])
}

fn is_in_the_bolt(p: Point) -> bool {
    const BOLT: [Point; 7] =
        [[16.0, 13.0], [11.0, 21.0], [15.6, 21.0], [13.2, 28.0], [21.4, 18.2], [16.8, 18.2], [20.6, 13.0]];
    let edges = (0..BOLT.len()).map(|i| (BOLT[i], BOLT[(i + 1) % BOLT.len()]));
    let crossed = edges.filter(|&(a, b)| {
        let x = || (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0];
        (a[1] > p[1]) != (b[1] > p[1]) && p[0] < x()
    });
    crossed.count() % 2 == 1
}

fn streak([column, row]: [i32; 2], beat: i32, [between, long, period]: [i32; 3]) -> f32 {
    let lane = column + row.div_euclid(2);
    if lane.rem_euclid(between) != 0 {
        return 0.0;
    }
    let start = lane.div_euclid(between).rem_euclid(3) * period / 3 + (grain(lane, 5) * 3.0) as i32;
    let along = (row - beat - start).rem_euclid(period);
    if along < long { 0.62 + 0.38 * (along + 1) as f32 / long as f32 } else { 0.0 }
}

fn hail(column: i32, row: i32, beat: i32) -> Option<f32> {
    const FIELD: i32 = 6;
    let row = row - beat;
    let is_a_field_of_hail = (column.div_euclid(FIELD) + row.div_euclid(FIELD)) % 2 == 0;
    let is_a_stone = [column, row].into_iter().all(|place| [1, 2].contains(&place.rem_euclid(FIELD)));
    is_a_field_of_hail.then_some(if is_a_stone { 1.0 } else { 0.0 })
}

fn is_in_the_large_flake(p: Point) -> bool {
    const MIDDLE: Point = [14.5, 12.0];
    const ARM: f32 = 10.2;
    let from = [p[0] - MIDDLE[0], p[1] - MIDDLE[1]];
    (0..3).any(|arm| {
        let (sin, cos) = (arm as f32 * FRAC_PI_3 + FRAC_PI_2).sin_cos();
        let (along, beside) = (from[0] * cos + from[1] * sin, -from[0] * sin + from[1] * cos);
        let from_the_twig = along.abs() - ARM * 0.5;
        let is_in_a_twig =
            (0.0..ARM * 0.3).contains(&from_the_twig) && (beside.abs() - from_the_twig * 1.25).abs() < 0.8;
        along.abs() <= ARM && beside.abs() < 0.72 || is_in_a_twig
    })
}

fn is_in_a_small_flake([x, y]: Point, beat: i32) -> bool {
    const FLAKE: [&[u8; 5]; 5] = [b"..#..", b".#.#.", b"#.#.#", b".#.#.", b"..#.."];
    const COLUMNS_AND_STARTS: [[i32; 2]; 6] = [[26, 3], [2, 4], [25, 22], [4, 23], [27, 13], [1, 14]];
    const PATH: i32 = SPOTS_DOWN as i32 + 5;
    let (column, row) = (x.floor() as i32, y.floor() as i32);
    COLUMNS_AND_STARTS.iter().any(|&[x, start]| {
        let y = (start + beat).rem_euclid(PATH);
        let (i, j) = (column - x + 2, row - y + 2);
        (0..5).contains(&i) && (0..5).contains(&j) && FLAKE[j as usize][i as usize] == b'#'
    })
}

fn fog(p: Point, is_dark: bool, beat: i32) -> f32 {
    const HALF_A_BANK: f32 = 1.05;
    const BANKS: [[f32; 4]; 7] = [
        [2.0, 23.0, 3.0, 0.42],
        [7.0, 29.0, 7.0, 0.66],
        [1.0, 20.0, 11.0, 0.90],
        [9.0, 28.0, 15.0, 0.96],
        [3.0, 25.0, 19.0, 0.80],
        [10.0, 29.0, 23.0, 0.52],
        [1.0, 16.0, 26.6, 0.34],
    ];
    let mut banks = BANKS.iter().enumerate();
    let bank = banks.find(|&(i, &[from, to, y, _])| {
        let towards = if i % 2 == 0 { 1.0 } else { -1.0 };
        let drift = (beat as f32 * 0.25 + i as f32).sin() * 2.0 * towards;
        from_a_line(p, [from + drift, y], [to + drift, y]) < HALF_A_BANK
    });
    let light = bank.map_or(0.05, |(_, bank)| bank[3]);
    if is_dark && bank.is_some() { 0.16 + light * 0.62 } else { light }
}

fn is_in_the_wind(p: Point) -> bool {
    let up = -1.0;
    let down = 1.0;
    is_in_a_curl(p, [2.0, 11.0], 14.5, 3.5, up)
        || is_in_a_curl(p, [2.0, 15.0], 21.0, 3.5, down)
        || is_in_a_curl(p, [2.0, 19.0], 9.5, 3.0, down)
}

fn is_in_a_curl(p: Point, from: Point, long: f32, radius: f32, towards: f32) -> bool {
    const HALF: f32 = 0.95;
    const TURNS: f32 = 4.1;
    let middle = [from[0] + long, from[1] + towards * radius];
    let [x, y] = [p[0] - middle[0], (p[1] - middle[1]) * towards];
    let turned = x.atan2(-y).rem_euclid(TAU);
    let is_on_the_ring = (apart(p, middle) - radius).abs() < HALF && turned < TURNS;
    from_a_line(p, from, [middle[0], from[1]]) < HALF || is_on_the_ring
}

fn gust(p: Point, beat: i32) -> f32 {
    const BETWEEN_GUSTS: f32 = 17.0;
    const LONG: f32 = 4.0;
    let behind = (beat as f32 * 1.5 - p[0]).rem_euclid(BETWEEN_GUSTS);
    if behind < LONG { 0.62 } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USUAL: [usize; 2] = [28, 24];

    #[test]
    fn a_sun_is_as_wide_as_it_is_tall_on_every_board() {
        const LIT: f32 = 0.9;
        for [across, down] in [USUAL, [28, 16], [14, 12], [32, 26]] {
            let tips = Picture { weather: Weather::Clear, is_dark: false }.tips([across, down], 0);
            let is_lit = |column: usize, row: usize| tips[row * across + column].up > LIT;
            let wide = (0..across).filter(|&column| (0..down).any(|row| is_lit(column, row))).count();
            let tall = (0..down).filter(|&row| (0..across).any(|column| is_lit(column, row))).count();
            assert!(wide > 3 && wide.abs_diff(tall) <= 1, "{wide} by {tall} on {across} by {down}");
        }
    }

    #[test]
    fn a_wider_board_has_the_same_picture_in_its_middle() {
        let picture = Picture { weather: Weather::Partly, is_dark: false };
        let [across, down] = USUAL;
        let (usual, wide) = (picture.tips(USUAL, 0), picture.tips([across + 10, down], 0));
        for row in 0..down {
            let from = row * (across + 10) + 5;
            for (usual, wide) in usual[row * across..(row + 1) * across].iter().zip(&wide[from..from + across]) {
                assert_eq!(usual.is_signal, wide.is_signal);
                assert!((usual.up - wide.up).abs() < 0.001, "{} and {}", usual.up, wide.up);
            }
        }
    }
}
