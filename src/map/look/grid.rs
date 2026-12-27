use super::Terrain;
use crate::map::bands::filled_in_parallel;

pub struct Grid {
    cell: [i64; 2],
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
        Grid { cell, origin: terrain.origin, first, count }
    }

    pub fn count(&self) -> [usize; 2] {
        self.count
    }

    pub fn cell(&self, column: usize, row: usize) -> Cell {
        let in_the_world = [self.first[0] + column as i64, self.first[1] + row as i64];
        let corner = std::array::from_fn(|i| in_the_world[i] * self.cell[i] - self.origin[i]);
        Cell { index: row * self.count[0] + column, in_the_world, corner }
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
