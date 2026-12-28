#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    least: usize,
    gap_before: usize,
    takes_the_room_left: bool,
}

impl Cell {
    pub const fn of(least: usize) -> Cell {
        Cell { least, gap_before: 0, takes_the_room_left: false }
    }

    pub const fn after_a_gap(self, gap_before: usize) -> Cell {
        Cell { gap_before, ..self }
    }

    pub const fn taking_the_room_left(self) -> Cell {
        Cell { takes_the_room_left: true, ..self }
    }
}

fn least_of_a_line<K>(line: &[(K, Cell)]) -> usize {
    let gaps_between: usize = line.iter().skip(1).map(|(_, cell)| cell.gap_before).sum();
    line.iter().map(|(_, cell)| cell.least).sum::<usize>() + gaps_between
}

pub fn fit<K>(line: &[(K, Cell)], wide: usize) -> bool {
    least_of_a_line(line) <= wide
}

pub fn side_by_side<K: Copy>(line: &[(K, Cell)], [first, end]: [usize; 2]) -> Vec<(K, [usize; 2])> {
    let room_left = end.saturating_sub(first).saturating_sub(least_of_a_line(line));
    let taker = line.iter().position(|(_, cell)| cell.takes_the_room_left).or(line.len().checked_sub(1));
    let mut from = first;
    let place = |(i, &(what, cell)): (usize, &(K, Cell))| {
        let start = if i == 0 { from } else { from + cell.gap_before };
        from = start + cell.least + if Some(i) == taker { room_left } else { 0 };
        (what, [start, from])
    };
    line.iter().enumerate().map(place).collect()
}

pub fn across<K: PartialEq>(placed: &[(K, [usize; 2])], what: K) -> Option<[usize; 2]> {
    placed.iter().find(|(placed, _)| *placed == what).map(|&(_, across)| across)
}

pub fn longest_start_that_fits<K>(line: &[(K, Cell)], wide: usize) -> &[(K, Cell)] {
    let count = (0..=line.len()).take_while(|&count| fit(&line[..count], wide)).last().unwrap_or(0);
    &line[..count]
}

pub struct Fitted<K> {
    pub shown: Vec<(K, Cell)>,
    pub left_out: Vec<K>,
}

pub fn most_by_rank<K: Copy, R: Ord>(
    line: &[(K, Cell)],
    rank: impl Fn(K) -> R,
    wide: usize,
    at_least: usize,
) -> Fitted<K> {
    let mut by_rank: Vec<usize> = (0..line.len()).collect();
    by_rank.sort_by_key(|&i| rank(line[i].0));
    let first = |count: usize| {
        let mut first = by_rank[..count].to_vec();
        first.sort_unstable();
        first.into_iter().map(|i| line[i]).collect::<Vec<_>>()
    };
    let fits = |count: &usize| fit(&first(*count), wide);
    let count = (0..=line.len()).take_while(fits).last().unwrap_or(0).max(at_least.min(line.len()));
    Fitted { shown: first(count), left_out: by_rank[count..].iter().map(|&i| line[i].0).collect() }
}

pub fn lines<K: Copy>(line: &[(K, Cell)], wide: usize, most_on_a_line: usize) -> Vec<Vec<K>> {
    let mut lines: Vec<std::ops::Range<usize>> = Vec::new();
    for i in 0..line.len() {
        match lines.last_mut() {
            Some(on_it) if on_it.len() < most_on_a_line && fit(&line[on_it.start..=i], wide) => on_it.end = i + 1,
            _ => lines.push(i..i + 1),
        }
    }
    lines.into_iter().map(|on_it| line[on_it].iter().map(|&(what, _)| what).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(cells: &[Cell]) -> Vec<(char, Cell)> {
        ('a'..).zip(cells.iter().copied()).collect()
    }

    #[test]
    fn the_room_left_goes_to_the_cell_that_takes_it() {
        let line = named(&[Cell::of(3), Cell::of(2).after_a_gap(1).taking_the_room_left(), Cell::of(2).after_a_gap(1)]);
        assert_eq!(side_by_side(&line, [2, 14]), [('a', [2, 5]), ('b', [6, 11]), ('c', [12, 14])]);
    }

    #[test]
    fn without_a_cell_that_takes_the_room_left_the_last_reaches_the_end() {
        let line = named(&[Cell::of(3), Cell::of(2).after_a_gap(2)]);
        assert_eq!(side_by_side(&line, [0, 10]), [('a', [0, 3]), ('b', [5, 10])]);
    }

    #[test]
    fn cells_that_do_not_fit_stand_at_their_least_past_the_end() {
        let line = named(&[Cell::of(3), Cell::of(4).after_a_gap(1).taking_the_room_left()]);
        assert!(!fit(&line, 6));
        assert_eq!(side_by_side(&line, [0, 6]), [('a', [0, 3]), ('b', [4, 8])]);
    }

    #[test]
    fn the_first_cells_by_rank_that_fit_are_shown_in_their_order() {
        let line =
            named(&[Cell::of(3), Cell::of(5).after_a_gap(1), Cell::of(2).after_a_gap(1), Cell::of(2).after_a_gap(1)]);
        let rank = |what| ['a', 'c', 'd', 'b'].iter().position(|&first| first == what);
        let fitted = most_by_rank(&line, rank, 9, 0);
        let shown: Vec<char> = fitted.shown.iter().map(|&(what, _)| what).collect();
        assert_eq!((shown, fitted.left_out), (vec!['a', 'c', 'd'], vec!['b']));
        assert_eq!(most_by_rank(&line, rank, 2, 2).shown, [line[0], line[2]]);
    }

    #[test]
    fn the_longest_start_of_a_line_leaves_out_all_after_the_first_that_does_not_fit() {
        let line = named(&[3, 9, 1].map(|least| Cell::of(least).after_a_gap(1)));
        assert_eq!([2, 3, 12, 13, 15].map(|wide| longest_start_that_fits(&line, wide).len()), [0, 1, 1, 2, 3]);
    }

    #[test]
    fn cells_go_on_as_few_lines_as_hold_them() {
        let line = named(&[3, 4, 2, 6, 1].map(|least| Cell::of(least).after_a_gap(2)));
        let in_pairs = [vec!['a', 'b'], vec!['c'], vec!['d', 'e']];
        assert_eq!(lines(&line, 9, 2), in_pairs);
        assert_eq!(lines(&line, 9, usize::MAX), in_pairs);
        assert_eq!(lines(&line, 13, usize::MAX), [vec!['a', 'b', 'c'], vec!['d', 'e']]);
    }
}
