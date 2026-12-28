use super::PIXELS_BETWEEN_PLACES_A_DRAWING_CAN_START_AT;
use crate::interpolation::lerp;
use crate::map::bands::filled_in_parallel;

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
}
