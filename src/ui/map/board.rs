use super::camera::Camera;
use crate::map::world::{Canvas, EVERY_COPY_IN_REACH, Edges, View};
use crate::map::{Ground, PaintedGround, Site, Style};
use rune::{Live, Pixels};
use std::collections::BTreeSet;
use std::sync::Arc;

const SIDE_IN_POINTS: f32 = 128.0;
const POINTS_THAT_LIE_UNDER_THE_NEXT_SQUARE: f32 = 1.0;
const ZOOMS_UNTIL_ALL_IS_TWICE_AS_LARGE: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Sketch,
    Full,
}

impl Detail {
    pub fn pixels_to_a_point(self) -> f32 {
        match self {
            Detail::Sketch => 1.0,
            Detail::Full => 2.0,
        }
    }
}

pub fn nearest_zoom_that_is_drawn(zoom: f64) -> f64 {
    let zooms_from_home = (zoom / Camera::HOME_ZOOM).log2() * ZOOMS_UNTIL_ALL_IS_TWICE_AS_LARGE;
    Camera::HOME_ZOOM * (zooms_from_home.round() / ZOOMS_UNTIL_ALL_IS_TWICE_AS_LARGE).exp2()
}

pub fn zoom_that_is_drawn_beneath(zoom: f64) -> Option<f64> {
    const TIMES_LARGER_THAN_WHAT_LIES_BENEATH: f64 = 4.0;
    const FURTHEST: f64 = Camera::HOME_ZOOM / 8.0;
    const LEAST_TIMES_LARGER: f64 = 1.5;
    let doublings_from_home = (zoom / TIMES_LARGER_THAN_WHAT_LIES_BENEATH / Camera::HOME_ZOOM).log2().round();
    let beneath = (Camera::HOME_ZOOM * doublings_from_home.exp2()).max(FURTHEST);
    (zoom >= beneath * LEAST_TIMES_LARGER).then_some(beneath)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    zoom: f64,
    column: i64,
    row: i64,
}

impl Spot {
    pub fn covering(view: View, size: [f32; 2]) -> Vec<Spot> {
        let zoom = nearest_zoom_that_is_drawn(view.zoom);
        let Edges { left, top, right, bottom } = Canvas { view, size, scale: 1.0 }.edges();
        let spots = |from: f64, to: f64| {
            let spot = |edge: f64| edge * zoom / f64::from(SIDE_IN_POINTS);
            spot(from).floor() as i64..spot(to).ceil() as i64
        };
        let turns_in_view = left.floor() as i64..=right.floor() as i64;
        let columns: BTreeSet<i64> = turns_in_view
            .map(|turn| [left, right].map(|edge| (edge - turn as f64).clamp(0.0, 1.0)))
            .flat_map(|[from, to]| spots(from, to))
            .collect();
        let rows = spots(top.max(0.0), bottom.min(1.0));
        rows.flat_map(|row| columns.iter().map(move |&column| Spot { zoom, column, row })).collect()
    }

    pub fn view(self) -> View {
        let middle = |i: i64| (i as f64 + 0.5) * f64::from(SIDE_IN_POINTS) / self.zoom;
        View { center: [self.column, self.row].map(middle), zoom: self.zoom }
    }

    pub fn canvas(self, detail: Detail) -> Canvas {
        let side = SIDE_IN_POINTS + 2.0 * POINTS_THAT_LIE_UNDER_THE_NEXT_SQUARE;
        Canvas { view: self.view(), size: [side; 2], scale: detail.pixels_to_a_point() }
    }

    pub fn points_from(self, view: View) -> f64 {
        let nearest = self.view().copy_nearest_to(view.center[0]);
        let [x, y] = std::array::from_fn(|i| (nearest.center[i] - view.center[i]) * self.zoom);
        x.hypot(y)
    }

    fn beside(self, column: i64, row: i64) -> Spot {
        Spot { column: self.column + column, row: self.row + row, ..self }
    }
}

