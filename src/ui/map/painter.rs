use super::board::{Board, Detail, Spot, patch_around_the_first, zoom_that_is_drawn_beneath};
use super::breeze::Flow;
use super::camera::Camera;
use super::downloads::Reading;
use super::stills::{Between, Still, StillToPaint, WeatherAtHand, between};
use super::{Choice, IsPageNew, Map, names};
use crate::map::look::FURTHEST_A_LOOK_SEES_IN_POINTS;
use crate::map::world::{Canvas, Point, View};
use crate::map::{
    Element, Fields, Finish, Ground, Kind, Layers, Number, PackedMoment, Placed, Site, Style, TileId, Town, Unreadable,
    towns_on,
};
use crate::ui::app::State;
use crate::units::UnixSeconds;
use rune::Tx;
use std::sync::Arc;

const SECONDS_AHEAD: f64 = 0.35;
const LARGER_THAN_THE_SCREEN: [f32; 2] = [1.5, 1.3];

const SIDE_OF_THE_ATLAS: f32 = 640.0;
pub const ATLAS_CANVAS: Canvas = Canvas {
    view: View { center: [0.5; 2], zoom: SIDE_OF_THE_ATLAS as f64 },
    size: [SIDE_OF_THE_ATLAS; 2],
    scale: 1.5,
};

#[derive(Clone, PartialEq)]
pub struct Scene {
    pub canvas: Canvas,
    pub style: Style,
    tiles: Vec<TileId>,
    weather: Vec<WeatherAtHand>,
}

pub struct Shown {
    pub scene: Scene,
    pub stills: Vec<Arc<Still>>,
}

impl Shown {
    pub fn kind(&self) -> Option<Kind> {
        self.scene.weather.first().map(|weather| weather.kind)
    }

    pub fn weather_at(&self, time: UnixSeconds) -> Option<Between<&Still>> {
        between(&self.stills, time)
    }

    pub fn number(&self, kind: Kind, at: Point, time: UnixSeconds) -> Option<Number> {
        self.weather_at(time)?.number(kind, at)
    }

    pub fn flow(&self, time: UnixSeconds) -> Option<Between<&Flow>> {
        self.weather_at(time)?.map(Still::flow)
    }
}

#[derive(PartialEq)]
pub struct Situation {
    scene: Scene,
    wanted: Wanted,
    changes_of_the_stock: [usize; 2],
    is_hurried: bool,
}

#[derive(Default)]
pub struct Print {
    pub board: Board,
    pub shown: Option<Shown>,
    is_being_painted: bool,
    had_nothing_to_do_in: Option<Situation>,
}

impl Print {
    pub fn is_awaited(&self) -> bool {
        self.is_being_painted || self.shown.is_none()
    }

