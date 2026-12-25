use super::Choice;
use super::painter::ATLAS_CANVAS;
use crate::map::world::Canvas;
use crate::map::{Element, Fetched, Fields, Index, PackedMoment, PieceId, Pieces, Style, TileId, Tiles, fetch_pieces};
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
    #[cfg(debug_assertions)]
    pub fn sample(now: UnixSeconds) -> Stock {
        let index = Index::sample(now);
        Stock { pieces: Pieces::sample(&index), index, listed_at: Some(now), ..Stock::default() }
    }

    pub fn count_if_covered(&self, elements: &[Element], time: UnixSeconds, canvas: &Canvas) -> Option<usize> {
        let frames: Vec<_> = elements.iter().flat_map(|&element| self.index.times(element).around(time)).collect();
        self.pieces.count_if_all_covered(&frames, canvas)
    }

    pub fn gather(&self, element: Element, time: UnixSeconds, canvas: &Canvas) -> Option<PackedMoment> {
        self.pieces.gather(&self.index.times(element).around(time), canvas)
    }

    fn list_is_too_old(&self, now: UnixSeconds) -> bool {
        self.listed_at.is_none_or(|listed_at| now - listed_at >= A_LIST_IS_GOOD_FOR_SECONDS)
    }

    fn use_list(&mut self, index: Index, now: UnixSeconds) {
        self.pieces.keep_listed(&index);
        (self.index, self.listed_at) = (index, Some(now));
    }

    fn tiles_wanted(&self, style: Style, canvas: &Canvas) -> Vec<TileId> {
        let mut wanted = TileId::covering(style, canvas);
        wanted.extend(TileId::covering(style, &ATLAS_CANVAS));
        wanted
    }

    fn next_tile(&self, wanted: &[TileId]) -> Option<TileId> {
        let coming = &self.on_the_way.tiles;
        let missing = wanted.iter().find(|id| !self.tiles.contains(**id) && !coming.contains(id));
        missing.copied().filter(|_| coming.len() < TILES_AT_ONCE)
    }
}

impl super::Map {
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

    pub(super) fn ask_for_what_is_missing(&mut self, choice: Choice) {
        let map = &self.map;
        let is_settled = !map.fingers.are_zooming && !map.camera.is_moving() && map.camera.size[0] > 1.0;
        if is_settled && map.failed.is_none() {
            self.ask_for_list();
            self.ask_for_pieces(choice);
            self.ask_for_tiles(choice);
        }
    }

    fn ask_for_list(&mut self) {
        let stock = &self.map.stock;
        if stock.on_the_way.list || !stock.list_is_too_old(self.now) {
            return;
        }
        let has_started = self.in_background_for_the_map("map times", Index::fetch, |s, index, _| {
            let stock = &mut s.map.stock;
            stock.on_the_way.list = false;
            match index {
                Ok(index) => stock.use_list(index, s.now),
                Err(_) if stock.listed_at.is_some() => stock.listed_at = Some(s.now),
                Err(error) => s.map.failed = Some(error),
            }
        });
        self.map.stock.on_the_way.list = has_started;
    }

    fn ask_for_pieces(&mut self, choice: Choice) {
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

    fn ask_for_tiles(&mut self, choice: Choice) {
        let wanted = self.map.stock.tiles_wanted(choice.style, &self.map.canvas_for_the_view());
        while let Some(id) = self.map.stock.next_tile(&wanted) {
            let has_started = self.in_background_for_the_map(
                "map tile",
                move || id.fetch(),
                move |s, tile, _| {
                    let wanted = s.map.stock.tiles_wanted(s.settings.map_style, &s.map.canvas_for_the_view());
                    let stock = &mut s.map.stock;
                    stock.on_the_way.tiles.remove(&id);
                    match tile {
                        Ok(tile) => stock.tiles.insert(id, tile, &wanted),
                        Err(error) => s.map.failed = Some(error),
                    }
                },
            );
            if !has_started {
                break;
            }
            self.map.stock.on_the_way.tiles.insert(id);
        }
    }
}
