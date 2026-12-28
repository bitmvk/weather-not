use super::painter::ATLAS_CANVAS;
use super::{Choice, IsPageNew};
use crate::map::world::{Canvas, View};
use crate::map::{
    Element, Fetched, Fields, Frame, Index, Layers, PieceId, Pieces, Style, Tile, TileId, Tiles, fetch_pieces,
};
use crate::net::Error;
use crate::ui::app::State;
use crate::units::UnixSeconds;
use crate::weather::{HOUR, MINUTE};
use rune::Tx;
use std::collections::HashSet;

const A_LIST_IS_GOOD_FOR_SECONDS: i64 = 10 * MINUTE;
const TILES_AT_ONCE: usize = 6;

#[derive(Default)]
struct OnTheWay {
    list: bool,
    pieces: Vec<Vec<PieceId>>,
    tiles: HashSet<TileId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub element: Element,
    pub time: UnixSeconds,
    pub frames: Vec<(Frame, f32)>,
}

#[derive(Default)]
pub struct Stock {
    pub index: Index,
    listed_at: Option<UnixSeconds>,
    pub pieces: Pieces,
    pub fields: Fields,
    pub tiles: Tiles,
    on_the_way: OnTheWay,
}

impl Stock {
    pub fn sample(now: UnixSeconds) -> Stock {
        let index = Index::sample(now);
        Stock { pieces: Pieces::sample(&index), index, listed_at: Some(now), ..Stock::default() }
    }

    pub fn sample_without_any_weather(now: UnixSeconds) -> Stock {
        let index = Index::sample(now);
        Stock { pieces: Pieces::sample_without_any_weather(&index), ..Stock::sample(now) }
    }

    pub fn awaits_a_download(&self) -> bool {
        let OnTheWay { list, pieces, tiles } = &self.on_the_way;
        *list || !pieces.is_empty() || !tiles.is_empty()
    }

    pub fn reading(&self, element: Element, time: UnixSeconds) -> Reading {
        Reading { element, time, frames: self.index.times(element).around(time) }
    }

    pub fn count_if_covered(&self, readings: &[Reading], canvas: &Canvas) -> Option<usize> {
        readings.iter().map(|reading| self.pieces.count_if_all_covered(&reading.frames, canvas)).sum()
    }
}

impl super::Map {
    fn view_from_further_away(&self, style: Style) -> View {
        const TIMES_FURTHER_AWAY: f64 = 4.0;
        let View { center, zoom } = self.camera.view;
        let furthest = style.least_zoom_with_tiles().min(zoom);
        View { center, zoom: (zoom / TIMES_FURTHER_AWAY).max(furthest) }
    }

    pub(super) fn tiles_wanted(&self, style: Style) -> Vec<TileId> {
        const ASKED_FOR_BEFORE_THEY_SHOW_BY_TIMES: f64 = 2.0;
        let screen = self.camera.screen();
        let View { center, zoom } = screen.view;
        let from_further_away = Canvas { view: self.view_from_further_away(style), ..screen };
        let least = style.least_zoom_with_tiles();
        let will_show_soon = zoom < least && zoom * ASKED_FOR_BEFORE_THEY_SHOW_BY_TIMES >= least;
        let once_they_show = will_show_soon.then(|| screen.at_zoom(least));
        let canvases = [self.canvas_for_the_view(), from_further_away, ATLAS_CANVAS];
        let mut wanted = Vec::new();
        for canvas in canvases.into_iter().chain(once_they_show) {
            let mut ids = TileId::covering(style, &canvas);
            ids.sort_by(|a, b| a.square().distance_from(center).total_cmp(&b.square().distance_from(center)));
            for id in ids {
                if !wanted.contains(&id) {
                    wanted.push(id);
                }
            }
        }
        wanted
    }

    fn store(&mut self, Fetched { pieces, failed }: Fetched, now: UnixSeconds) {
        const A_LIST_MAY_HAVE_BEEN_REPLACED_AFTER_SECONDS: i64 = MINUTE;
        let stock = &mut self.stock;
        pieces.into_iter().for_each(|(id, piece)| stock.pieces.insert(id, piece));
        let age_of_the_list = stock.listed_at.map(|listed_at| now - listed_at);
        let is_probably_replaced = age_of_the_list.is_none_or(|age| age > A_LIST_MAY_HAVE_BEEN_REPLACED_AFTER_SECONDS);
        match failed {
            Some(Error::NotCovered) if is_probably_replaced => stock.listed_at = None,
            Some(error) => self.failed = Some(error),
            None => {}
        }
    }

    pub(super) fn take_in(&mut self, id: TileId, tile: Result<Tile, Error>, style: Style) {
        let wanted = self.tiles_wanted(style);
        self.stock.on_the_way.tiles.remove(&id);
        match tile {
            Ok(tile) => self.stock.tiles.insert(id, tile, &wanted),
            Err(error) if wanted.contains(&id) => self.failed = Some(error),
            Err(_) => {}
        }
    }