    fn weather(&self) -> impl Iterator<Item = &WeatherAtHand> {
        self.shown.iter().flat_map(|shown| &shown.scene.weather)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum On {
    Picture,
    Atlas,
}

struct Patch {
    sites: Vec<Site>,
    tiles: Vec<Placed>,
}

enum StillInHand {
    Painted(Arc<Still>),
    ToPaint(StillToPaint),
}

struct Order {
    scene: Scene,
    tiles: Vec<Placed>,
    stills: Vec<StillInHand>,
    fields: Fields,
    to_draw: Vec<Patch>,
}

struct Finished {
    scene: Scene,
    towns: Option<Vec<Town>>,
    drawn: Vec<Ground>,
    stills: Vec<Arc<Still>>,
    unreadable: Vec<Unreadable>,
}

impl Order {
    fn carry_out(self) -> Finished {
        let Order { scene, tiles, stills, fields, to_draw } = self;
        let drawn = to_draw.into_iter().flat_map(|Patch { sites, tiles }| Ground::drawn_at_once(sites, &tiles));
        let drawn = drawn.collect();
        let mut unreadable = Vec::new();
        let stills = stills.into_iter().map(|still| match still {
            StillInHand::Painted(still) => still,
            StillInHand::ToPaint(still) => Arc::new(still.paint(&fields, &mut unreadable)),
        });
        Finished { towns: towns_on(&tiles), scene, drawn, stills: stills.collect(), unreadable }
    }
}

#[derive(Clone, PartialEq)]
struct Wanted {
    on_screen: Vec<Spot>,
    ahead: Vec<Spot>,
    around: Vec<Spot>,
    beneath_the_screen: Vec<Spot>,
    beneath_all: Vec<Spot>,
}

impl Wanted {
    fn most_urgent_first(mut self, camera: &Camera) -> Wanted {
        let (now, soon) = (camera.view, camera.view_after(SECONDS_AHEAD));
        for (spots, view) in [(&mut self.on_screen, soon), (&mut self.ahead, now), (&mut self.around, soon)] {
            spots.sort_by(|a, b| a.points_from(view).total_cmp(&b.points_from(view)));
        }
        self
    }

    fn all(&self) -> Vec<Spot> {
        let mut all: Vec<Spot> = Vec::new();
        for spot in [&self.on_screen, &self.ahead, &self.around, &self.beneath_all].into_iter().flatten() {
            if !all.contains(spot) {
                all.push(*spot);
            }
        }
        all
    }
}

impl Map {
    pub fn canvas_for_the_view(&self) -> Canvas {
        let to_an_even_number = |points: f32| (points / 2.0).round() * 2.0;
        let size = std::array::from_fn(|i| to_an_even_number(self.camera.size[i] * LARGER_THAN_THE_SCREEN[i]));
        Canvas { view: self.camera.view.on_the_first_turn(), size, scale: Detail::Full.pixels_to_a_point() }
    }

    #[cfg(test)]
    pub(super) fn times_painted(&self) -> [Vec<UnixSeconds>; 2] {
        [&self.picture, &self.atlas].map(|print| print.weather().map(WeatherAtHand::time).collect())
    }

    pub(super) fn is_picture_of_the_time_shown(&self, choice: Choice) -> bool {
        let time = self.time_shown(choice.now);
        self.picture.weather().any(|weather| {
            let own = self.kind.made_of().iter().map(|&element| (element, time));
            weather.kind == self.kind && weather.times().eq(own.chain(self.extras(choice.layers, time)))
        })
    }

    pub(super) fn has_painted_the_way(&self, from: UnixSeconds, to: UnixSeconds) -> bool {
        let is_painted = |is_at: &dyn Fn(UnixSeconds) -> bool| {
            self.picture.weather().any(|weather| weather.kind == self.kind && is_at(weather.time()))
        };
        is_painted(&|time| time <= from) && is_painted(&|time| time == to)
    }

    fn weather_to_show(&self, canvas: &Canvas, choice: Choice) -> Vec<WeatherAtHand> {
        const STILLS_AHEAD: usize = 2;
        if !self.tape.is_playing() {
            return self.weather_at_hand(canvas, choice, self.time_shown(choice.now)).into_iter().collect();
        }
        let head = self.head(choice.now);
        let last_stop = self.times().around(head).first().map_or(head, |(frame, _)| frame.time);
        let ahead = self.times().after(head).take(STILLS_AHEAD);
        let ahead = ahead.take_while(|&time| self.can_play(choice.layers, time));
        let mut weather: Vec<WeatherAtHand> = Vec::new();
        for next in [last_stop].into_iter().chain(ahead).map_while(|time| self.weather_at_hand(canvas, choice, time)) {
            let goes_on = weather.last().is_none_or(|last| last.time() < next.time());
            if goes_on {
                weather.push(next);
            }
        }
        weather
    }

    fn weather_at_hand(&self, canvas: &Canvas, choice: Choice, time: UnixSeconds) -> Option<WeatherAtHand> {
        let known = || self.picture.weather();
        let own = self.kind.made_of().iter().map(|&element| self.stock.reading(element, time)).collect();
        let known_of_this_kind = known().filter(|known| known.kind == self.kind).map(|known| known.own.clone());
        let own = self.at_hand_or_else(own, known_of_this_kind.collect(), canvas)?;
        let extras = self.extras(choice.layers, time).into_iter().filter_map(|(element, time)| {
            let known = known().filter_map(|known| known.extra(element)).map(|known| vec![known.clone()]);
            self.at_hand_or_else(vec![self.stock.reading(element, time)], known.collect(), canvas)
        });
        let extras = extras.flatten().collect();
        Some(self.counted(self.kind, own, extras, canvas))
    }

    fn counted(&self, kind: Kind, own: Vec<Reading>, extras: Vec<Reading>, canvas: &Canvas) -> WeatherAtHand {
        let count = |reading: &Reading| self.stock.count_if_covered(std::slice::from_ref(reading), canvas);
        let pieces = own.iter().chain(&extras).filter_map(count).sum();
        WeatherAtHand { kind, own, extras, pieces }
    }

    fn at_hand_or_else(&self, wanted: Vec<Reading>, known: Vec<Vec<Reading>>, canvas: &Canvas) -> Option<Vec<Reading>> {
        let pieces_of = |readings: &Vec<Reading>| self.stock.count_if_covered(readings, canvas);
        let is_of_the_same_times = |known: &Vec<Reading>| {
            known.iter().map(|reading| reading.time).eq(wanted.iter().map(|reading| reading.time))
        };
        let Some(pieces) = pieces_of(&wanted) else {
            return known.into_iter().find(|known| pieces_of(known).is_some());
        };
        let is_sharper = |known: &Vec<Reading>| is_of_the_same_times(known) && pieces_of(known) > Some(pieces);
        let sharper = known.iter().find(|known| is_sharper(known)).cloned();
        Some(sharper.unwrap_or(wanted))
    }

    fn still_fits_the_view(&self, canvas: &Canvas) -> bool {
        let camera = &self.camera;
        let ratio = camera.view.zoom / canvas.view.zoom;
        let nearest = canvas.view.copy_nearest_to(camera.view.center[0]);
        let is_sharp = if self.fingers.are_zooming || camera.is_moving() {
            (0.75..1.4).contains(&ratio)
        } else {
            (ratio - 1.0).abs() < 0.001
        };
        let is_near = (0..2).all(|i| {
            let moved = (camera.view.center[i] - nearest.center[i]).abs() * camera.view.zoom;
            let spare = f64::from((canvas.size[i] - camera.size[i]) / 2.0);
            moved < spare * 0.5
        });
        canvas.size == self.canvas_for_the_view().size && is_sharp && is_near
    }

    fn scene(&self, canvas: Canvas, choice: Choice, weather: Vec<WeatherAtHand>) -> (Scene, Vec<Placed>) {
        let tiles = self.stock.tiles.best_from_the_coarsest(&TileId::covering(choice.style, &canvas));
        let ids = tiles.iter().map(|(id, _)| *id).collect();
        (Scene { canvas, style: choice.style, tiles: ids, weather }, tiles)
    }

    fn wanted(&self, canvas: &Canvas) -> Wanted {
        const SECONDS_AHEAD_BENEATH: f64 = 0.8;
        let camera = &self.camera;
        let (now, soon) = (camera.view, camera.view_after(SECONDS_AHEAD));
        let seen_first = if camera.is_approaching() { soon } else { now };
        let on_screen = Spot::covering(seen_first, camera.size);
        let ahead = Spot::covering(soon, camera.size);
        let around = Spot::covering(View { zoom: seen_first.zoom, ..canvas.view }, canvas.size);
        let mut beneath_the_screen: Vec<Spot> = Vec::new();
        for view in [seen_first, soon, camera.view_after(SECONDS_AHEAD_BENEATH)] {
            for spot in self.spots_beneath(view) {
                if !beneath_the_screen.contains(&spot) {
                    beneath_the_screen.push(spot);
                }
            }
        }
        let mut beneath_all = beneath_the_screen.clone();
        beneath_all.extend(self.spots_beneath_and_far_around(View { zoom: seen_first.zoom, ..canvas.view }));
        Wanted { on_screen, ahead, around, beneath_the_screen, beneath_all }
    }

    fn spots_beneath(&self, view: View) -> Vec<Spot> {
        let screen = Canvas { view, size: self.camera.size, scale: 1.0 };
        let beneath = zoom_that_is_drawn_beneath(view.zoom).map(|zoom| screen.at_zoom(zoom));
        beneath.map_or(Vec::new(), |beneath| Spot::covering(beneath.view, beneath.size))
    }

    fn spots_beneath_and_far_around(&self, view: View) -> Vec<Spot> {
        let beneath = zoom_that_is_drawn_beneath(view.zoom).map(|zoom| View { zoom, ..view });
        beneath.map_or(Vec::new(), |beneath| Spot::covering(beneath, self.camera.size))
    }

    fn site(&self, spot: Spot, style: Style) -> Site {
        let canvas = spot.canvas(Detail::Full);
        let with_all_that_shows_on_it = Canvas::around_all([canvas].into_iter(), FURTHEST_A_LOOK_SEES_IN_POINTS);
        let tiles = self.stock.tiles.best_from_the_coarsest(&TileId::covering(style, &with_all_that_shows_on_it));
        Site { canvas, style, tiles: tiles.iter().map(|(id, _)| *id).collect(), finish: Finish::PictureWithOutlines }
    }

    fn patch(&self, spots: &[Spot], detail: Detail, style: Style) -> Patch {
        let site = |&spot: &Spot| Site { canvas: spot.canvas(detail), ..self.site(spot, style) };
        let sites: Vec<Site> = spots.iter().map(site).collect();
        let mut ids: Vec<TileId> = Vec::new();
        for id in sites.iter().flat_map(|site| &site.tiles) {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
        Patch { sites, tiles: self.stock.tiles.best_from_the_coarsest(&ids) }
    }

    fn patches(&self, mut spots: Vec<Spot>, detail: Detail, style: Style) -> Vec<Patch> {
        let mut patches = Vec::new();
        while !spots.is_empty() {
            let patch = patch_around_the_first(&spots, usize::MAX);
            spots.retain(|spot| !patch.contains(spot));
            patches.push(self.patch(&patch, detail, style));
        }
        patches
    }

    fn has_no_time_for_detail(&self) -> bool {
        const POINTS_A_SECOND_WITH_NO_TIME_FOR_DETAIL: f64 = 600.0;
        let camera = &self.camera;
        let is_fast = camera.points_a_second() > POINTS_A_SECOND_WITH_NO_TIME_FOR_DETAIL;
        self.fingers.are_zooming || camera.is_approaching() || is_fast
    }

    fn what_to_draw(&self, wanted: &Wanted, style: Style, is_weather_new: bool, is_hurried: bool) -> Vec<Patch> {
        const MOST_SKETCHED_AT_ONCE: usize = 24;
        const MOST_DRAWN_IN_FULL_AT_ONCE: usize = 8;
        let board = &self.picture.board;
        let find = |spot: &Spot| board.find(spot.view()).filter(|square| square.site.style == style);
        let missing = |spots: &[Spot]| spots.iter().copied().filter(|spot| find(spot).is_none()).collect::<Vec<_>>();
        let missing_beneath = missing(&wanted.beneath_the_screen);
        let missing_on_screen = missing(&wanted.on_screen);
        let has_something_to_lay_it_under = self.picture.shown.as_ref().is_some_and(|shown| shown.scene.style == style);
        if has_something_to_lay_it_under && !missing_on_screen.is_empty() && !missing_beneath.is_empty() {
            return self.patches(missing_beneath, Detail::Sketch, style);
        }
        if !missing_on_screen.is_empty() {
            return self.patches(missing_on_screen, Detail::Sketch, style);
        }
        if is_weather_new {
            return Vec::new();
        }
        if is_hurried {
            let missing_ahead = if missing_beneath.is_empty() { missing(&wanted.ahead) } else { missing_beneath };
            return self.next_patch(&missing_ahead, MOST_SKETCHED_AT_ONCE, Detail::Sketch, style);
        }
        let is_unfinished = |spot: &Spot, detail: Detail| {
            let site = Site { canvas: spot.canvas(detail), ..self.site(*spot, style) };
            find(spot).is_none_or(|square| square.site != site)
        };
        let in_full = [&wanted.on_screen, &wanted.ahead, &wanted.around].into_iter().flatten().copied();
        let in_full: Vec<Spot> = in_full.filter(|spot| is_unfinished(spot, Detail::Full)).collect();
        if !in_full.is_empty() {
            return self.next_patch(&in_full, MOST_DRAWN_IN_FULL_AT_ONCE, Detail::Full, style);
        }
        let beneath = wanted.beneath_all.iter().copied().filter(|spot| is_unfinished(spot, Detail::Sketch));
        self.next_patch(&beneath.collect::<Vec<_>>(), MOST_SKETCHED_AT_ONCE, Detail::Sketch, style)
    }

    fn next_patch(&self, spots: &[Spot], most: usize, detail: Detail, style: Style) -> Vec<Patch> {
        let patch = patch_around_the_first(spots, most);
        if patch.is_empty() { Vec::new() } else { vec![self.patch(&patch, detail, style)] }
    }

    fn next_picture(&mut self, choice: Choice) -> Option<Order> {
        let is_laid_out = self.camera.size[0] >= 1.0;
        if self.picture.is_being_painted || !is_laid_out {
            return None;
        }
        let canvas = self.picture.shown.as_ref().map(|shown| shown.scene.canvas);
        let canvas = canvas.filter(|canvas| self.still_fits_the_view(canvas));
        let canvas = canvas.unwrap_or_else(|| self.canvas_for_the_view());
        let (scene, tiles) = self.scene(canvas, choice, self.weather_to_show(&canvas, choice));
        let situation = Situation {
            scene,
            wanted: self.wanted(&canvas),
            changes_of_the_stock: [self.stock.pieces.changes(), self.stock.tiles.changes()],
            is_hurried: self.has_no_time_for_detail(),
        };
        if self.picture.had_nothing_to_do_in.as_ref() == Some(&situation) {
            return None;
        }
        let Situation { scene, wanted, is_hurried, .. } = &situation;
        let wanted = wanted.clone().most_urgent_first(&self.camera);
        let stills = self.stills_in_hand(On::Picture, scene);
        let is_weather_new = stills.iter().any(|still| matches!(still, StillInHand::ToPaint(_)));
        let to_draw = self.what_to_draw(&wanted, scene.style, is_weather_new, *is_hurried);
        let is_new = self.picture.shown.as_ref().is_none_or(|shown| shown.scene != *scene);
        if is_new || !to_draw.is_empty() {
            let fields = self.stock.fields.clone();
            return Some(Order { scene: situation.scene, tiles, stills, fields, to_draw });
        }
        self.picture.had_nothing_to_do_in = Some(situation);
        None
    }

    fn seen_from_afar(&self, weather: &WeatherAtHand, layers: Layers) -> Option<WeatherAtHand> {
        let is_here = |readings: &[Reading]| self.stock.count_if_covered(readings, &ATLAS_CANVAS).is_some();
        let time = weather.time();
        let clouds = weather.extra(Element::Clouds).cloned().filter(|clouds| is_here(std::slice::from_ref(clouds)));
        let wind = self.extras(layers, time).into_iter().find(|(element, _)| *element == Element::Wind);
        let wind = wind.and_then(|(wind, time)| {
            let times = [time, self.time_of_the_wind_from_afar(time)];
            let last = self.atlas.weather().find_map(|last| last.extra(wind)).cloned();
            let mut winds = times.map(|time| self.stock.reading(wind, time)).into_iter().chain(last);
            winds.find(|wind| is_here(std::slice::from_ref(wind)))
        });
        let extras = clouds.into_iter().chain(wind).collect();
        is_here(&weather.own).then(|| self.counted(weather.kind, weather.own.clone(), extras, &ATLAS_CANVAS))
    }

    fn next_atlas(&self, choice: Choice) -> Option<Order> {
        if self.picture.shown.is_none() || self.atlas.is_being_painted {
            return None;
        }
        let weather = self.picture.weather().filter_map(|weather| self.seen_from_afar(weather, choice.layers));
        let (scene, tiles) = self.scene(ATLAS_CANVAS, choice, weather.collect());
        if self.atlas.shown.as_ref().is_some_and(|shown| shown.scene == scene) {
            return None;
        }
        let has_no_outlines_as_it_is_enlarged = Finish::PictureWithoutOutlines;
        let site = Site {
            canvas: ATLAS_CANVAS,
            style: scene.style,
            tiles: scene.tiles.clone(),
            finish: has_no_outlines_as_it_is_enlarged,
        };
        let is_drawn = self.atlas.board.find(ATLAS_CANVAS.view).is_some_and(|square| square.site == site);
        let to_draw = (!is_drawn).then(|| Patch { sites: vec![site], tiles: tiles.clone() });
        let stills = self.stills_in_hand(On::Atlas, &scene);
        Some(Order { scene, tiles, stills, fields: self.stock.fields.clone(), to_draw: to_draw.into_iter().collect() })
    }

    fn stills_in_hand(&self, on: On, Scene { canvas, style, weather, .. }: &Scene) -> Vec<StillInHand> {
        let painted: &[Arc<Still>] = self.print(on).shown.as_ref().map_or(&[], |shown| &shown.stills);
        let in_hand = |weather: &WeatherAtHand| {
            if let Some(still) = painted.iter().find(|still| still.is_of(canvas, *style, weather)) {
                return StillInHand::Painted(still.clone());
            }
            let packed = self.pack(weather, canvas);
            StillInHand::ToPaint(StillToPaint { canvas: *canvas, style: *style, weather: weather.clone(), packed })
        };
        weather.iter().map(in_hand).collect()
    }

    fn pack(&self, weather: &WeatherAtHand, canvas: &Canvas) -> Vec<(Element, PackedMoment)> {
        let mut packed: Vec<(Element, PackedMoment)> = Vec::new();
        for Reading { element, frames, .. } in weather.readings() {
            if packed.iter().all(|(known, _)| known != element) {
                packed.extend(self.stock.pieces.gather(frames, canvas).map(|moment| (*element, moment)));
            }
        }
        packed
    }

    fn next_order(&mut self, on: On, choice: Choice) -> Option<Order> {
        match on {
            On::Picture => self.next_picture(choice),
            On::Atlas => self.next_atlas(choice),
        }
    }

    fn print(&self, on: On) -> &Print {
        match on {
            On::Picture => &self.picture,
            On::Atlas => &self.atlas,
        }
    }

    fn print_mut(&mut self, on: On) -> &mut Print {
        match on {
            On::Picture => &mut self.picture,
            On::Atlas => &mut self.atlas,
        }
    }

    fn hang(&mut self, on: On, finished: Finished, layers: Layers) -> IsPageNew {
        let Finished { scene, towns, drawn, stills, unreadable } = finished;
        let has_failed = !unreadable.is_empty();
        for Unreadable { path, why } in unreadable {
            self.stock.pieces.forget(&path);
            self.failed = Some(why);
        }
        let print = self.print_mut(on);
        print.board.put_up(drawn, scene.style);
        print.is_being_painted = false;
        print.had_nothing_to_do_in = None;
        let shown = self.picture.shown.as_ref().map(|shown| &shown.scene);
        let is_page_new = has_failed || (on == On::Picture && shown != Some(&scene));
        if on == On::Picture {
            self.build_the_page_around(&scene, towns.as_deref(), layers);
            let wanted = self.wanted(&scene.canvas).all();
            self.picture.board.keep_what_is_wanted_or_seen_and_some_more(&wanted, &self.camera.screen());
        }
        self.print_mut(on).shown = Some(Shown { scene, stills });
        IsPageNew(is_page_new)
    }

    fn build_the_page_around(&mut self, scene: &Scene, towns: Option<&[Town]>, layers: Layers) {
        let last = self.picture.shown.as_ref().map(|last| &last.scene);
        if last == Some(scene) {
            return;
        }
        let Scene { canvas, style, tiles, .. } = scene;
        let is_on_the_same_ground =
            last.is_some_and(|last| (&last.canvas, &last.style, &last.tiles) == (canvas, style, tiles));
        if self.is_wind_standing(layers) {
            self.breeze.clear();
        }
        if !is_on_the_same_ground {
            let was = self.camera.base;
            self.camera.rebase(canvas.view);
            self.breeze.keep_over_the_ground(was, self.camera.base, self.camera.size);
            let groups = names::spread(&self.camera, canvas, towns);
            self.names.iter_mut().zip(groups).for_each(|(group, towns)| group.towns = towns);
        }
    }
}

impl State {
    pub(super) fn paint_map(&mut self, choice: Choice) -> bool {
        let mut is_page_new = false;
        for on in [On::Picture, On::Atlas] {
            while let Some(order) = self.map.next_order(on, choice) {
                let paints_right_here = self.handle().is_none();
                if paints_right_here {
                    let IsPageNew(is_new) = self.map.hang(on, order.carry_out(), choice.layers);
                    is_page_new |= is_new;
                    continue;
                }
                let hang = move |s: &mut State, finished: Finished, tx: &mut Tx| {
                    let is_page_new = s.map.hang(on, finished, s.settings.map_layers);
                    tx.wake_at(tx.clock());
                    tx.instant();
                    is_page_new
                };
                let has_started = self.in_background_for_the_map("map picture", move || order.carry_out(), hang);
                self.map.print_mut(on).is_being_painted = has_started;
                if !has_started {
                    break;
                }
            }
        }
        is_page_new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Index, Pieces};
    use crate::map_choice::DrawnLike;
    use crate::ui::tests::open_in_a_window;
    use crate::weather::{HOUR, MINUTE};

    fn brings_no_weather(order: &Order) -> bool {
        order.stills.iter().all(|still| matches!(still, StillInHand::Painted(_)))
    }

    #[test]
    fn squares_that_come_while_the_weather_stays_bring_no_weather() {
        for design in ["pixel", "classic"] {
            let mut rt = open_in_a_window(design, "map", (360.0, 800.0));
            rt.update(|s, _| {
                let choice = s.map_choice();
                let canvas = s.map.picture.shown.as_ref().expect("a map").scene.canvas;
                s.map.picture.board = Default::default();
                s.map.picture.had_nothing_to_do_in = None;
                s.map.camera.pan([20.0, 0.0]);
                let order = s.map.next_picture(choice).expect("squares");
                assert!(!order.to_draw.is_empty());
                assert_eq!(order.scene.canvas, canvas, "the finger has not come far");
                assert!(brings_no_weather(&order), "{design}: the weather is there already");
                s.map.camera.jump(View { center: [0.2, 0.4], ..s.map.camera.view });
                let far_away = s.map.next_picture(choice).expect("another picture");
                assert!(!brings_no_weather(&far_away), "{design}: the weather of another place is not known");
            });
        }
    }

    #[test]
    fn the_weather_stays_until_the_weather_of_a_new_list_is_here() {
        for design in ["pixel", "classic"] {
            let mut rt = open_in_a_window(design, "map", (360.0, 800.0));
            rt.update(|s, _| {
                let choice = s.map_choice();
                let shown = |s: &State| {
                    let weather = s.map.picture.weather().next().expect("weather on the map").clone();
                    WeatherAtHand { pieces: 0, ..weather }
                };
                let from_the_old_list = shown(s);
                s.map.stock.index = Index::sample(s.now).with_every_frame_made_anew();
                s.map.camera.jump(View { center: [0.2, 0.4], ..s.map.camera.view });
                while s.paint_map(choice) {}
                assert_eq!(shown(s), from_the_old_list, "{design}");
                assert_eq!(s.map.atlas.weather().next().map(|weather| &weather.own), Some(&from_the_old_list.own));
                s.map.stock.pieces = Pieces::sample(&s.map.stock.index);
                while s.paint_map(choice) {}
                assert_eq!(shown(s).times().collect::<Vec<_>>(), from_the_old_list.times().collect::<Vec<_>>());
                assert_ne!(shown(s), from_the_old_list, "{design}: the new weather is never shown");
            });
        }
    }

    #[test]
    fn another_hour_draws_no_squares() {
        for drawn_like in [DrawnLike::Always("pixel".into()), DrawnLike::Dark] {
            let mut rt = open_in_a_window("pixel", "map", (360.0, 800.0));
            rt.update(|s, _| {
                s.draw_the_map_like(drawn_like.clone());
                s.map.time_unless_latest = Some(s.map.time_shown(s.now) - 6 * HOUR);
                let order = s.map.next_picture(s.map_choice()).expect("the weather of that hour");
                assert!(order.to_draw.is_empty() && !brings_no_weather(&order), "{drawn_like:?}");
            });
        }
    }

    #[test]
    fn a_map_that_plays_paints_only_the_stops_of_its_forecast_and_each_of_them_once() {
        let mut rt = open_in_a_window("pixel", "map", (360.0, 800.0));
        rt.update(|s, tx| {
            s.map.time_unless_latest = Some(s.now + 24 * HOUR);
            s.toggle_play(tx);
            let choice = s.map_choice();
            let stops: Vec<_> = s.map.times().after(s.now).collect();
            let mut painted = 0;
            for minutes in 1..=12 * 60 {
                s.map.time_unless_latest = Some(s.now + 24 * HOUR + minutes * MINUTE);
                while let Some(order) = s.map.next_picture(choice) {
                    painted += order.stills.iter().filter(|still| matches!(still, StillInHand::ToPaint(_))).count();
                    s.map.hang(On::Picture, order.carry_out(), choice.layers);
                }
                assert!(s.map.picture.weather().all(|weather| stops.contains(&weather.time())));
            }
            assert!((3..=6).contains(&painted), "{painted} stills for twelve hours");
        });
    }
}
