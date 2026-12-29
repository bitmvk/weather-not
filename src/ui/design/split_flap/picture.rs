use super::colours::{Colours, Flaps};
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
const RADIUS_OF_THE_SUN: f32 = 7.0;
const RADIUS_OF_A_HOT_SUN: f32 = 5.8;
const SUN_BEHIND_A_CLOUD: Point = [19.5, 8.6];
const MOON_BEHIND_A_CLOUD: Point = [21.5, 7.6];
const RADIUS_BEHIND_A_CLOUD: f32 = 6.0;
const CLOUD_BEFORE_THE_SUN: (Point, f32) = ([12.5, 20.0], 1.12);
const FIRST_SPOT_UNDER_THE_CLOUD: f32 = 15.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Night,
    Day,
    DayInInk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    pub weather: Weather,
    pub sky: Sky,
}

struct Shades {
    sky: f32,
    cloud: [f32; 2],
    times_the_cloud_of_a_storm: f32,
    sun_or_moon: f32,
    rings: [f32; 2],
    wind: f32,
    falls: f32,
    least_of_a_bank_of_fog: f32,
    times_a_bank_of_fog: f32,
}

const LIGHT_BY_NIGHT: Shades = Shades {
    sky: 0.04,
    cloud: [0.74, 0.38],
    times_the_cloud_of_a_storm: 0.65,
    sun_or_moon: 0.96,
    rings: [0.24, 0.04],
    wind: 0.80,
    falls: 0.92,
    least_of_a_bank_of_fog: 0.16,
    times_a_bank_of_fog: 0.62,
};

const LIGHT_BY_DAY: Shades = Shades {
    sky: 0.10,
    cloud: [0.98, 0.46],
    times_the_cloud_of_a_storm: 0.65,
    sun_or_moon: 1.0,
    rings: [0.52, 0.06],
    wind: 0.98,
    falls: 1.0,
    least_of_a_bank_of_fog: 0.0,
    times_a_bank_of_fog: 1.0,
};

