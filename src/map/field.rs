use std::sync::Arc;

const FULL: f32 = 255.0;
const ALL_AROUND_IN_DEGREES: f32 = 359.9;

pub struct Field {
    pub width: usize,
    pub height: usize,
    pub west: f32,
    pub north: f32,
    pub step: f32,
    pub planes: Vec<Vec<u8>>,
}

pub struct Blend {
    at: [usize; 4],
    weights: [f32; 4],
}

impl Blend {
    fn by_catmull_and_rom(position: f32, index: impl Fn(isize) -> usize) -> Blend {
        let first = position.floor();
        let t = position - first;
        let (t2, t3) = (t * t, t * t * t);
        Blend {
            at: std::array::from_fn(|i| index(first as isize + i as isize - 1)),
            weights: [
                -0.5 * t3 + t2 - 0.5 * t,
                1.5 * t3 - 2.5 * t2 + 1.0,
                -1.5 * t3 + 2.0 * t2 + 0.5 * t,
                0.5 * t3 - 0.5 * t2,
            ],
        }
    }
}

impl Field {
    pub fn column(&self, lon: f32) -> Blend {
        let width = self.width as isize;
        let position = (lon - self.west).rem_euclid(360.0) / self.step;
        if self.width as f32 * self.step > ALL_AROUND_IN_DEGREES {
            Blend::by_catmull_and_rom(position, |i| i.rem_euclid(width) as usize)
        } else {
            Blend::by_catmull_and_rom(position, |i| i.clamp(0, width - 1) as usize)
        }
    }

    pub fn row(&self, lat: f32) -> Blend {
        let last = self.height as isize - 1;
        Blend::by_catmull_and_rom((self.north - lat) / self.step, |i| i.clamp(0, last) as usize)
    }

    pub fn at(&self, plane: usize, column: &Blend, row: &Blend) -> f32 {
        blend_rows(row, row.at.map(|y| self.across(plane, y, column)))
    }

    fn across(&self, plane: usize, y: usize, column: &Blend) -> f32 {
        let line = &self.planes[plane][y * self.width..][..self.width];
        (0..4).map(|i| f32::from(line[column.at[i]]) * column.weights[i]).sum()
    }

    pub fn sampler<'a>(&'a self, plane: usize, columns: &'a [Blend]) -> Sampler<'a> {
        Sampler { field: self, plane, columns, lines: Default::default() }
    }
}

#[inline(always)]
fn blend_rows(row: &Blend, lines: [f32; 4]) -> f32 {
    let sum = lines.iter().zip(row.weights).fold(0.0, |sum, (line, weight)| sum + weight * line);
    (sum / FULL).clamp(0.0, 1.0)
}

#[derive(Default)]
struct Line {
    y: Option<usize>,
    values: Vec<f32>,
}

pub struct Sampler<'a> {
    field: &'a Field,
    plane: usize,
    columns: &'a [Blend],
    lines: [Line; 4],
}

impl Sampler<'_> {
    pub fn row(&mut self, row: &Blend, mut each: impl FnMut(usize, f32)) {
        let slots = row.at.map(|y| y % self.lines.len());
        for (&y, slot) in row.at.iter().zip(slots) {
            let line = &mut self.lines[slot];
            if line.y != Some(y) {
                line.y = Some(y);
                line.values.clear();
                line.values.extend(self.columns.iter().map(|column| self.field.across(self.plane, y, column)));
            }
        }
        let [a, b, c, d] = slots.map(|slot| &self.lines[slot].values[..self.columns.len()]);
        for x in 0..self.columns.len() {
            each(x, blend_rows(row, [a[x], b[x], c[x], d[x]]));
        }
    }
}

#[derive(Clone)]
pub struct Moment(pub Vec<(Arc<Field>, f32)>);

impl Moment {
    pub fn at<const PLANES: usize>(&self, lon: f32, lat: f32) -> [f32; PLANES] {
        let mut sum = [0.0; PLANES];
        for (field, weight) in &self.0 {
            let (column, row) = (field.column(lon), field.row(lat));
            for (plane, sum) in sum.iter_mut().enumerate().take(field.planes.len()) {
                *sum += field.at(plane, &column, &row) * weight;
            }
        }
        sum
    }

    pub fn finest_step(&self) -> f32 {
        self.0.iter().map(|(field, _)| field.step).fold(f32::MAX, f32::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_blend_around_the_world() {
        let quarter_turns = 90.0;
        let field = Field {
            width: 4,
            height: 3,
            west: 0.0,
            north: 90.0,
            step: quarter_turns,
            planes: vec![vec![0, 0, 0, 0, 0, 100, 200, 100, 0, 0, 0, 0]],
        };
        let at = |lon, lat| field.at(0, &field.column(lon), &field.row(lat)) * FULL;
        assert!((at(90.0, 0.0) - 100.0).abs() < 0.01);
        assert!((at(-180.0, 0.0) - 200.0).abs() < 0.01);
        assert!((at(-90.0, 0.0) - 100.0).abs() < 0.01);
        assert!((at(-45.0, 0.0) - at(45.0, 0.0)).abs() < 0.01, "the last value meets the first");
        assert_eq!(at(10.0, 90.0), at(200.0, 90.0));
    }

    #[test]
    fn a_sampler_reads_what_single_places_read() {
        let values = (0..60 * 40).map(|i: usize| (i * i % 251) as u8).collect();
        let field = Field { width: 60, height: 40, west: -20.0, north: 50.0, step: 0.5, planes: vec![values] };
        let columns: Vec<_> = (0..90).map(|x| field.column(-22.0 + x as f32 * 0.37)).collect();
        let mut sampler = field.sampler(0, &columns);
        for lat in [51.0, 50.0, 49.9, 44.2, 49.3, 31.0, 30.2, 29.0] {
            let row = field.row(lat);
            sampler.row(&row, |x, value| assert_eq!(value, field.at(0, &columns[x], &row), "{x} {lat}"));
        }
    }
}
