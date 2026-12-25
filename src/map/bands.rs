const MOST_THREADS: usize = 4;

pub fn in_parallel_bands<T: Send>(cells: &mut [T], width: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(MOST_THREADS));
    let rows_each = (cells.len() / width).div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (i, band) in cells.chunks_mut(rows_each * width).enumerate() {
            let work = &work;
            scope.spawn(move || work(i * rows_each, band));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_worked_on_once() {
        for height in [0, 1, 3, 9, 10] {
            let mut cells = vec![0; 5 * height];
            in_parallel_bands(&mut cells, 5, |first_row, band| {
                for (i, row) in band.as_chunks_mut::<5>().0.iter_mut().enumerate() {
                    row.iter_mut().for_each(|cell| *cell += first_row + i + 1);
                }
            });
            let rows: Vec<usize> = cells.as_chunks::<5>().0.iter().map(|row| row[4]).collect();
            assert_eq!(rows, (1..=height).collect::<Vec<_>>());
        }
    }
}