const INK_BY_DAY: Shades = Shades {
    sky: 0.0,
    cloud: [0.24, 0.60],
    times_the_cloud_of_a_storm: 1.45,
    sun_or_moon: 0.0,
    rings: [0.24, 0.0],
    wind: 0.80,
    falls: 1.0,
    least_of_a_bank_of_fog: 0.0,
    times_a_bank_of_fog: 0.70,
};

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
    pub fn of(sight: &Sight, flaps: Flaps) -> Picture {
        let sky = match (sight.is_dark, flaps) {
            (true, _) => Sky::Night,
            (false, Flaps::Black) => Sky::Day,
            (false, Flaps::White) => Sky::DayInInk,
        };
        Picture { weather: sight.weather, sky }
    }

    pub fn colours(self) -> &'static Colours {
        Colours::of(match self.sky {
            Sky::Night | Sky::Day => Flaps::Black,
            Sky::DayInInk => Flaps::White,
        })
    }

    fn is_dark(self) -> bool {
        self.sky == Sky::Night
    }

    fn shades(self) -> &'static Shades {
        match self.sky {
            Sky::Night => &LIGHT_BY_NIGHT,
            Sky::Day => &LIGHT_BY_DAY,
            Sky::DayInInk => &INK_BY_DAY,
        }
    }

    pub fn moves(self) -> bool {
        use Weather::*;
        matches!(self.weather, Drizzle | Rain | Storm | Snow | Ice | Fog | Wind)
            || self.is_dark() && matches!(self.weather, Clear | Hot | Cold | Partly)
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
        let signals = points.clone().filter(|&point| self.is_a_signal_at(point)).count() as f32;
        if signals > count / 2.0 {
            const UP_FOR_A_SIGNAL: ZeroToOne = 0.96;
            return Tip { up: UP_FOR_A_SIGNAL, is_signal: true };
        }
        let shape = points.map(|point| self.shape(point, beat)).sum::<f32>() / count;
        let leaf = Leaf { column, row, middle: print.spot([column as f32 + 0.5, row as f32 + 0.5]) };
        Tip { up: self.what_falls_or_shines(leaf, beat, shape).clamp(0.0, 1.0), is_signal: false }
    }

    fn is_a_signal_at(self, p: Point) -> bool {
        let has_an_orange_sun = self.sky == Sky::DayInInk;
        match self.weather {
            Weather::Storm => is_in_the_bolt(p),
            _ if !has_an_orange_sun => false,
            Weather::Clear | Weather::Cold => is_in_the_sun(p, SUN, RADIUS_OF_THE_SUN),
            Weather::Hot => is_in_the_sun(p, SUN, RADIUS_OF_A_HOT_SUN) || is_in_a_ray(p),
            Weather::Partly => {
                is_in_the_sun(p, SUN_BEHIND_A_CLOUD, RADIUS_BEHIND_A_CLOUD)
                    && !is_in_or_beside_the_cloud_before_the_sun(p)
            }
            _ => false,
        }
    }

    fn shape(self, p: Point, beat: i32) -> f32 {
        const LARGE_CLOUD: (Point, f32) = ([15.0, 11.2], 1.28);
        let is_dark = self.is_dark();
        let look = self.shades();
        let (sky, shades) = (look.sky, look.cloud);
        let sun_or_moon = |at, radius| {
            let is_lit = if is_dark { is_in_the_moon(p, at, radius) } else { is_in_the_sun(p, at, radius) };
            if is_lit { look.sun_or_moon } else { rings_around(p, at, radius, look.rings) }
        };
        let large_cloud = |shades| cloud(p, LARGE_CLOUD, shades);
        match self.weather {
            Weather::Hot if !is_dark => sun_with_rays(p, look),
            Weather::Clear | Weather::Cold | Weather::Hot => sun_or_moon(SUN, RADIUS_OF_THE_SUN),
            Weather::Partly => {
                let at = if is_dark { MOON_BEHIND_A_CLOUD } else { SUN_BEHIND_A_CLOUD };
                let is_beside_the_cloud = is_in_or_beside_the_cloud_before_the_sun(p);
                let behind = || if is_beside_the_cloud { sky } else { sun_or_moon(at, RADIUS_BEHIND_A_CLOUD) };
                cloud(p, CLOUD_BEFORE_THE_SUN, shades).unwrap_or_else(behind)
            }
            Weather::Cloudy => cloud(p, ([12.6, 19.6], 1.25), shades)
                .or_else(|| cloud(p, ([20.0, 9.6], 0.95), shades.map(|shade| shade * 0.5)))
                .unwrap_or(sky),
            Weather::Drizzle | Weather::Rain | Weather::Ice => large_cloud(shades).unwrap_or(sky * 0.6),
            Weather::Storm => {
                large_cloud(shades.map(|shade| shade * look.times_the_cloud_of_a_storm)).unwrap_or(sky * 0.4)
            }
            Weather::Snow if is_in_the_large_flake(p) => 0.98,
            Weather::Snow => sky * 0.7,
            Weather::Fog => fog(p, look, beat),
            Weather::Wind if is_in_the_wind(p) => look.wind * gust(p, beat),
            Weather::Wind => sky * 0.7,
        }
    }

    fn what_falls_or_shines(self, leaf: Leaf, beat: i32, shape: f32) -> f32 {
        let Leaf { column, row, middle } = leaf;
        let is_under_the_cloud = middle[1] >= FIRST_SPOT_UNDER_THE_CLOUD;
        let light = self.shades().falls;
        match self.weather {
            weather if weather.is_fair() && self.is_dark() => {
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

fn is_in_the_sun(p: Point, at: Point, radius: f32) -> bool {
    apart_as_seen(p, at) < radius
}

fn is_in_a_ray(p: Point) -> bool {
    const RAYS: f32 = 12.0;
    let from = [p[0] - SUN[0], (p[1] - SUN[1]) * TALL_PER_WIDE];
    let far = from[0].hypot(from[1]);
    let from_the_middle_of_a_ray = (from[1].atan2(from[0]) * RAYS / TAU).rem_euclid(1.0) - 0.5;
    (7.3..11.2).contains(&far) && from_the_middle_of_a_ray.abs() * far * TAU / RAYS < 0.85
}

fn sun_with_rays(p: Point, look: &Shades) -> f32 {
    const RAY_BESIDE_THE_SUN: f32 = 0.92;
    const SHARE_LEFT_BETWEEN_THE_RAYS: f32 = 0.36 / 0.52;
    match p {
        p if is_in_the_sun(p, SUN, RADIUS_OF_A_HOT_SUN) => look.sun_or_moon,
        p if is_in_a_ray(p) => look.sun_or_moon * RAY_BESIDE_THE_SUN,
        p => {
            let [brightest, darkest] = look.rings;
            rings_around(p, SUN, RADIUS_OF_A_HOT_SUN, [brightest * SHARE_LEFT_BETWEEN_THE_RAYS, darkest])
        }
    }
}

fn is_in_the_moon(p: Point, at: Point, radius: f32) -> bool {
    let bite = [at[0] + radius * 0.5, at[1] - radius * 0.24];
    apart_as_seen(p, at) < radius && apart_as_seen(p, bite) > radius * 0.88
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

fn is_in_or_beside_the_cloud_before_the_sun(p: Point) -> bool {
    const GAP: f32 = 0.14;
    let (at, times) = CLOUD_BEFORE_THE_SUN;
    cloud(p, (at, times + GAP), [0.0; 2]).is_some()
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

fn fog(p: Point, look: &Shades, beat: i32) -> f32 {
    const HALF_A_BANK: f32 = 1.05;
    const BETWEEN_THE_BANKS: f32 = 0.05;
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
    bank.map_or(BETWEEN_THE_BANKS, |(_, bank)| look.least_of_a_bank_of_fog + bank[3] * look.times_a_bank_of_fog)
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
    use crate::ui::design::sight::WeatherInSight;

    const USUAL: [usize; 2] = [28, 24];

    #[test]
    fn a_sun_is_as_wide_as_it_is_tall_on_every_board() {
        const LIT: f32 = 0.9;
        let boards = [USUAL, [28, 16], [14, 12], [32, 26]];
        let skies = [Sky::Day, Sky::DayInInk];
        for ([across, down], sky) in boards.into_iter().flat_map(|board| skies.map(|sky| (board, sky))) {
            let tips = Picture { weather: Weather::Clear, sky }.tips([across, down], 0);
            let is_lit = |column: usize, row: usize| tips[row * across + column].up > LIT;
            let wide = (0..across).filter(|&column| (0..down).any(|row| is_lit(column, row))).count();
            let tall = (0..down).filter(|&row| (0..across).any(|column| is_lit(column, row))).count();
            assert!(wide > 3 && wide.abs_diff(tall) <= 1, "{wide} by {tall} on {across} by {down}");
        }
    }

    #[test]
    fn a_wider_board_has_the_same_picture_in_its_middle() {
        let picture = Picture { weather: Weather::Partly, sky: Sky::Day };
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

    #[test]
    fn a_night_is_the_same_black_panel_on_both_boards_and_a_day_is_not() {
        let mut sight = WeatherInSight::NONE.sight();
        let pictures = |sight: &Sight| [Flaps::Black, Flaps::White].map(|flaps| Picture::of(sight, flaps));
        sight.is_dark = true;
        let [on_black, on_white] = pictures(&sight);
        assert_eq!(on_black, on_white);
        sight.is_dark = false;
        let [on_black, on_white] = pictures(&sight);
        assert_ne!(on_black, on_white);
    }

    #[test]
    fn the_sun_is_a_signal_only_on_white_flaps() {
        let has_a_signal = |weather, sky| Picture { weather, sky }.tips(USUAL, 0).iter().any(|tip| tip.is_signal);
        for weather in [Weather::Clear, Weather::Hot, Weather::Cold, Weather::Partly] {
            assert!(has_a_signal(weather, Sky::DayInInk), "{weather:?}");
            assert!(!has_a_signal(weather, Sky::Day), "{weather:?}");
            assert!(!has_a_signal(weather, Sky::Night), "{weather:?}");
        }
    }
}
