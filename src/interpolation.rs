use crate::units::ZeroToOne;
use std::ops::{Add, Mul, Sub};

pub fn lerp<N: Copy + Add<Output = N> + Sub<Output = N> + Mul<Output = N>>(from: N, to: N, part: N) -> N {
    from + (to - from) * part
}

pub fn smoothstep(part: ZeroToOne) -> ZeroToOne {
    part * part * (3.0 - 2.0 * part)
}

pub fn curve_past_hours(points: &[[f32; 2]], length_of_an_hour: f32) -> Vec<[f32; 2]> {
    const STEP: f32 = 4.0;
    if points.len() == 1 {
        return points.to_vec();
    }
    let (first, last) = (points[0][0], points[points.len() - 1][0]);
    let steps = ((last - first) / STEP).ceil();
    let at = |k: usize| first + (last - first) * k as f32 / steps;
    let mut weights = GaussianWeights::new(points, 1.5 * length_of_an_hour, (last - first) / steps);
    (0..=steps as usize).map(|k| [at(k), weights.straight_line_fitted_around(at(k), k)]).collect()
}

struct GaussianWeights<'a> {
    points: &'a [[f32; 2]],
    reach: f64,
    stride_in_reaches: f64,
    shrink: f64,
    weights: Vec<f64>,
    growths: Vec<f64>,
}

impl<'a> GaussianWeights<'a> {
    const STEPS_BETWEEN_EXACT_WEIGHTS: usize = 16;

    fn new(points: &'a [[f32; 2]], reach: f32, stride: f32) -> GaussianWeights<'a> {
        let (reach, none) = (f64::from(reach), vec![0.0; points.len()]);
        let stride_in_reaches = f64::from(stride) / reach;
        let shrink = (-stride_in_reaches.powi(2)).exp();
        GaussianWeights { points, reach, stride_in_reaches, shrink, weights: none.clone(), growths: none }
    }

    fn straight_line_fitted_around(&mut self, here: f32, step: usize) -> f32 {
        if step.is_multiple_of(Self::STEPS_BETWEEN_EXACT_WEIGHTS) {
            self.weigh_exactly_around(here);
        }
        let [mut w, mut wd, mut wdd, mut wv, mut wdv] = [0.0_f64; 5];
        for ((weight, growth), &[along, value]) in self.weights.iter_mut().zip(&mut self.growths).zip(self.points) {
            let (d, value) = (f64::from(along - here), f64::from(value));
            w += *weight;
            wd += *weight * d;
            wdd += *weight * d * d;
            wv += *weight * value;
            wdv += *weight * d * value;
            *weight *= *growth;
            *growth *= self.shrink;
        }
        ((wdd * wv - wd * wdv) / (wdd * w - wd * wd)) as f32
    }

    fn weigh_exactly_around(&mut self, here: f32) {
        let stride = self.stride_in_reaches;
        for ((weight, growth), &[along, _]) in self.weights.iter_mut().zip(&mut self.growths).zip(self.points) {
            let d = f64::from(along - here) / self.reach;
            *weight = (-0.5 * d * d).exp();
            *growth = (d * stride - 0.5 * stride * stride).exp();
        }
    }
}

pub fn value_on_a_curve(points: &[[f32; 2]], along: f32) -> f32 {
    let ([_, from], [_, to], part) = neighbours_and_part_between(points, |point| point[0], along);
    lerp(*from, *to, part)
}

pub fn neighbours_and_part_between<P>(points: &[P], place: fn(&P) -> f32, at: f32) -> (&P, &P, ZeroToOne) {
    if let [only] = points {
        return (only, only, 0.0);
    }
    let next = points.partition_point(|point| place(point) < at).clamp(1, points.len() - 1);
    let (from, to) = (&points[next - 1], &points[next]);
    (from, to, ((at - place(from)) / (place(to) - place(from))).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_hour_keeps_its_value_everywhere() {
        let one = [[12.0, 7.0]];
        assert_eq!(curve_past_hours(&one, 25.0), one);
        assert_eq!([0.0, 12.0, 90.0].map(|along| value_on_a_curve(&one, along)), [7.0; 3]);
    }

    fn straight_line_fitted_by_weighing_every_hour_anew(points: &[[f32; 2]], here: f32, reach: f32) -> f32 {
        let [mut w, mut wd, mut wdd, mut wv, mut wdv] = [0.0_f32; 5];
        for &[along, value] in points {
            let d = along - here;
            let weight = (-0.5 * (d / reach).powi(2)).exp();
            w += weight;
            wd += weight * d;
            wdd += weight * d * d;
            wv += weight * value;
            wdv += weight * d * value;
        }
        (wdd * wv - wd * wdv) / (wdd * w - wd * wd)
    }

    #[test]
    fn weights_carried_from_step_to_step_fit_the_line_that_weighing_anew_fits() {
        for (hours, hour) in [(24, 56.0), (24, 25.0), (48, 44.0), (168, 30.0)] {
            let points: Vec<[f32; 2]> =
                (0..hours).map(|i| [i as f32 * hour + 7.0, 12.0 + 6.0 * (i as f32 * 0.4).sin()]).collect();
            for [here, value] in curve_past_hours(&points, hour) {
                let anew = straight_line_fitted_by_weighing_every_hour_anew(&points, here, 1.5 * hour);
                assert!((value - anew).abs() < 1e-4, "{value} instead of {anew} at {here} of {hours} hours");
            }
        }
    }

    #[test]
    fn a_flowing_curve_stays_close_to_the_hours() {
        const HOUR: f32 = 25.0;
        let hours: Vec<[f32; 2]> =
            (0..24).map(|i| [i as f32 * HOUR, 24.0 + 6.0 * (i as f32 / 24.0 * std::f32::consts::TAU).cos()]).collect();
        let curve = curve_past_hours(&hours, HOUR);
        for [y, value] in hours {
            let near = curve.iter().min_by(|a, b| (a[0] - y).abs().total_cmp(&(b[0] - y).abs())).unwrap();
            assert!((near[1] - value).abs() < 0.7, "{} for {value}", near[1]);
        }
    }
}
