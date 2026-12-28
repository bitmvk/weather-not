use crate::ui::palette::Rgb;
use crate::units::{Celsius, Extent};
use crate::weather::Hour;
use rune::{LineCap, Shape};

const LEAST_DEGREES_IN_THE_HOURS: Celsius = 6.0;
pub const LEAST_DEGREES_IN_A_GRAPH: Celsius = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct RuleOfTheScale {
    pub least_degrees: Celsius,
    pub is_centred: bool,
    pub takes_in_the_feeling: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Scale {
    pub shown: Extent,
    pub degrees: Celsius,
}

impl RuleOfTheScale {
    pub const FROM_THE_COLDEST: RuleOfTheScale =
        RuleOfTheScale { least_degrees: LEAST_DEGREES_IN_THE_HOURS, is_centred: false, takes_in_the_feeling: false };
    pub const CENTRED: RuleOfTheScale = RuleOfTheScale { is_centred: true, ..RuleOfTheScale::FROM_THE_COLDEST };

    pub fn of_the_hours<'a>(self, hours: impl IntoIterator<Item = &'a Hour>) -> Scale {
        let margin = |hour: &Hour| hour.margin.unwrap_or(0.0);
        let feeling = |hour: &Hour| self.takes_in_the_feeling.then_some(hour.feels);
        let ends = |hour: &Hour| [hour.temp - margin(hour), hour.temp + margin(hour)].into_iter().chain(feeling(hour));
        let temps = Extent::of(hours.into_iter().flat_map(ends));
        let degrees = temps.length().max(self.least_degrees);
        let spare = degrees - temps.length();
        let below = if self.is_centred { spare / 2.0 } else { 0.0 };
        Scale { shown: Extent { least: temps.least - below, most: temps.most + spare - below }, degrees }
    }
}

impl Scale {
    pub fn x(&self, temp: Celsius, [from, to]: [f32; 2]) -> f32 {
        from + (temp - self.shown.least) / self.degrees * (to - from)
    }
}

pub fn steps_across(width: f32) -> impl Iterator<Item = f32> {
    const STEP: f32 = 3.0;
    let steps = (width / STEP).ceil();
    (0..=steps as usize).map(move |k| width * k as f32 / steps)
}

pub fn curve_without_overshoot(points: &[[f32; 2]], x: f32) -> f32 {
    let i = points.partition_point(|p| p[0] <= x);
    let (Some(from), Some(to)) = (i.checked_sub(1), points.get(i)) else {
        return if i == 0 { points[0][1] } else { points[points.len() - 1][1] };
    };
    let climb = |i: usize| (points[i + 1][1] - points[i][1]) / (points[i + 1][0] - points[i][0]);
    let slope = |i: usize| {
        if i == 0 || i + 1 == points.len() {
            return 0.0;
        }
        let (a, b) = (climb(i - 1), climb(i));
        let turns_around = a * b <= 0.0;
        if turns_around { 0.0 } else { 2.0 * a * b / (a + b) }
    };
    let ([x0, a], [x1, b]) = (points[from], *to);
    let wide = x1 - x0;
    hermite_curve([a, b], [wide * slope(from), wide * slope(i)], (x - x0) / wide)
}

fn hermite_curve([from, to]: [f32; 2], [climb_at_from, climb_at_to]: [f32; 2], t: f32) -> f32 {
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * from
        + (t3 - 2.0 * t2 + t) * climb_at_from
        + (3.0 * t2 - 2.0 * t3) * to
        + (t3 - t2) * climb_at_to
}

pub fn values_under_a_label(line: &[[f32; 2]], x: f32) -> Extent {
    const HALF_A_LABEL: f32 = 15.0;
    Extent::of(line.iter().filter(|point| (point[0] - x).abs() <= HALF_A_LABEL).map(|point| point[1]))
}

pub fn two_triangles([a, b]: [[f32; 2]; 2], [c, d]: [[f32; 2]; 2]) -> [[f32; 2]; 6] {
    [a, b, d, a, d, c]
}