pub fn patch_around_the_first(spots: &[Spot], most: usize) -> Vec<Spot> {
    let Some(&first) = spots.first() else { return Vec::new() };
    let (mut across, mut down) = (0..=0, 0..=0);
    let patch = |across: &std::ops::RangeInclusive<i64>, down: &std::ops::RangeInclusive<i64>| {
        let columns = |row: i64| across.clone().map(move |column| first.beside(column, row));
        down.clone().flat_map(columns).collect::<Vec<_>>()
    };
    loop {
        let wider =
            [(*across.start() - 1..=*across.end(), down.clone()), (*across.start()..=*across.end() + 1, down.clone())];
        let taller =
            [(across.clone(), *down.start() - 1..=*down.end()), (across.clone(), *down.start()..=*down.end() + 1)];
        let is_wide = across.clone().count() > down.clone().count();
        let ways_to_grow = if is_wide { [taller, wider] } else { [wider, taller] };
        let next = ways_to_grow.into_iter().flatten().find(|(across, down)| {
            let larger = patch(across, down);
            larger.len() <= most && larger.iter().all(|spot| spots.contains(spot))
        });
        match next {
            Some(larger) => (across, down) = larger,
            None => return patch(&across, &down),
        }
    }
}

const SECONDS_TO_APPEAR: f32 = 0.25;
const ALL_THERE: f32 = 1.0;

#[derive(Clone, Default)]
pub struct Prints {
    pub ground: Pixels,
    pub streets: Option<Pixels>,
}

impl Prints {
    fn put_on(&mut self, [width, height]: [u32; 2], PaintedGround { ground, streets }: PaintedGround) {
        self.ground.set(width, height, ground);
        self.streets = streets.map(|streets| {
            let pixels = self.streets.take().unwrap_or_default();
            pixels.set(width, height, streets);
            pixels
        });
    }
}

pub struct Square {
    pub site: Site,
    pub ground: Option<Arc<Ground>>,
    pub pieces: usize,
    pub prints: Prints,
    pub prints_from_before: Option<Prints>,
    pub opacity: Live<f32>,
    pub shows_other_weather: bool,
}

impl Square {
    pub fn copies_within(&self, reach: &Edges) -> Vec<(f64, Edges)> {
        let square = self.site.canvas.edges();
        let copies = EVERY_COPY_IN_REACH.map(|turn| (turn, square.turned_around_the_world(turn)));
        copies.into_iter().filter(|(_, copy)| copy.overlaps(reach)).collect()
    }

    fn is_all_there(&self) -> bool {
        self.opacity.get() >= ALL_THERE
    }

    fn hides_what_lies_beneath(&self) -> bool {
        self.is_all_there() || self.prints_from_before.is_some()
    }

    fn waits_for_its_tiles(&self) -> bool {
        let Site { canvas, style, tiles, .. } = &self.site;
        tiles.is_empty() && style.source_of_tiles(canvas.view.zoom).is_some()
    }
}

pub struct Painted {
    pub ground: Arc<Ground>,
    pub pieces: usize,
    pub picture: PaintedGround,
}

#[derive(Default)]
pub struct Board {
    squares: Vec<Square>,
    has_been_seen: bool,
}

impl Board {
    pub fn find(&self, view: View) -> Option<&Square> {
        self.squares.iter().find(|square| square.site.canvas.view == view)
    }

    pub fn from_the_lowest(&self, zoom: f64) -> impl Iterator<Item = &Square> {
        let mut squares: Vec<&Square> = self.squares.iter().filter(|square| !square.shows_other_weather).collect();
        let further = |square: &Square| (square.site.canvas.view.zoom / zoom).ln().abs();
        squares.sort_by(|a, b| {
            let blank_ones_first = b.waits_for_its_tiles().cmp(&a.waits_for_its_tiles());
            blank_ones_first.then(further(b).total_cmp(&further(a)))
        });
        squares.into_iter()
    }

