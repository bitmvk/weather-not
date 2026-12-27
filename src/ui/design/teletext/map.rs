use super::{BLACK, BLUE, CYAN, GREEN, YELLOW};
use crate::map::look::{Cell, Drawing, Edge, Grid, Lettering, Look, Paint, StandsOut, Terrain};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE};

pub static LOOK: Look = Look {
    is_light: false,
    land: BLACK,
    water: BLACK,
    space_past_the_poles: BLACK,
    lettering: Lettering {
        ink: WHITE,
        around: BLACK,
        font: family::TELETEXT_NARROW,
        times_the_size: 1.12,
        heaviest: 400.0,
        stands_out: StandsOut::OnAPlate { edge: Edge::None, corner: 0.0, padding: 2.0, is_lifted: false },
    },
    draw,
};

const BLOCK: [i64; 2] = [9, 10];

#[derive(Clone, Copy)]
struct Block {
    ground: Rgb,
    ink: Rgb,
    strength: f32,
    pixels_around_it: i64,
}

impl Block {
    const EMPTY: Block = Block { ground: BLACK, ink: BLACK, strength: 0.0, pixels_around_it: 0 };

    const fn full(ink: Rgb) -> Block {
        Block { ink, strength: 1.0, pixels_around_it: 1, ..Block::EMPTY }
    }

    const fn smaller(ink: Rgb) -> Block {
        Block { pixels_around_it: 2, ..Block::full(ink) }
    }

    const fn point(ink: Rgb) -> Block {
        Block { pixels_around_it: 3, ..Block::full(ink) }
    }

    const fn flooded(ground: Rgb) -> Block {
        Block { ground, ..Block::EMPTY }
    }
}

fn draw(terrain: &Terrain) -> Drawing {
    let grid = Grid::of(terrain, BLOCK);
    let has = |mask: &[u8], cell: Cell, least: f32| terrain.mean(mask, cell.corner, BLOCK) > least;
    let is_land = grid.fill(false, |cell| has(&terrain.land, cell, 0.5));
    let [across, down] = grid.count();
    let is_at_a_coast = |cell: Cell| {
        let (column, row) = (cell.index % across, cell.index / across);
        let beside = [
            row * across + column.saturating_sub(1),
            row * across + (column + 1).min(across - 1),
            row.saturating_sub(1) * across + column,
            (row + 1).min(down - 1) * across + column,
        ];
        beside.into_iter().any(|other| is_land[other] != is_land[cell.index])
    };
    let blocks = grid.fill(Block::EMPTY, |cell| match (&terrain.streets, is_land[cell.index]) {
        (None, false) => Block::EMPTY,
        (None, true) if is_at_a_coast(cell) => Block::full(GREEN),
        (None, true) if has(&terrain.borders, cell, 0.07) => Block::smaller(WHITE),
        (None, true) => Block { strength: 0.75, ..Block::point(GREEN) },
        (Some(_), false) => Block::flooded(BLUE),
        (Some(streets), true) if has(&streets.motorway, cell, 0.2) => Block::full(YELLOW),
        (Some(streets), true) if has(&streets.main, cell, 0.2) => Block::smaller(WHITE),
        (Some(streets), true) if has(&streets.side, cell, 0.22) => Block::point(CYAN),
        (Some(streets), true) if has(&streets.green, cell, 0.5) => Block::point(GREEN),
        (Some(_), true) => Block::EMPTY,
    });
    Drawing::pixel_by_pixel(terrain, |x, y| {
        let (index, inside) = grid.cell_under(x, y);
        let Block { ground, ink, strength, pixels_around_it } = blocks[index];
        let is_inked = (0..2).all(|i| (pixels_around_it..BLOCK[i] - pixels_around_it).contains(&inside[i]));
        (ground, if is_inked { Paint { color: ink, cover: strength } } else { Paint::NONE })
    })
}
