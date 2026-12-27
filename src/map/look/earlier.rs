use crate::map::ground::{Ground, OverTheWeather, Site};
use crate::map::tiles::TileId;
use crate::map::world::{Canvas, View};
use std::ops::Range;
use std::sync::Arc;

pub const PIXELS_BETWEEN_PLACES_A_DRAWING_CAN_START_AT: usize = 16;

const FURTHEST_A_LOOK_SEES_IN_POINTS: f32 = 64.0;

impl Canvas {
    pub fn starting_where_a_drawing_can_start(self) -> Canvas {
        let pixels_around_the_world = self.view.zoom * f64::from(self.scale);
        let apart = PIXELS_BETWEEN_PLACES_A_DRAWING_CAN_START_AT as f64;
        let center = std::array::from_fn(|i| {
            let half = f64::from(self.size[i] * self.scale) / 2.0;
            let start = self.view.center[i] * pixels_around_the_world - half;
            ((start / apart).round() * apart + half) / pixels_around_the_world
        });
        Canvas { view: View { center, ..self.view }, ..self }
    }

    fn whole_pixels_from(&self, other: &Canvas) -> Option<[i64; 2]> {
        const AS_GOOD_AS_WHOLE: f64 = 0.01;
        if (self.view.zoom, self.size, self.scale) != (other.view.zoom, other.size, other.scale) {
            return None;
        }
        let pixels_around_the_world = self.view.zoom * f64::from(self.scale);
        let moved: [f64; 2] =
            std::array::from_fn(|i| (self.view.center[i] - other.view.center[i]) * pixels_around_the_world);
        let apart = PIXELS_BETWEEN_PLACES_A_DRAWING_CAN_START_AT as i64;
        let is_whole = |v: &f64| (v - v.round()).abs() < AS_GOOD_AS_WHOLE && (v.round() as i64).rem_euclid(apart) == 0;
        moved.iter().all(is_whole).then(|| moved.map(|v| v.round() as i64))
    }
}

pub struct EarlierDrawing {
    ground: Arc<Ground>,
    moved: [i64; 2],
    still_good: [Range<usize>; 2],
}

pub struct RowStillGood<'a> {
    pub columns: Range<usize>,
    pub under_the_weather: &'a [[u8; 4]],
    pub over_the_weather: &'a [[u8; 4]],
}

impl EarlierDrawing {
    pub fn that_helps_with(site: &Site, ground: &Arc<Ground>) -> Option<EarlierDrawing> {
        let earlier = &ground.site;
        let is_of_the_same_kind = earlier.style == site.style
            && earlier.has_outlines == site.has_outlines
            && earlier.tiles.is_empty() == site.tiles.is_empty();
        let moved = site.canvas.whole_pixels_from(&earlier.canvas).filter(|_| is_of_the_same_kind)?;
        let margin = (FURTHEST_A_LOOK_SEES_IN_POINTS * site.canvas.scale) as i64;
        let still_good = std::array::from_fn(|i| {
            let size = i64::from(site.canvas.pixels()[i]);
            let start = if moved[i] > 0 { 0 } else { margin - moved[i] };
            let end = if moved[i] < 0 { size } else { size - margin - moved[i] };
            let is_still = moved[i] == 0;
            if is_still { 0..size as usize } else { start.clamp(0, size) as usize..end.clamp(0, size) as usize }
        });
        let earlier = EarlierDrawing { ground: ground.clone(), moved, still_good };
        (earlier.has_any() && earlier.shows_the_tiles_of(site)).then_some(earlier)
    }

    fn has_any(&self) -> bool {
        self.still_good.iter().all(|range| !range.is_empty())
    }

    fn shows_the_tiles_of(&self, site: &Site) -> bool {
        let shown = |tiles: &[TileId]| -> Vec<TileId> {
            tiles.iter().copied().filter(|tile| self.is_touched_by(tile, &site.canvas)).collect()
        };
        shown(&self.ground.site.tiles) == shown(&site.tiles)
    }

    fn is_touched_by(&self, tile: &TileId, canvas: &Canvas) -> bool {
        canvas.corner_pixels_of_copies(tile.square()).iter().any(|[from, to]| {
            (0..2).all(|i| to[i] >= self.still_good[i].start as f32 && from[i] <= self.still_good[i].end as f32)
        })
    }

    pub fn row(&self, y: usize) -> Option<RowStillGood<'_>> {
        let [columns, rows] = &self.still_good;
        let OverTheWeather::Drawn(over) = &self.ground.over_the_weather else { return None };
        if !rows.contains(&y) {
            return None;
        }
        let width = self.ground.site.canvas.pixels()[0] as i64;
        let start = (y as i64 + self.moved[1]) * width + columns.start as i64 + self.moved[0];
        let pixels = start as usize..start as usize + columns.len();
        Some(RowStillGood {
            columns: columns.clone(),
            under_the_weather: &self.ground.base[pixels.clone()],
            over_the_weather: &over[pixels],
        })
    }
}
