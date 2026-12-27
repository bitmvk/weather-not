use crate::map::Style;
use crate::map_choice::{DrawnLike, Surface};
use crate::ui::app::State;
use crate::ui::design::{self, Design};

pub const NAME_OF_THE_DARK_MAP: &str = "Dark";

pub fn name_of(surface: Surface, s: &State) -> &'static str {
    match surface {
        Surface::Drawing => {
            s.design_of_a_map_drawn_like(s.theme_of_the_map()).map_or(NAME_OF_THE_DARK_MAP, |design| design.name)
        }
        Surface::Street => "Map",
        Surface::Satellite => "Satellite",
    }
}

impl State {
    fn theme_of_the_map(&self) -> &DrawnLike {
        match &self.settings.map_drawn_like {
            DrawnLike::Always(id) if design::find(id).is_none() => &DrawnLike::TheDesign,
            chosen => chosen,
        }
    }

    pub fn map_style(&self) -> Style {
        self.style_of_a_map_on(self.settings.map_surface)
    }

    pub fn style_of_a_map_on(&self, surface: Surface) -> Style {
        match surface {
            Surface::Drawing => self.style_of_a_map_drawn_like(self.theme_of_the_map()),
            Surface::Street => Style::Street,
            Surface::Satellite => Style::Satellite,
        }
    }

    pub fn style_of_a_map_drawn_like(&self, like: &DrawnLike) -> Style {
        let design = self.design_of_a_map_drawn_like(like);
        design.map_or(Style::Night, |design| Style::Designed(design.map(self.appearance.is_dark)))
    }

