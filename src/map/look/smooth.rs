use super::PIXELS_BETWEEN_PLACES_A_DRAWING_CAN_START_AT;
use crate::interpolation::lerp;
use crate::map::bands::{filled_in_parallel, in_parallel_bands};

pub struct Smooth {
    size: [usize; 2],
    pixels_apart: usize,
    values: Vec<f32>,
}

impl Smooth {
    pub fn over(pixels: [usize; 2], pixels_apart: usize, value: impl Fn(f32, f32) -> f32 + Sync) -> Smooth {
        assert!(
            PIXELS_BETWEEN_PLACES_A_DRAWING_CAN_START_AT.is_multiple_of(pixels_apart),
            "a drawing that starts elsewhere has its values at other places"
        );
        let size = pixels.map(|v| v.div_ceil(pixels_apart) + 1);
        let middle = |i: usize| (i * pixels_apart) as f32 + Smooth::from_a_cell_to_its_middle(pixels_apart);
        let values = filled_in_parallel(0.0, size, |x, y| value(middle(x), middle(y)));
        Smooth { size, pixels_apart, values }
    }

    pub fn size(&self) -> [usize; 2] {
        self.size
    }

    pub fn values(&self) -> &[f32] {
        &self.values
    }

    pub fn each(&self, change: impl Fn(usize, usize, f32) -> f32 + Sync) -> Smooth {
        let [across, _] = self.size;
        let values = filled_in_parallel(0.0, self.size, |x, y| change(x, y, self.values[y * across + x]));
        Smooth { values, ..*self }
    }

    fn from_a_cell_to_its_middle(pixels_apart: usize) -> f32 {
        (pixels_apart as f32 - 1.0) / 2.0
    }

    pub fn at(&self, x: f32, y: f32) -> f32 {
        let [across, down] = self.size;
        let place = |v: f32, count: usize| {
            let cell = (v - Smooth::from_a_cell_to_its_middle(self.pixels_apart)) / self.pixels_apart as f32;
            let cell = cell.clamp(0.0, (count - 1) as f32);
            let first = (cell as usize).min(count - 2);
            (first, cell - first as f32)
        };
        let ((column, right), (row, low)) = (place(x, across), place(y, down));
        let between = |start: usize| lerp(self.values[start], self.values[start + 1], right);
        let start = row * across + column;
        lerp(between(start), between(start + across), low)
    }

    pub fn blurred(&self, reach_in_pixels: f32) -> Smooth {
        const AS_ROUND_AS_NEEDED: usize = 2;
        let reach = (reach_in_pixels / self.pixels_apart as f32).round() as usize;
        let mut values = self.values.clone();
        if reach > 0 {
            for _ in 0..AS_ROUND_AS_NEEDED {
                self.average_along_rows(&mut values, reach);
                self.average_along_columns(&mut values, reach);
            }
        }
        Smooth { values, ..*self }
    }

    fn average_along_rows(&self, values: &mut [f32], reach: usize) {
        let [across, _] = self.size;
        in_parallel_bands(values, across, |_, band| {
            let mut was = vec![0.0; across];
            for row in band.chunks_exact_mut(across) {
                was.copy_from_slice(row);
                let at = |x: isize| was[x.clamp(0, across as isize - 1) as usize];
                let reach = reach as isize;
                let mut sum: f32 = (-reach..=reach).map(at).sum();
                for (x, value) in row.iter_mut().enumerate() {
                    *value = sum / (2 * reach + 1) as f32;
                    sum += at(x as isize + reach + 1) - at(x as isize - reach);
                }
            }
        });
    }

    fn average_along_columns(&self, values: &mut [f32], reach: usize) {
        let [across, down] = self.size;
        let was = values.to_vec();
        let row = |y: isize| &was[y.clamp(0, down as isize - 1) as usize * across..][..across];
        in_parallel_bands(values, across, |first_row, band| {
            let reach = reach as isize;
            let mut sums = vec![0.0; across];
            for y in first_row as isize - reach..=first_row as isize + reach {
                sums.iter_mut().zip(row(y)).for_each(|(sum, value)| *sum += value);
            }
            for (i, line) in band.chunks_exact_mut(across).enumerate() {
                let y = (first_row + i) as isize;
                line.iter_mut().zip(&sums).for_each(|(value, sum)| *value = sum / (2 * reach + 1) as f32);
                let (coming, leaving) = (row(y + reach + 1), row(y - reach));
                for ((sum, coming), leaving) in sums.iter_mut().zip(coming).zip(leaving) {
                    *sum += coming - leaving;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slope_stays_a_slope() {
        let slope = Smooth::over([40, 24], 4, |x, y| x + 2.0 * y);
        for [x, y] in [[2.0, 2.0], [17.0, 9.0], [30.5, 20.0]] {
            assert!((slope.at(x, y) - (x + 2.0 * y)).abs() < 1e-3, "{x} {y}: {}", slope.at(x, y));
        }
    }

    #[test]
    fn a_blurred_slope_is_the_same_slope_away_from_its_ends() {
        let slope = Smooth::over([200, 200], 4, |x, y| x + 2.0 * y).blurred(8.0);
        assert!((slope.at(100.0, 80.0) - 260.0).abs() < 1e-2, "{}", slope.at(100.0, 80.0));
    }

    #[test]
    fn an_edge_gets_softer_the_wider_it_is_blurred() {
        let edge = Smooth::over([200, 200], 2, |x, _| if x < 100.0 { -1.0 } else { 1.0 });
        let at_ten_pixels_from_it = |reach: f32| edge.blurred(reach).at(110.0, 100.0);
        assert_eq!(at_ten_pixels_from_it(0.0), 1.0);
        assert!(at_ten_pixels_from_it(20.0) < 0.8 && at_ten_pixels_from_it(20.0) > at_ten_pixels_from_it(60.0));
    }
}
