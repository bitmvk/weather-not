use super::distance::DistanceInCells;
use super::{FURTHEST_A_LOOK_SEES_IN_POINTS, PixelsToALine, Smooth};
use crate::map::land::Land;
use crate::map::street::{StreetTile, Streets};
use crate::map::tiles::TileId;
use crate::map::world::Canvas;
use crate::units::ZeroToOne;
use std::ops::Range;
use tiny_skia::Path;

const PIXELS_BETWEEN_DISTANCES: usize = 2;

const FURTHEST_FROM_A_BORDER_IN_POINTS: f32 = 12.0;

pub struct Borders {
    pub recognised: PixelsToALine,
    pub disputed: PixelsToALine,
}

pub struct Terrain {
    pub size: [usize; 2],
    pub pixels_per_point: f32,
    pub land: Vec<u8>,
    pub borders: Borders,
    pub streets: Option<Streets>,
    pub shown: [Range<usize>; 2],
}

impl Terrain {
    pub fn new(canvas: &Canvas, land: &Land, tiles: &[(TileId, &StreetTile)], shown: [Range<usize>; 2]) -> Terrain {
        let size = canvas.pixels().map(|v| v as usize);
        let near = |path: Option<Path>| {
            let mut pixels = PixelsToALine::nowhere_near(size, FURTHEST_FROM_A_BORDER_IN_POINTS * canvas.scale);
            path.iter().for_each(|path| pixels.come_near(path));
            pixels
        };
        let mut terrain = Terrain {
            size,
            pixels_per_point: canvas.scale,
            land: land.cover(),
            borders: Borders { recognised: near(land.borders()), disputed: near(land.disputed_borders()) },
            streets: None,
            shown,
        };
        if !tiles.is_empty() {
            terrain.streets = Some(Streets::on(canvas, tiles, &mut terrain.land, &mut terrain.borders));
        }
        terrain
    }

    pub fn pixel(&self, x: usize, y: usize) -> usize {
        y * self.size[0] + x
    }

    pub fn points_inland(&self) -> Smooth {
        const HALF: f32 = 0.5;
        let cover = Smooth::over(self.size, PIXELS_BETWEEN_DISTANCES, |x, y| {
            let last_on_the_map = |i: usize| (self.size[i] - PIXELS_BETWEEN_DISTANCES) as i64;
            let corner = [(x as i64).min(last_on_the_map(0)), (y as i64).min(last_on_the_map(1))];
            self.mean(&self.land, corner, [PIXELS_BETWEEN_DISTANCES as i64; 2])
        });
        let is_land: Vec<bool> = cover.values().iter().map(|cover| *cover >= HALF).collect();
        let is_sea: Vec<bool> = is_land.iter().map(|is_land| !is_land).collect();
        let to_land = DistanceInCells::to_the_nearest(&is_land, cover.size());
        let to_the_sea = DistanceInCells::to_the_nearest(&is_sea, cover.size());
        let points_across_a_cell = PIXELS_BETWEEN_DISTANCES as f32 / self.pixels_per_point;
        cover.each(|column, row, cover| {
            let to_the_last_cell_of_its_kind =
                if cover >= HALF { to_the_sea.at(column, row) - 1.0 } else { 1.0 - to_land.at(column, row) };
            let points = (to_the_last_cell_of_its_kind + cover - HALF) * points_across_a_cell;
            points.clamp(-FURTHEST_A_LOOK_SEES_IN_POINTS, FURTHEST_A_LOOK_SEES_IN_POINTS)
        })
    }

    fn mean(&self, mask: &[u8], corner: [i64; 2], size: [i64; 2]) -> ZeroToOne {
        let inside = |i: usize| {
            corner[i].clamp(0, self.size[i] as i64) as usize
                ..(corner[i] + size[i]).clamp(0, self.size[i] as i64) as usize
        };
        let (across, down) = (inside(0), inside(1));
        let count = across.len() * down.len();
        if count == 0 {
            return 0.0;
        }
        let sum_of_a_row =
            |y: usize| -> u32 { mask[y * self.size[0]..][across.clone()].iter().map(|&cover| u32::from(cover)).sum() };
        down.map(sum_of_a_row).sum::<u32>() as f32 / count as f32 / f32::from(u8::MAX)
    }
}

pub fn part(mask: &[u8], pixel: usize) -> ZeroToOne {
    f32::from(mask[pixel]) / f32::from(u8::MAX)
}
