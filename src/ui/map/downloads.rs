use super::Choice;
use super::painter::ATLAS_CANVAS;
use crate::map::world::{Canvas, View};
use crate::map::{Element, Fetched, Fields, Index, PieceId, Pieces, Style, Tile, TileId, Tiles, fetch_pieces};
use crate::net::Error;
use crate::ui::app::State;
use crate::units::UnixSeconds;
use crate::weather::MINUTE;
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

    pub fn count_if_covered(&self, elements: &[Element], time: UnixSeconds, canvas: &Canvas) -> Option<usize> {
        let frames: Vec<_> = elements.iter().flat_map(|&element| self.index.times(element).around(time)).collect();
        self.pieces.count_if_all_covered(&frames, canvas)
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

    fn next_pieces(&self, choice: Choice) -> Option<Vec<PieceId>> {
        let playing_from = self.tape.playing_from();
        let is_playing = playing_from.is_some();
        let (downloads_at_once, frames_ahead) = if is_playing { (6, 5) } else { (4, 2) };
        let on_the_way = &self.stock.on_the_way.pieces;
        if on_the_way.len() >= downloads_at_once {
            return None;
        }
        let time_on_screen = self.time_shown(choice.now);
        let time = self.tape.goal().unwrap_or(time_on_screen);
        let next = self.times().after(time).take(frames_ahead);
        let canvas = self.canvas_for_the_view();
        [time].into_iter().chain(next).chain(playing_from).find_map(|t| {
            let own = self.kind.made_of().iter().map(|&element| (element, t));
            own.chain(self.extras(choice.layers, t)).find_map(|(element, t)| {
                self.stock.index.times(element).around(t).into_iter().find_map(|(frame, _)| {
                    let mut missing = if t == time && !is_playing {
                        self.stock.pieces.missing_with_the_world_around(frame, &canvas)
                    } else {
                        self.stock.pieces.missing_on_screen(frame, &canvas)
                    };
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
        then: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
    ) -> bool {
        self.in_background(name, work, |s, result, tx| {
            then(s, result, tx);
            s.tend_map();
            tx.retained_only(s.map.region.token());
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
                Ok(index) => {
                    stock.pieces.keep_listed(&index);
                    (stock.index, stock.listed_at) = (index, Some(s.now));
                }
                Err(_) if stock.listed_at.is_some() => stock.listed_at = Some(s.now),
                Err(error) => s.map.failed = Some(error),
            }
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
            });
            if !has_started {
                break;
            }
            self.map.stock.on_the_way.pieces.push(asked);
        }
    }

    fn take_in_a_tile(&mut self, id: TileId, tile: Result<Tile, Error>, tx: &mut Tx) {
        self.map.take_in(id, tile, self.map_style());
        if self.tend_map() || self.map.failed.is_some() {
            tx.retained_only(self.map.region.token());
        } else {
            tx.live_only();
        }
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