    pub(super) fn is_seen_from_afar(&self, element: Element) -> bool {
        element == Element::Clouds || self.kind.made_of().contains(&element)
    }

    fn is_settled(&self) -> bool {
        !self.fingers.are_zooming && !self.camera.is_moving()
    }

    pub(super) fn time_of_the_wind_from_afar(&self, time: UnixSeconds) -> UnixSeconds {
        const RARELY_AS_IT_IS_LARGE: i64 = 12 * HOUR;
        let nearest = (time + RARELY_AS_IT_IS_LARGE / 2).div_euclid(RARELY_AS_IT_IS_LARGE) * RARELY_AS_IT_IS_LARGE;
        self.stock.index.times(Element::Wind).stop_near(nearest)
    }

    fn elements(&self, layers: Layers, time: UnixSeconds) -> impl Iterator<Item = (Element, UnixSeconds)> {
        let own = self.kind.made_of().iter().map(move |&element| (element, time));
        own.chain(self.extras(layers, time))
    }

    fn frames(&self, element: Element, time: UnixSeconds) -> impl Iterator<Item = Frame> + use<> {
        self.stock.index.times(element).around(time).into_iter().map(|(frame, _)| frame)
    }

    pub(super) fn can_play(&self, layers: Layers, time: UnixSeconds) -> bool {
        let canvas = self.canvas_for_the_view();
        let pieces = &self.stock.pieces;
        self.elements(layers, time).all(|(element, time)| {
            self.frames(element, time).all(|frame| {
                let is_here_from_afar =
                    !self.is_seen_from_afar(element) || pieces.missing_of_the_world(&frame).is_empty();
                let is_only_passing_by = !self.is_settled();
                is_here_from_afar && (is_only_passing_by || pieces.missing_on_screen(&frame, &canvas).is_empty())
            })
        })
    }

    fn next_pieces(&self, choice: Choice) -> Option<Vec<PieceId>> {
        let playing_from = self.tape.playing_from();
        let is_playing = playing_from.is_some();
        let (downloads_at_once, frames_ahead) = if is_playing { (6, 5) } else { (4, 2) };
        let on_the_way = &self.stock.on_the_way.pieces;
        if on_the_way.len() >= downloads_at_once {
            return None;
        }
        let time = self.tape.goal().unwrap_or(self.time_shown(choice.now));
        let next = self.times().after(time).take(frames_ahead);
        let canvas = self.canvas_for_the_view();
        let pieces = &self.stock.pieces;
        let time_from_afar = |element: Element, at: UnixSeconds| match element {
            _ if !is_playing => Some(at),
            _ if self.is_seen_from_afar(element) => Some(at),
            Element::Wind => Some(self.time_of_the_wind_from_afar(at)),
            _ => None,
        };
        [time].into_iter().chain(next).chain(playing_from).find_map(|t| {
            self.elements(choice.layers, t).find_map(|(element, at)| {
                let from_afar = time_from_afar(element, at).filter(|_| is_playing || t == time);
                let of_the_world = from_afar.into_iter().flat_map(|at| self.frames(element, at));
                let on_screen = self.is_settled().then(|| self.frames(element, at)).into_iter().flatten();
                let of_the_world = of_the_world.map(|frame| pieces.missing_of_the_world(&frame));
                let on_screen = on_screen.map(|frame| pieces.missing_on_screen(&frame, &canvas));
                of_the_world.chain(on_screen).find_map(|mut missing| {
                    missing.retain(|id| !on_the_way.iter().flatten().any(|coming| coming == id));
                    (!missing.is_empty()).then_some(missing)
                })
            })
        })
    }
}

