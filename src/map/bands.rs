use std::cell::Cell;

thread_local! {
    static IS_ONE_OF_MANY: Cell<bool> = const { Cell::new(false) };
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get().min(4))
}

pub fn in_parallel_bands<T: Send>(cells: &mut [T], width: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let rows = cells.len() / width;
    let have_other_threads_their_own_work = IS_ONE_OF_MANY.get();
    if have_other_threads_their_own_work && rows > 0 {
        return work(0, cells);
    }
    let rows_each = rows.div_ceil(threads()).max(1);
    std::thread::scope(|scope| {
        for (i, band) in cells.chunks_mut(rows_each * width).enumerate() {
            let work = &work;
            scope.spawn(move || work(i * rows_each, band));
        }
    });
}

pub fn each_in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if let [only] = items {
        return vec![work(only)];
    }
    let threads = threads();
    let every_so_many = |first: usize| {
        let work = &work;
        move || {
            IS_ONE_OF_MANY.set(true);
            items.iter().skip(first).step_by(threads).map(work).collect::<Vec<R>>()
        }
    };
    let mut done: Vec<_> = std::thread::scope(|scope| {
        let lanes: Vec<_> = (0..threads).map(|first| scope.spawn(every_so_many(first))).collect();
        lanes.into_iter().map(|lane| lane.join().expect("the work does not panic").into_iter()).collect()
    });
    (0..items.len()).map(|i| done[i % threads].next().expect("every item is worked on")).collect()
}

pub fn filled_in_parallel<T: Send + Clone>(
    empty: T,
    [width, height]: [usize; 2],
    value: impl Fn(usize, usize) -> T + Sync,
) -> Vec<T> {
    let mut cells = vec![empty; width * height];
    in_parallel_bands(&mut cells, width, |first_row, band| {
        for (i, row) in band.chunks_exact_mut(width).enumerate() {
            row.iter_mut().enumerate().for_each(|(x, cell)| *cell = value(x, first_row + i));
        }
    });
    cells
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

    #[test]
    fn every_cell_knows_its_place() {
        assert_eq!(filled_in_parallel((0, 0), [2, 3], |x, y| (x, y)), [(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)]);
    }

    #[test]
    fn every_item_keeps_its_place_though_each_works_in_bands_of_its_own() {
        for count in [0, 1, 3, 4, 11] {
            let items: Vec<usize> = (0..count).collect();
            let sums =
                each_in_parallel(&items, |&item| filled_in_parallel(0, [2, 5], |_, _| item).iter().sum::<usize>());
            assert_eq!(sums, items.iter().map(|item| item * 10).collect::<Vec<_>>());
        }
    }
}