    pub fn put_up(&mut self, painted: Vec<Painted>, style: Style, is_other_weather: bool) {
        let mut others = std::mem::take(&mut self.squares);
        others.retain(|square| square.site.style == style);
        self.has_been_seen &= !others.is_empty();
        for Painted { ground, pieces, picture } in painted {
            let site = ground.site.clone();
            let size = site.canvas.pixels();
            let before = others.iter().position(|square| square.site.canvas.view == site.canvas.view);
            let before = before.map(|i| others.swap_remove(i));
            let mut square = match before {
                Some(before) if before.ground.as_ref().is_some_and(|before| Arc::ptr_eq(before, &ground)) => before,
                before => Square {
                    site,
                    ground: None,
                    pieces,
                    prints: Prints::default(),
                    prints_from_before: before.map(|before| before.prints),
                    opacity: Live::new(if self.has_been_seen { 0.0 } else { ALL_THERE }),
                    shows_other_weather: false,
                },
            };
            square.prints.put_on(size, picture);
            (square.ground, square.pieces, square.shows_other_weather) = (Some(ground), pieces, false);
            self.squares.push(square);
        }
        if is_other_weather {
            others.retain(|square| square.ground.is_some());
            others.iter_mut().for_each(|square| square.shows_other_weather = true);
        }
        self.squares.append(&mut others);
    }

    pub fn is_appearing(&self) -> bool {
        self.squares.iter().any(|square| !square.is_all_there())
    }

    pub fn appear(&mut self, seconds: f32) {
        self.has_been_seen |= seconds > 0.0;
        for square in self.squares.iter_mut().filter(|square| !square.is_all_there()) {
            square.opacity.snap((square.opacity.get() + seconds / SECONDS_TO_APPEAR).min(ALL_THERE));
            if square.is_all_there() {
                square.prints_from_before = None;
            }
        }
    }

    fn views_seen_on(&self, screen: &Canvas) -> Vec<View> {
        let on_top = nearest_zoom_that_is_drawn(screen.view.zoom);
        let mut from_the_lowest: Vec<&Square> = self.from_the_lowest(on_top).collect();
        let mut not_covered_yet = vec![screen.edges()];
        let mut seen = Vec::new();
        while let Some(highest) = from_the_lowest.pop() {
            let copies = highest.copies_within(&screen.edges());
            let is_uncovered = |copy: &Edges| not_covered_yet.iter().any(|part| part.overlaps(copy));
            if copies.iter().any(|(_, copy)| is_uncovered(copy)) {
                seen.push(highest.site.canvas.view);
                if highest.hides_what_lies_beneath() {
                    for (_, copy) in copies {
                        not_covered_yet = not_covered_yet.iter().flat_map(|part| part.without(&copy)).collect();
                    }
                }
            }
        }
        seen
    }

    pub fn keep_what_is_wanted_or_seen_and_some_more(&mut self, wanted: &[Spot], screen: &Canvas) {
        let center = screen.view.center;
        let seen = self.views_seen_on(screen);
        let is_wanted = |square: &Square| wanted.iter().any(|spot| spot.view() == square.site.canvas.view);
        let is_seen = |square: &Square| seen.contains(&square.site.canvas.view);
        let is_missed_less = |square: &Square| {
            let View { center: middle, zoom } = square.site.canvas.view.copy_nearest_to(center[0]);
            let [x, y] = std::array::from_fn(|i| (middle[i] - center[i]) * zoom);
            let squares_away = x.hypot(y) / f64::from(SIDE_IN_POINTS);
            let times_it_fits_in_the_world = zoom / f64::from(SIDE_IN_POINTS);
            (1.0 + squares_away) * times_it_fits_in_the_world
        };
        let (mut squares, mut others): (Vec<Square>, Vec<Square>) =
            std::mem::take(&mut self.squares).into_iter().partition(is_wanted);
        others.sort_by(|a, b| is_missed_less(a).total_cmp(&is_missed_less(b)));
        let (mut seen, mut others): (Vec<Square>, Vec<Square>) = others.into_iter().partition(is_seen);
        others.truncate(wanted.len().saturating_sub(seen.len()));
        others.append(&mut seen);
        others.iter_mut().for_each(|square| square.ground = None);
        squares.append(&mut others);
        self.squares = squares;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Finish, TileId};