impl State {
    #[must_use]
    pub fn in_background_for_the_map<T: Send + 'static>(
        &self,
        name: &str,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut State, T, &mut Tx) -> IsPageNew + Send + 'static,
    ) -> bool {
        self.in_background(name, work, |s, result, tx| {
            let is_page_new = then(s, result, tx);
            s.show_the_map_after(is_page_new, tx);
        })
    }

    pub(super) fn ask_for_list(&mut self) {
        let stock = &self.map.stock;
        let is_good = stock.listed_at.is_some_and(|listed_at| self.now - listed_at < A_LIST_IS_GOOD_FOR_SECONDS);
        if stock.on_the_way.list || is_good {
            return;
        }
        let has_started = self.in_background_for_the_map("map times", Index::fetch, |s, index, _| {
            let stock = &mut s.map.stock;
            stock.on_the_way.list = false;
            match index {
                Ok(index) => (stock.index, stock.listed_at) = (index, Some(s.now)),
                Err(_) if stock.listed_at.is_some() => stock.listed_at = Some(s.now),
                Err(error) => s.map.failed = Some(error),
            }
            IsPageNew(true)
        });
        self.map.stock.on_the_way.list = has_started;
    }

    pub(super) fn ask_for_pieces(&mut self, choice: Choice) {
        while let Some(ids) = self.map.next_pieces(choice) {
            let asked = ids.clone();
            let work = move || (fetch_pieces(&ids), ids);
            let has_started = self.in_background_for_the_map("map weather", work, |s, (fetched, ids), _| {
                s.map.stock.on_the_way.pieces.retain(|coming| *coming != ids);
                s.map.store(fetched, s.now);
                IsPageNew(true)
            });
            if !has_started {
                break;
            }
            self.map.stock.on_the_way.pieces.push(asked);
        }
    }

    fn take_in_a_tile(&mut self, id: TileId, tile: Result<Tile, Error>, tx: &mut Tx) {
        self.map.take_in(id, tile, self.map_style());
        self.show_the_map_after(IsPageNew(self.map.failed.is_some()), tx);
    }

    pub(super) fn ask_for_tiles(&mut self, style: Style) {
        for id in self.map.tiles_wanted(style) {
            let stock = &self.map.stock;
            if stock.on_the_way.tiles.len() >= TILES_AT_ONCE {
                break;
            }
            if stock.tiles.contains(id) || stock.on_the_way.tiles.contains(&id) {
                continue;
            }
            let has_started = self.in_background(
                "map tile",
                move || id.fetch(),
                move |s, tile, tx| {
                    s.take_in_a_tile(id, tile, tx);
                },
            );
            if !has_started {
                break;
            }
            self.map.stock.on_the_way.tiles.insert(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Layer;
    use crate::ui::tests::open_in_a_window;

    const PIECES_OF_THE_WORLD: usize = 2;

    #[test]
    fn a_map_that_plays_asks_for_the_whole_world_even_while_it_moves() {
        let mut rt = open_in_a_window("pixel", "map", (360.0, 800.0));
        rt.update(|s, tx| {
            let in_the_middle_of_one_piece = View { center: [0.75, 0.4], ..s.map.camera.view };
            s.map.camera.jump(in_the_middle_of_one_piece);
            s.toggle_play(tx);
            s.map.stock.pieces = Pieces::default();
            for is_moving in [false, true] {
                if is_moving {
                    s.map.camera.coast([900.0, 0.0], tx.clock());
                }
                let asked = s.map.next_pieces(s.map_choice()).expect("weather to ask for");
                assert_eq!(asked.len(), PIECES_OF_THE_WORLD, "{is_moving}");
            }
        });
    }

    #[test]
    fn a_map_does_not_play_on_without_the_weather_of_the_world() {
        let mut rt = open_in_a_window("pixel", "map", (360.0, 800.0));
        rt.update(|s, _| {
            let choice = s.map_choice();
            let next = s.map.times().after(s.map.time_shown(s.now) + HOUR).next().expect("a later time");
            assert!(s.map.can_play(choice.layers, next));
            s.map.stock.pieces = Pieces::default();
            assert!(!s.map.can_play(choice.layers, next));
        });
    }

    #[test]
    fn a_map_on_the_move_plays_on_without_what_only_shows_from_near() {
        let mut rt = open_in_a_window("pixel", "map", (360.0, 800.0));
        rt.update(|s, tx| {
            s.switch_layer(Layer::Wind);
            let choice = s.map_choice();
            assert!(!s.map.is_seen_from_afar(Element::Wind));
            let next = s.map.times().after(s.now + HOUR).next().expect("a later time");
            let winds: Vec<_> = s.map.stock.index.paths(Element::Wind).collect();
            winds.iter().for_each(|path| s.map.stock.pieces.forget(path));
            assert!(!s.map.can_play(choice.layers, next));
            s.map.camera.coast([900.0, 0.0], tx.clock());
            assert!(s.map.can_play(choice.layers, next));
        });
    }

    #[test]
    fn a_map_that_plays_brings_the_wind_of_the_world_without_waiting_for_it() {
        let mut rt = open_in_a_window("pixel", "map", (360.0, 800.0));
        rt.update(|s, tx| {
            s.switch_layer(Layer::Wind);
            s.toggle_play(tx);
            s.map.camera.coast([900.0, 0.0], tx.clock());
            let choice = s.map_choice();
            let time = s.map.time_shown(s.now);
            let winds: Vec<_> = s.map.stock.index.paths(Element::Wind).collect();
            winds.iter().for_each(|path| s.map.stock.pieces.forget(path));
            let next = s.map.times().after(time).next().expect("a later time");
            assert!(s.map.can_play(choice.layers, next));
            let from_afar = s.map.time_of_the_wind_from_afar(time);
            let frame = s.map.frames(Element::Wind, from_afar).next().expect("a frame");
            let of_the_world = s.map.stock.pieces.missing_of_the_world(&frame);
            assert_eq!(s.map.next_pieces(choice), Some(of_the_world));
        });
    }
}