    fn design_of_a_map_drawn_like(&self, like: &DrawnLike) -> Option<&'static Design> {
        match like {
            DrawnLike::TheDesign => Some(self.design()),
            DrawnLike::Dark => None,
            DrawnLike::Always(id) => Some(design::find(id).expect("a design of this version")),
        }
    }

    pub fn is_map_drawn_like(&self, like: &DrawnLike) -> bool {
        self.settings.map_surface == Surface::Drawing && self.theme_of_the_map() == like
    }

    pub fn draw_the_map_like(&mut self, like: DrawnLike) {
        self.settings.map_drawn_like = like;
        self.show_the_map_on(Surface::Drawing);
    }

    pub fn show_the_map_on(&mut self, surface: Surface) {
        self.settings.map_surface = surface;
        self.settings.save();
        self.retry_map();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::look::{EarlierDrawing, Look};
    use crate::map::street::StreetTile;
    use crate::map::world::{Canvas, Point, View, world};
    use crate::map::{Ground, Placed, Site, Source, Tile, TileId};
    use crate::ui::design::DESIGNS;
    use crate::ui::tests::for_each_at_the_same_time;
    use std::array::from_fn;
    use std::sync::Arc;

    fn looks() -> impl Iterator<Item = &'static Look> {
        DESIGNS.iter().flat_map(|design| design.map_by_day_and_by_night)
    }

    #[test]
    fn a_map_drawn_like_a_design_asks_for_streets_only_up_close() {
        for look in looks() {
            let asks =
                [360.0, 9_000.0, 60_000.0, 900_000.0].map(|zoom| Style::Designed(look).source_of_tiles(zoom).is_some());
            assert_eq!(asks, [false, false, true, true]);
        }
    }

    #[test]
    fn names_can_be_read_on_the_map_of_every_design() {
        for look in looks() {
            assert!(look.lettering.is_legible(), "{:?}", look.lettering);
        }
    }

    #[test]
    fn the_map_of_every_design_ends_at_the_poles() {
        let north_pole_in_the_middle = View { center: [0.5, 0.0], zoom: 360.0 };
        let canvas = Canvas { view: north_pole_in_the_middle, size: [360.0, 400.0], scale: 1.0 };
        for look in looks() {
            let site = Site { canvas, style: Style::Designed(look), tiles: Vec::new(), has_outlines: true };
            let picture = Ground::new(site, &[]).paint(None, None);
            let (rows, _) = picture.as_chunks::<{ 360 * 4 }>();
            let (past_the_pole, world) = (&rows[..198], &rows[202..]);
            let space = past_the_pole[0];
            assert!(past_the_pole.iter().all(|row| *row == space), "something is drawn past the pole: {look:?}");
            assert!(world.iter().any(|row| *row != space), "there is no world: {look:?}");
        }
    }

    fn one_tile_of_streets() -> ([Placed; 1], Point, f64) {
        const DEPTH: u8 = 14;
        let tile = StreetTile::sample_with_water_in_the_east_and_a_road_down_the_west();
        let tiles_around_the_world = f64::from(1_u32 << DEPTH);
        let id = TileId { source: Source::Streets, depth: DEPTH, x: 8_000, y: 5_000 };
        let middle_of_the_tile = [8_000.5, 5_000.5].map(|at| at / tiles_around_the_world);
        ([(id, Arc::new(Tile::Street(tile)))], middle_of_the_tile, 400.0 * tiles_around_the_world)
    }

    #[test]
    fn every_design_shows_water_and_roads_up_close() {
        let (tiles, center, zoom) = one_tile_of_streets();
        let tile_fills_the_picture = View { center, zoom };
        let canvas = Canvas { view: tile_fills_the_picture, size: [400.0; 2], scale: 1.0 };
        for look in looks() {
            let site = Site { canvas, style: Style::Designed(look), tiles: vec![tiles[0].0], has_outlines: true };
            let picture = Ground::new(site, &tiles).paint(None, None);
            let (pixels, _) = picture.as_chunks::<4>();
            let mean_color = |from: usize| -> [f32; 3] {
                const SIDE: usize = 40;
                let square = (180..180 + SIDE).flat_map(|y| (from..from + SIDE).map(move |x| pixels[y * 400 + x]));
                let sums = square.fold([0.0; 3], |sums, pixel| from_fn(|i| sums[i] + f32::from(pixel[i])));
                sums.map(|sum: f32| sum / (SIDE * SIDE) as f32)
            };
            let differ = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max) > 1.0;
            let [land, road, water] = [20, 80, 280].map(mean_color);
            assert!(differ(land, water), "no water: {land:?} {water:?} {look:?}");
            assert!(differ(land, road), "no road: {land:?} {road:?} {look:?}");
        }
    }

    const WAYS_TO_MOVE_THE_MAP_IN_POINTS: [[f64; 2]; 3] = [[45.0, 0.0], [-45.0, 70.0], [30.0, -61.0]];

    fn site_of_scotland(style: Style, [right, down]: [f64; 2]) -> Site {
        let zoom = 9000.0;
        let [x, y] = world(-4.25, 56.4);
        let view = View { center: [x + right / zoom, y + down / zoom], zoom };
        let canvas = Canvas { view, size: [320.0, 360.0], scale: 2.0 }.starting_where_a_drawing_can_start();
        Site { canvas, style, tiles: Vec::new(), has_outlines: true }
    }

    fn assert_that_help_does_not_show(look: &Look, earlier: Site, site: Site, tiles: &[Placed]) {
        const POINTS_FROM_AN_EDGE_WHERE_LESS_IS_KNOWN: f32 = 64.0;
        const BARELY_SEEN: u8 = 3;
        let earlier = Arc::new(Ground::new(earlier, tiles));
        assert!(EarlierDrawing::that_helps_with(&site, &earlier).is_some(), "it is drawn anew: {look:?}");
        let [width, height] = site.canvas.pixels().map(|v| v as usize);
        let edge = (POINTS_FROM_AN_EDGE_WHERE_LESS_IS_KNOWN * site.canvas.scale) as usize;
        let anew = Ground::new(site.clone(), tiles).paint(None, None);
        let helped = Ground::helped_by(&earlier, site, tiles).paint(None, None);
        let is_inside = |i: usize| {
            (edge..width - edge).contains(&(i / 4 % width)) && (edge..height - edge).contains(&(i / 4 / width))
        };
        let differs = |&i: &usize| is_inside(i) && anew[i].abs_diff(helped[i]) > BARELY_SEEN;
        assert_eq!((0..anew.len()).filter(differs).count(), 0, "{look:?}");
    }

    #[test]
    fn a_map_helped_by_an_earlier_one_looks_like_a_map_drawn_anew() {
        for_each_at_the_same_time(&looks().collect::<Vec<_>>(), |look| {
            let site = |moved| site_of_scotland(Style::Designed(look), moved);
            for moved in WAYS_TO_MOVE_THE_MAP_IN_POINTS {
                assert_that_help_does_not_show(look, site([0.0; 2]), site(moved), &[]);
            }
        });
    }

    #[test]
    fn a_map_of_streets_helped_by_an_earlier_one_looks_like_a_map_drawn_anew() {
        let (tiles, middle, zoom) = one_tile_of_streets();
        let ids: Vec<TileId> = tiles.iter().map(|(id, _)| *id).collect();
        for_each_at_the_same_time(&looks().collect::<Vec<_>>(), |look| {
            let site = |[right, down]: [f64; 2]| {
                let view = View { center: [middle[0] + right / zoom, middle[1] + down / zoom], zoom };
                let canvas = Canvas { view, size: [320.0, 360.0], scale: 2.0 }.starting_where_a_drawing_can_start();
                Site { canvas, style: Style::Designed(look), tiles: ids.clone(), has_outlines: true }
            };
            for moved in WAYS_TO_MOVE_THE_MAP_IN_POINTS {
                assert_that_help_does_not_show(look, site([0.0; 2]), site(moved), &tiles);
            }
        });
    }

    #[test]
    fn only_a_drawing_of_the_same_zoom_look_and_tiles_that_is_still_in_sight_helps() {
        let [one, other] = [0, 1].map(|i| Style::Designed(DESIGNS[i].map_by_day_and_by_night[0]));
        let near = site_of_scotland(one, [45.0, 0.0]);
        let mut closer = near.clone();
        closer.canvas.view.zoom *= 1.5;
        let (new_tiles, ..) = one_tile_of_streets();
        let with_streets = Site { tiles: new_tiles.iter().map(|(id, _)| *id).collect(), ..near.clone() };
        let earlier = Arc::new(Ground::new(site_of_scotland(one, [0.0; 2]), &[]));
        let helps = |site: &Site| EarlierDrawing::that_helps_with(site, &earlier).is_some();
        assert!(helps(&near));
        for site in [closer, with_streets, site_of_scotland(other, [45.0, 0.0]), site_of_scotland(one, [400.0, 0.0])] {
            assert!(!helps(&site), "{site:?}");
        }
    }

    #[test]
    fn a_tile_that_has_come_in_since_is_drawn() {
        let style = Style::Designed(DESIGNS[0].map_by_day_and_by_night[0]);
        let tile_of_the_whole_world = |source| {
            let id = TileId { source, depth: 0, x: 0, y: 0 };
            [(id, Arc::new(Tile::Street(StreetTile::read(&[]))))]
        };
        let site = |tiles: &[Placed], moved| Site {
            tiles: tiles.iter().map(|(id, _)| *id).collect(),
            ..site_of_scotland(style, moved)
        };
        let [before, since] = [Source::Streets, Source::Photos].map(tile_of_the_whole_world);
        let earlier = Arc::new(Ground::new(site(&before, [0.0; 2]), &before));
        assert!(EarlierDrawing::that_helps_with(&site(&before, [45.0, 0.0]), &earlier).is_some());
        assert!(EarlierDrawing::that_helps_with(&site(&since, [45.0, 0.0]), &earlier).is_none());
    }
}