    const HOME: View = View { center: [0.49, 0.31], zoom: Camera::HOME_ZOOM };

    #[test]
    fn squares_leave_no_gap_on_the_screen() {
        let size = [360.0, 800.0];
        for view in [HOME, View { center: [0.2, 0.5], zoom: 5100.0 }, View { center: [0.9, 0.4], zoom: 1.7e6 }] {
            let around =
                Canvas::around_all(Spot::covering(view, size).iter().map(|spot| spot.canvas(Detail::Full)), 0.0);
            let (outer, inner) = (around.edges(), Canvas { view, size, scale: 1.0 }.edges());
            assert!(outer.left <= inner.left && outer.top <= inner.top, "{view:?}");
            assert!(outer.right >= inner.right && outer.bottom >= inner.bottom, "{view:?}");
        }
    }

    #[test]
    fn the_same_squares_cover_the_screen_on_every_turn_around_the_world() {
        for (x, zoom) in [(0.0, 360.0), (0.4, 500.0), (0.01, 5100.0), (0.99, Camera::HOME_ZOOM), (0.5, 4e4)] {
            let view = |turns: f64| View { center: [x + turns, 0.4], zoom };
            let size = [360.0, 800.0];
            let spots = Spot::covering(view(0.0), size);
            assert!(spots.iter().enumerate().all(|(i, spot)| !spots[..i].contains(spot)), "{x} {zoom}");
            for turns in [-1.0, 1.0] {
                assert_eq!(Spot::covering(view(turns), size), spots, "{x} {zoom}");
            }
            let screen = Canvas { view: view(0.0), size, scale: 1.0 }.edges();
            let on_the_world = Edges { top: screen.top.max(0.0), bottom: screen.bottom.min(1.0), ..screen };
            let mut not_covered = vec![on_the_world];
            for (_, copy) in board_of(&spots).squares.iter().flat_map(|square| square.copies_within(&screen)) {
                not_covered = not_covered.iter().flat_map(|part| part.without(&copy)).collect();
            }
            assert!(not_covered.is_empty(), "{x} {zoom}: {not_covered:?}");
        }
    }

    #[test]
    fn nothing_is_drawn_past_the_poles() {
        let spots = Spot::covering(View { center: [0.5, 0.0], zoom: 2250.0 }, [360.0, 800.0]);
        assert!(!spots.is_empty() && spots.iter().all(|spot| spot.row >= 0));
    }

    fn board_of(spots: &[Spot]) -> Board {
        let square = |spot: &Spot| Square {
            site: Site {
                canvas: spot.canvas(Detail::Full),
                style: Style::Night,
                tiles: Vec::new(),
                finish: Finish::PictureWithOutlines,
            },
            ground: None,
            pieces: 0,
            prints: Prints::default(),
            prints_from_before: None,
            opacity: Live::new(ALL_THERE),
            shows_other_weather: false,
        };
        Board { squares: spots.iter().map(square).collect(), has_been_seen: false }
    }

    fn has_all(board: &Board, spots: &[Spot]) -> bool {
        spots.iter().all(|spot| board.find(spot.view()).is_some())
    }

