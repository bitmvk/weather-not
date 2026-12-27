use super::EarlierDrawing;
use super::Smooth;
use super::distance::DistanceInCells;
use crate::map::land::Land;
use crate::map::street::{StreetTile, Streets};
use crate::map::tiles::TileId;
use crate::map::world::Canvas;
use crate::units::ZeroToOne;

const PIXELS_BETWEEN_DISTANCES: usize = 2;

pub struct Terrain {
    pub size: [usize; 2],
    pub pixels_per_point: f32,
    pub origin: [i64; 2],
    pub land: Vec<u8>,
    pub borders: Vec<u8>,
    pub streets: Option<Streets>,
    pub earlier: Option<EarlierDrawing>,
}

impl Terrain {
    pub fn new(
        canvas: &Canvas,
        land: &Land,
        tiles: &[(TileId, &StreetTile)],
        earlier: Option<EarlierDrawing>,
    ) -> Terrain {
        let (land, borders) = (land.cover(), land.borders());
        let edges = canvas.edges();
        let pixels_around_the_world = canvas.view.zoom * f64::from(canvas.scale);
        let mut terrain = Terrain {
            size: canvas.pixels().map(|v| v as usize),
            pixels_per_point: canvas.scale,
            origin: [edges.left, edges.top].map(|v| (v * pixels_around_the_world).round() as i64),
            land,
            borders,
            streets: None,
            earlier,
        };
        if !tiles.is_empty() {
            terrain.streets = Some(Streets::on(canvas, tiles, &mut terrain.land, &mut terrain.borders));
        }
        terrain
    }

    pub fn is_close(&self) -> bool {
        self.streets.is_some()
    }

    pub fn pixel(&self, x: usize, y: usize) -> usize {
        y * self.size[0] + x
    }

    pub fn pixel_near(&self, x: f32, y: f32) -> usize {
        let [x, y] = [x, y].map(|v| v.max(0.0) as usize);
        self.pixel(x.min(self.size[0] - 1), y.min(self.size[1] - 1))
    }

    pub fn points_in_the_world(&self, x: f32, y: f32) -> [f32; 2] {
        const PIXELS_UNTIL_A_PATTERN_STARTS_AGAIN: i64 = 1 << 20;
        let in_the_world = |v: f32, origin: i64| {
            (origin.rem_euclid(PIXELS_UNTIL_A_PATTERN_STARTS_AGAIN) as f32 + v) / self.pixels_per_point
        };
        [in_the_world(x, self.origin[0]), in_the_world(y, self.origin[1])]
    }

    pub fn smooth(&self, pixels_apart: usize, value_at_points: impl Fn(f32, f32) -> f32 + Sync) -> Smooth {
        Smooth::over(self.size, pixels_apart, |x, y| {
            let [x, y] = self.points_in_the_world(x, y);
            value_at_points(x, y)
        })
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
            (to_the_last_cell_of_its_kind + cover - HALF) * points_across_a_cell
        })
    }

    pub fn mean(&self, mask: &[u8], corner: [i64; 2], size: [i64; 2]) -> ZeroToOne {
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