pub fn mesh_as_a_fill_leaves_notches_in_a_tall_curve(
    one: &[[f32; 2]],
    other: &[[f32; 2]],
    has_something_to_show: impl Fn([f32; 2]) -> bool,
) -> Vec<[f32; 2]> {
    let sides: Vec<[[f32; 2]; 2]> = one.iter().zip(other).map(|(&a, &b)| [a, b]).collect();
    let shown = sides.windows(2).filter(|pair| pair.iter().any(|side| has_something_to_show(side[0])));
    shown.flat_map(|pair| two_triangles(pair[0], pair[1])).collect()
}

pub fn likely_range(temps: &[[f32; 2]], margins: &[[f32; 2]], spot: impl Fn([f32; 2]) -> [f32; 2]) -> Vec<[f32; 2]> {
    let edge = |sign: f32| -> Vec<[f32; 2]> {
        let ends = temps.iter().zip(margins);
        ends.map(|(&[along, temp], &[_, margin])| spot([along, temp + sign * margin])).collect()
    };
    mesh_as_a_fill_leaves_notches_in_a_tall_curve(&edge(-1.0), &edge(1.0), |_| true)
}

pub fn line_coloured_by_heat(
    shape: Shape,
    temps: &[[f32; 2]],
    spot: impl Fn([f32; 2]) -> [f32; 2],
    width: f32,
    color: impl Fn(Celsius) -> Rgb,
) -> Shape {
    temps.windows(2).fold(shape, |shape, pair| {
        let middle = (pair[0][1] + pair[1][1]) / 2.0;
        shape.line(spot(pair[0]), spot(pair[1]), width, LineCap::Round, color(middle).into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_spans_the_least_degrees_from_the_coldest_or_around_the_temperatures() {
        let hours = [10.0, 12.0].map(|temp| Hour { temp, feels: 3.0, margin: Some(0.5), ..Hour::default() });
        let line = [100.0, 160.0];
        let from_the_coldest = RuleOfTheScale::FROM_THE_COLDEST.of_the_hours(&hours);
        assert_eq!([9.5, 12.5].map(|temp| from_the_coldest.x(temp, line)), [100.0, 130.0]);
        let centred = RuleOfTheScale::CENTRED.of_the_hours(&hours);
        assert_eq!([9.5, 12.5].map(|temp| centred.x(temp, line)), [115.0, 145.0]);
        let with_the_feeling = RuleOfTheScale { takes_in_the_feeling: true, ..RuleOfTheScale::FROM_THE_COLDEST };
        let with_the_feeling = with_the_feeling.of_the_hours(&hours);
        assert_eq!((with_the_feeling.shown.least, with_the_feeling.degrees), (3.0, 9.5));
    }

    #[test]
    fn the_ribbon_meets_every_day_and_stays_between_them() {
        let points = [[10.0, 3.0], [20.0, 9.0], [30.0, 9.0], [40.0, -2.0], [50.0, 4.0]];
        let bend = |x| curve_without_overshoot(&points, x);
        for [x, value] in points {
            assert!((bend(x) - value).abs() < 0.001);
        }
        for pair in points.windows(2) {
            let (low, high) = (pair[0][1].min(pair[1][1]), pair[0][1].max(pair[1][1]));
            for k in 0..=10 {
                let value = bend(pair[0][0] + k as f32);
                assert!((low - 0.001..=high + 0.001).contains(&value), "{value}");
            }
        }
        assert_eq!((bend(0.0), bend(99.0)), (3.0, 4.0), "level before the first and after the last");
    }

    #[test]
    fn a_mesh_covers_what_is_between_two_lines_once() {
        let area = |mesh: &[[f32; 2]]| -> f32 {
            let of = |t: &[[f32; 2]]| {
                ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])).abs() / 2.0
            };
            mesh.chunks(3).map(of).sum()
        };
        let (top, bottom) = ([[0.0, 0.0], [10.0, 4.0], [20.0, 0.0]], [[0.0, 10.0], [10.0, 10.0], [20.0, 10.0]]);
        assert_eq!(area(&mesh_as_a_fill_leaves_notches_in_a_tall_curve(&top, &bottom, |_| true)), 160.0);
        let first_half_only = |point: [f32; 2]| point[0] < 10.0;
        assert_eq!(area(&mesh_as_a_fill_leaves_notches_in_a_tall_curve(&top, &bottom, first_half_only)), 80.0);
    }
}
