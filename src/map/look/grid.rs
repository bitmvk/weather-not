use super::Terrain;
use crate::map::bands::filled_in_parallel;

pub struct Grid {
    cell: [i64; 2],
    size_of_the_picture: [usize; 2],
    origin: [i64; 2],
    first: [i64; 2],
    count: [usize; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub index: usize,
    pub in_the_world: [i64; 2],
    pub corner: [i64; 2],
}

impl Grid {
    pub fn of(terrain: &Terrain, cell: [i64; 2]) -> Grid {
        let first = std::array::from_fn(|i| terrain.origin[i].div_euclid(cell[i]));
        let count = std::array::from_fn(|i| terrain.size[i] / cell[i] as usize + 2);
        Grid { cell, size_of_the_picture: terrain.size, origin: terrain.origin, first, count }
    }

    pub fn count(&self) -> [usize; 2] {
        self.count
    }

    pub fn cell(&self, column: usize, row: usize) -> Cell {
        let in_the_world = [self.first[0] + column as i64, self.first[1] + row as i64];
        let corner = std::array::from_fn(|i| in_the_world[i] * self.cell[i] - self.origin[i]);
        Cell { index: row * self.count[0] + column, in_the_world, corner }
    }

    pub fn beside(&self, cell: Cell) -> impl Iterator<Item = Cell> {
        const NEIGHBOURS: [[isize; 2]; 4] = [[-1, 0], [1, 0], [0, -1], [0, 1]];
        let (column, row) = (cell.index % self.count[0], cell.index / self.count[0]);
        let inside = NEIGHBOURS.into_iter().filter_map(move |[across, down]| {
            Some(self.cell(column.checked_add_signed(across)?, row.checked_add_signed(down)?))
        });
        inside.filter(|cell| self.shows_on_the_picture(cell))
    }

    fn shows_on_the_picture(&self, cell: &Cell) -> bool {
        (0..2).all(|i| cell.corner[i] + self.cell[i] > 0 && cell.corner[i] < self.size_of_the_picture[i] as i64)
    }

    pub fn fill<T: Send + Clone>(&self, empty: T, value: impl Fn(Cell) -> T + Sync) -> Vec<T> {
        filled_in_parallel(empty, self.count, |column, row| value(self.cell(column, row)))
    }

    pub fn cell_under(&self, x: usize, y: usize) -> (usize, [i64; 2]) {
        let in_the_world = [x as i64 + self.origin[0], y as i64 + self.origin[1]];
        let [column, row] =
            std::array::from_fn(|i| (in_the_world[i].div_euclid(self.cell[i]) - self.first[i]) as usize);
        let inside = std::array::from_fn(|i| in_the_world[i].rem_euclid(self.cell[i]));
        (row * self.count[0] + column, inside)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_cell_has_a_neighbour_past_the_edge_of_the_picture() {
        let terrain = Terrain {
            size: [40, 30],
            pixels_per_point: 1.0,
            origin: [0, 0],
            land: Vec::new(),
            borders: Vec::new(),
            streets: None,
            shown: [0..40, 0..30],
        };
        let grid = Grid::of(&terrain, [10, 10]);
        let beside = |column: usize, row: usize| {
            grid.beside(grid.cell(column, row)).map(|cell| cell.in_the_world).collect::<Vec<_>>()
        };
        assert_eq!(beside(1, 1), [[0, 1], [2, 1], [1, 0], [1, 2]]);
        assert_eq!(beside(0, 0), [[1, 0], [0, 1]]);
        assert_eq!(beside(3, 2), [[2, 2], [3, 1]]);
    }
}
