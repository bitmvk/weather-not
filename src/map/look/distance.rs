use crate::map::bands::in_parallel_bands;

const FURTHER_THAN_ANY_MAP: f32 = 10_000.0;

pub struct DistanceInCells {
    down_every_column: Vec<f32>,
    rows: usize,
}

impl DistanceInCells {
    pub fn to_the_nearest(is_there: &[bool], [columns, rows]: [usize; 2]) -> DistanceInCells {
        let mut along_its_row = vec![0.0; columns * rows];
        in_parallel_bands(&mut along_its_row, columns, |first_row, band| {
            for (i, distances) in band.chunks_exact_mut(columns).enumerate() {
                let is_there = &is_there[(first_row + i) * columns..][..columns];
                let mut last = FURTHER_THAN_ANY_MAP;
                for (distance, is_there) in distances.iter_mut().zip(is_there) {
                    last = if *is_there { 0.0 } else { last + 1.0 };
                    *distance = last;
                }
                last = FURTHER_THAN_ANY_MAP;
                for distance in distances.iter_mut().rev() {
                    last = distance.min(last + 1.0);
                    *distance = last;
                }
            }
        });
        let mut down_every_column = vec![0.0; columns * rows];
        in_parallel_bands(&mut down_every_column, rows, |first_column, band| {
            let mut nearest = NearestDownAColumn::default();
            for (i, distances) in band.chunks_exact_mut(rows).enumerate() {
                let across = |y: usize| along_its_row[y * columns + first_column + i];
                nearest.measure(across, distances);
            }
        });
        DistanceInCells { down_every_column, rows }
    }

    pub fn at(&self, column: usize, row: usize) -> f32 {
        self.down_every_column[column * self.rows + row]
    }
}

#[derive(Default)]
struct NearestDownAColumn {
    squares: Vec<f32>,
    nearest_from_the_top: Vec<usize>,
    each_is_nearest_from: Vec<f32>,
}

impl NearestDownAColumn {
    fn measure(&mut self, across: impl Fn(usize) -> f32, distances: &mut [f32]) {
        self.squares.clear();
        self.squares.extend((0..distances.len()).map(|y| across(y).powi(2)));
        self.nearest_from_the_top.clear();
        self.each_is_nearest_from.clear();
        for y in 0..distances.len() {
            let mut from = f32::NEG_INFINITY;
            while let (Some(&above), Some(&above_from)) =
                (self.nearest_from_the_top.last(), self.each_is_nearest_from.last())
            {
                from = self.row_where_both_are_as_near(above, y);
                if from > above_from {
                    break;
                }
                self.nearest_from_the_top.pop();
                self.each_is_nearest_from.pop();
                from = f32::NEG_INFINITY;
            }
            self.nearest_from_the_top.push(y);
            self.each_is_nearest_from.push(from);
        }
        let mut which = 0;
        for (y, distance) in distances.iter_mut().enumerate() {
            while self.each_is_nearest_from.get(which + 1).is_some_and(|from| *from < y as f32) {
                which += 1;
            }
            let nearest = self.nearest_from_the_top[which];
            *distance = ((y as f32 - nearest as f32).powi(2) + self.squares[nearest]).sqrt();
        }
    }

    fn row_where_both_are_as_near(&self, above: usize, below: usize) -> f32 {
        let height = |y: usize| self.squares[y] + (y * y) as f32;
        (height(below) - height(above)) / (2 * (below - above)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cell_finds_the_nearest_one_whichever_way_it_lies() {
        let size = [37, 23];
        let there = [[3, 4], [30, 20], [18, 2], [18, 3]];
        let is_there: Vec<bool> = (0..size[0] * size[1]).map(|i| there.contains(&[i % size[0], i / size[0]])).collect();
        let distance = DistanceInCells::to_the_nearest(&is_there, size);
        for (x, y) in (0..size[0]).flat_map(|x| (0..size[1]).map(move |y| (x, y))) {
            let away = |[a, b]: &[usize; 2]| (x as f32 - *a as f32).hypot(y as f32 - *b as f32);
            let nearest = there.iter().map(away).fold(f32::MAX, f32::min);
            assert!((distance.at(x, y) - nearest).abs() < 1e-3, "{x} {y}: {} for {nearest}", distance.at(x, y));
        }
    }

    #[test]
    fn nothing_is_near_where_there_is_nothing() {
        assert!(DistanceInCells::to_the_nearest(&[false; 12], [4, 3]).at(2, 1) > 1000.0);
    }
}