    #[test]
    fn a_square_stays_until_sharper_ones_cover_all_of_it_that_is_on_the_screen() {
        let size = [360.0, 800.0];
        let closer = View { zoom: HOME.zoom * 2.0, ..HOME };
        let (screen, wanted) = (Canvas { view: closer, size, scale: 1.0 }, Spot::covering(closer, size));
        let before = Spot::covering(HOME, size);
        let is_on_the_screen = |spot: &&Spot| spot.canvas(Detail::Full).edges().overlaps(&screen.edges());
        let on_the_screen: Vec<Spot> = before.iter().filter(is_on_the_screen).copied().collect();
        let coarser = Spot::covering(View { zoom: HOME.zoom / 8.0, ..HOME }, [900.0, 900.0]);
        let few_are_wanted = &wanted[..4];

        let mut board = board_of(&[before.clone(), coarser.clone()].concat());
        board.keep_what_is_wanted_or_seen_and_some_more(few_are_wanted, &screen);
        assert!(has_all(&board, &on_the_screen), "coarser squares push out what is on the screen");

        let mut board = board_of(&[before, coarser, wanted.clone()].concat());
        board.keep_what_is_wanted_or_seen_and_some_more(&wanted, &screen);
        assert!(has_all(&board, &wanted) && board.squares.len() <= 2 * wanted.len());
    }

    #[test]
    fn squares_that_wait_for_their_streets_lie_under_the_ones_that_have_them() {
        let look = crate::ui::design::DESIGNS[0].map_by_day_and_by_night[0];
        let close = View { zoom: Camera::HOME_ZOOM * 16.0, ..HOME };
        let closer = View { zoom: close.zoom * 2.0, ..close };
        let spots = [close, closer].map(|view| Spot::covering(view, [10.0; 2])[0]);
        let mut board = board_of(&spots);
        board.squares.iter_mut().for_each(|square| square.site.style = Style::Designed(look));
        let highest = |board: &Board| board.from_the_lowest(closer.zoom).last().unwrap().site.canvas.view.zoom;
        assert_eq!(highest(&board), closer.zoom);
        board.squares[0].site.tiles = TileId::covering(Style::Designed(look), &spots[0].canvas(Detail::Full));
        assert!(!board.squares[0].site.tiles.is_empty());
        assert_eq!(highest(&board), close.zoom);
    }

    #[test]
    fn a_square_drawn_anew_shows_what_was_there_until_it_is_all_there() {
        let spot = Spot::covering(HOME, [10.0; 2])[0];
        let mut board = board_of(&[spot]);
        board.has_been_seen = true;
        let ground = |detail: Detail| {
            let site = Site { canvas: spot.canvas(detail), ..board_of(&[spot]).squares[0].site.clone() };
            Arc::new(Ground::new(site, &[]))
        };
        let anew = ground(Detail::Sketch);
        let picture = anew.paint(None, None);
        board.put_up(vec![Painted { ground: anew, pieces: 0, picture }], Style::Night, false);
        let square = |board: &Board| {
            let square = board.find(spot.view()).unwrap();
            (square.opacity.get(), square.prints_from_before.is_some(), square.hides_what_lies_beneath())
        };
        assert_eq!(square(&board), (0.0, true, true));
        board.appear(SECONDS_TO_APPEAR / 2.0);
        assert_eq!(square(&board), (0.5, true, true));
        board.appear(SECONDS_TO_APPEAR);
        assert_eq!(square(&board), (1.0, false, true));
    }

    #[test]
    fn a_patch_grows_over_what_is_missing_and_no_further() {
        let spot = |column: i64, row: i64| Spot { zoom: Camera::HOME_ZOOM, column, row };
        let corner = [spot(1, 0), spot(0, 0), spot(2, 0), spot(2, 1), spot(2, 2)];
        let patch = patch_around_the_first(&corner, usize::MAX);
        assert_eq!(patch, [spot(0, 0), spot(1, 0), spot(2, 0)]);
        let field: Vec<Spot> = (0..8).flat_map(|row| (0..8).map(move |column| spot(column, row))).collect();
        assert_eq!(patch_around_the_first(&field, usize::MAX).len(), 64);
        assert!((9..=16).contains(&patch_around_the_first(&field, 16).len()));
        assert!(patch_around_the_first(&[], 16).is_empty());
    }
}
