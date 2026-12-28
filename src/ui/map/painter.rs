use super::board::{Board, Detail, Painted, Spot, Square, patch_around_the_first, zoom_that_is_drawn_beneath};
use super::breeze::Flow;
use super::camera::Camera;
use super::downloads::Reading;
use super::{Choice, IsPageNew, Map, names};
use crate::map::look::FURTHEST_A_LOOK_SEES_IN_POINTS;
use crate::map::world::{Canvas, Point, View};
use crate::map::{
    Element, Fields, Finish, Ground, Kind, Layers, Moment, Number, PackedMoment, Placed, Site, Style, Texels, TileId,
    Town, Unreadable, each_in_parallel, paint_weather, towns_on,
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

#[derive(Clone, Debug, PartialEq)]
pub struct WeatherAtHand {
    kind: Kind,
    own: Vec<Reading>,
    extras: Vec<Reading>,
}

impl WeatherAtHand {
    fn readings(&self) -> impl Iterator<Item = &Reading> {
        self.own.iter().chain(&self.extras)
    }

    fn times(&self) -> impl Iterator<Item = (Element, UnixSeconds)> {
        self.readings().map(|reading| (reading.element, reading.time))
    }

    fn extra(&self, element: Element) -> Option<&Reading> {
        self.extras.iter().find(|reading| reading.element == element)
    }

    fn painted_on_squares(&self) -> WeatherAtHand {
        let clouds = self.extra(Element::Clouds).cloned();
        WeatherAtHand { kind: self.kind, own: self.own.clone(), extras: clouds.into_iter().collect() }
    }
}

#[derive(Clone, PartialEq)]
pub struct Scene {
    pub canvas: Canvas,
    pub style: Style,
    tiles: Vec<TileId>,
    weather: Option<WeatherAtHand>,
    pieces: usize,
}

impl Scene {
    fn has_the_same_weather_as(&self, other: &Scene) -> bool {
        let weather = |scene: &Scene| (scene.canvas, scene.style, scene.pieces);
        weather(self) == weather(other) && self.weather == other.weather
    }

    fn weather_on_squares(&self) -> Option<WeatherAtHand> {
        let is_seen_through_a_lens = self.style.lens().is_some();
        self.weather.as_ref().filter(|_| !is_seen_through_a_lens).map(WeatherAtHand::painted_on_squares)
    }
}

#[derive(Default)]
struct Readings {
    flow: Option<Flow>,
    moments: Vec<(Element, Moment)>,
}

pub struct Shown {
    pub scene: Scene,
    readings: Readings,
}

impl Shown {
    pub fn kind(&self) -> Option<Kind> {
        self.scene.weather.as_ref().map(|weather| weather.kind)
    }

    pub fn number(&self, kind: Kind, at: Point) -> Option<Number> {
        kind.number(&find_all(&self.readings.moments, kind)?, at)
    }

    pub fn flow(&self) -> Option<&Flow> {
        self.readings.flow.as_ref()
    }
}

fn find(moments: &[(Element, Moment)], element: Element) -> Option<&Moment> {
    moments.iter().find(|(known, _)| *known == element).map(|(_, moment)| moment)
}

fn find_all(moments: &[(Element, Moment)], kind: Kind) -> Option<Vec<&Moment>> {
    kind.made_of().iter().map(|&element| find(moments, element)).collect()
}

#[derive(PartialEq)]
pub struct Situation {
    scene: Scene,
    wanted: Wanted,
    changes_of_the_stock: [usize; 2],
    is_hurried: bool,
    is_playing: bool,
}

#[derive(Default)]
pub struct Print {
    pub board: Board,
    pub shown: Option<Shown>,
    pub weather_for_a_lens: Option<Texels>,
    is_being_painted: bool,
    had_nothing_to_do_in: Option<Situation>,
}

impl Print {
    pub fn is_awaited(&self) -> bool {
        self.is_being_painted || self.shown.is_none()
    }

    fn weather(&self) -> Option<&WeatherAtHand> {
        self.shown.as_ref()?.scene.weather.as_ref()
    }

    fn weather_on_squares(&self) -> Option<WeatherAtHand> {
        self.shown.as_ref()?.scene.weather_on_squares()
    }

    fn shows_the_same(&self, scene: &Scene) -> bool {
        let is_of_the_same_style = self.shown.as_ref().is_some_and(|shown| shown.scene.style == scene.style);
        is_of_the_same_style && self.weather_on_squares() == scene.weather_on_squares()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum On {
    Picture,
    Atlas,
}

struct Patch {
    sites_and_pieces: Vec<(Site, usize)>,
    tiles: Vec<Placed>,
}

struct Order {
    scene: Scene,
    brings_weather: bool,
    tiles: Vec<Placed>,
    packed: Vec<(Element, PackedMoment)>,
    fields: Fields,
    to_draw: Vec<Patch>,
    to_paint_again: Vec<(Arc<Ground>, usize)>,
}

struct Weather {
    readings: Readings,
    for_a_lens: Option<Texels>,
}

struct Finished {
    scene: Scene,
    towns: Option<Vec<Town>>,
    painted: Vec<Painted>,
    weather: Option<Weather>,
    unreadable: Vec<Unreadable>,
}

fn canvas_of_the_weather_for_a_lens(canvas: &Canvas) -> Canvas {
    const PIXELS_TO_A_POINT: f32 = 1.0;
    Canvas { scale: PIXELS_TO_A_POINT, ..*canvas }
}

impl Order {
    fn carry_out(self) -> Finished {
        let Order { scene, brings_weather, tiles, packed, fields, to_draw, to_paint_again: mut grounds } = self;
        for Patch { sites_and_pieces, tiles } in to_draw {
            let (sites, pieces): (Vec<Site>, Vec<usize>) = sites_and_pieces.into_iter().unzip();
            grounds.extend(Ground::drawn_at_once(sites, &tiles).into_iter().map(Arc::new).zip(pieces));
        }
        let (mut moments, mut unreadable) = (Vec::new(), Vec::new());
        for (element, packed) in packed {
            match fields.unpack(&packed) {
                Ok(moment) => moments.push((element, moment)),
                Err(error) => unreadable.push(error),
            }
        }
        let map = scene.weather.as_ref().and_then(|weather| Some((weather.kind, find_all(&moments, weather.kind)?)));
        let map = map.as_ref().map(|(kind, moments)| (*kind, moments.as_slice()));
        let clouds = find(&moments, Element::Clouds);
        let painted = each_in_parallel(&grounds, |(ground, pieces)| Painted {
            ground: ground.clone(),
            pieces: *pieces,
            picture: ground.paint(map, clouds),
        });
        let for_a_lens = scene
            .style
            .lens()
            .filter(|_| brings_weather)
            .map(|_| paint_weather(&canvas_of_the_weather_for_a_lens(&scene.canvas), scene.style, map, clouds));
        let weather = brings_weather.then(|| {
            let flow = find(&moments, Element::Wind).map(|wind| Flow::new(&scene.canvas, wind));
            Weather { readings: Readings { flow, moments }, for_a_lens }
        });
        Finished { towns: towns_on(&tiles), scene, painted, weather, unreadable }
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
    pub(super) fn times_painted(&self) -> [Option<UnixSeconds>; 2] {
        [&self.picture, &self.atlas].map(|print| print.weather()?.own.first().map(|own| own.time))
    }

    pub(super) fn is_picture_of_the_time_shown(&self, choice: Choice) -> bool {
        let time = self.time_shown(choice.now);
        self.picture.weather().is_some_and(|weather| {
            let own = self.kind.made_of().iter().map(|&element| (element, time));
            weather.kind == self.kind && weather.times().eq(own.chain(self.extras(choice.layers, time)))
        })
    }

    fn weather_at_hand(&self, canvas: &Canvas, choice: Choice) -> Option<WeatherAtHand> {
        let last = self.picture.weather();
        let last_of_this_kind = last.filter(|last| last.kind == self.kind).map(|last| last.own.clone());
        let time = self.time_shown(choice.now);
        let own = self.kind.made_of().iter().map(|&element| self.stock.reading(element, time)).collect();
        let own = self.at_hand_or_else(own, last_of_this_kind, canvas)?;
        let extras = self.extras(choice.layers, time).into_iter().filter_map(|(element, time)| {
            let last = last.and_then(|last| last.extra(element)).map(|last| vec![last.clone()]);
            self.at_hand_or_else(vec![self.stock.reading(element, time)], last, canvas)
        });
        let extras = extras.flatten().collect();
        Some(WeatherAtHand { kind: self.kind, own, extras })
    }

    fn at_hand_or_else(
        &self,
        wanted: Vec<Reading>,
        last: Option<Vec<Reading>>,
        canvas: &Canvas,
    ) -> Option<Vec<Reading>> {
        let pieces_of = |readings: &Vec<Reading>| self.stock.count_if_covered(readings, canvas);
        let is_of_the_same_times =
            |last: &Vec<Reading>| last.iter().map(|reading| reading.time).eq(wanted.iter().map(|reading| reading.time));
        let Some(pieces) = pieces_of(&wanted) else { return last.filter(|last| pieces_of(last).is_some()) };
        let is_sharper = |last: &Vec<Reading>| is_of_the_same_times(last) && pieces_of(last) > Some(pieces);
        Some(last.filter(is_sharper).unwrap_or(wanted))
    }

    fn pieces_at_hand<'a>(&self, readings: impl Iterator<Item = &'a Reading>, canvas: &Canvas) -> usize {
        readings.filter_map(|reading| self.stock.count_if_covered(std::slice::from_ref(reading), canvas)).sum()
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

    fn scene(&self, canvas: Canvas, choice: Choice, weather: Option<WeatherAtHand>) -> (Scene, Vec<Placed>) {
        let tiles = self.stock.tiles.best_from_the_coarsest(&TileId::covering(choice.style, &canvas));
        let ids = tiles.iter().map(|(id, _)| *id).collect();
        let pieces = self.pieces_at_hand(weather.iter().flat_map(WeatherAtHand::readings), &canvas);
        (Scene { canvas, style: choice.style, tiles: ids, weather, pieces }, tiles)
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

    fn pieces_on_a_square(&self, square: &Canvas, scene: &Scene) -> usize {
        let weather = scene.weather_on_squares();
        self.pieces_at_hand(weather.iter().flat_map(WeatherAtHand::readings), &square.at_zoom(scene.canvas.view.zoom))
    }

    fn patch(&self, spots: &[Spot], detail: Detail, scene: &Scene) -> Patch {
        let site = |&spot: &Spot| {
            let site = self.site(spot, scene.style);
            let pieces = self.pieces_on_a_square(&site.canvas, scene);
            (Site { canvas: spot.canvas(detail), ..site }, pieces)
        };
        let sites_and_pieces: Vec<(Site, usize)> = spots.iter().map(site).collect();
        let mut ids: Vec<TileId> = Vec::new();
        for id in sites_and_pieces.iter().flat_map(|(site, _)| &site.tiles) {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
        Patch { sites_and_pieces, tiles: self.stock.tiles.best_from_the_coarsest(&ids) }
    }

    fn patches(&self, mut spots: Vec<Spot>, detail: Detail, scene: &Scene) -> Vec<Patch> {
        let mut patches = Vec::new();
        while !spots.is_empty() {
            let patch = patch_around_the_first(&spots, usize::MAX);
            spots.retain(|spot| !patch.contains(spot));
            patches.push(self.patch(&patch, detail, scene));
        }
        patches
    }

    fn has_no_time_for_detail(&self) -> bool {
        const POINTS_A_SECOND_WITH_NO_TIME_FOR_DETAIL: f64 = 600.0;
        let camera = &self.camera;
        let is_fast = camera.points_a_second() > POINTS_A_SECOND_WITH_NO_TIME_FOR_DETAIL;
        self.fingers.are_zooming || camera.is_approaching() || is_fast
    }

    fn what_to_draw(&self, wanted: &Wanted, scene: &Scene, is_hurried: bool) -> Vec<Patch> {
        const MOST_SKETCHED_AT_ONCE: usize = 24;
        const MOST_DRAWN_IN_FULL_AT_ONCE: usize = 8;
        let shows_the_same = self.picture.shows_the_same(scene);
        let is_usable = |square: &&Square| {
            let is_shown = shows_the_same && !square.shows_other_weather;
            is_shown || (square.ground.is_some() && square.site.style == scene.style)
        };
        let find = |spot: &Spot| self.picture.board.find(spot.view()).filter(is_usable);
        let missing = |spots: &[Spot]| spots.iter().copied().filter(|spot| find(spot).is_none()).collect::<Vec<_>>();
        let missing_beneath = missing(&wanted.beneath_the_screen);
        let missing_on_screen = missing(&wanted.on_screen);
        if shows_the_same && !missing_on_screen.is_empty() && !missing_beneath.is_empty() {
            return self.patches(missing_beneath, Detail::Sketch, scene);
        }
        if !missing_on_screen.is_empty() {
            return self.patches(missing_on_screen, Detail::Sketch, scene);
        }
        if !shows_the_same {
            return Vec::new();
        }
        if is_hurried {
            let missing_ahead = if missing_beneath.is_empty() { missing(&wanted.ahead) } else { missing_beneath };
            return self.next_patch(&missing_ahead, MOST_SKETCHED_AT_ONCE, Detail::Sketch, scene);
        }
        let is_unfinished = |spot: &Spot, detail: Detail| {
            let site = Site { canvas: spot.canvas(detail), ..self.site(*spot, scene.style) };
            find(spot).is_none_or(|square| square.site != site)
        };
        let in_full = [&wanted.on_screen, &wanted.ahead, &wanted.around].into_iter().flatten().copied();
        let in_full: Vec<Spot> = in_full.filter(|spot| is_unfinished(spot, Detail::Full)).collect();
        if !in_full.is_empty() {
            return self.next_patch(&in_full, MOST_DRAWN_IN_FULL_AT_ONCE, Detail::Full, scene);
        }
        let beneath = wanted.beneath_all.iter().copied().filter(|spot| is_unfinished(spot, Detail::Sketch));
        self.next_patch(&beneath.collect::<Vec<_>>(), MOST_SKETCHED_AT_ONCE, Detail::Sketch, scene)
    }

    fn next_patch(&self, spots: &[Spot], most: usize, detail: Detail, scene: &Scene) -> Vec<Patch> {
        let patch = patch_around_the_first(spots, most);
        if patch.is_empty() { Vec::new() } else { vec![self.patch(&patch, detail, scene)] }
    }

    fn what_to_paint_again(&self, wanted: &Wanted, scene: &Scene, drawn: &[Patch]) -> Vec<(Arc<Ground>, usize)> {
        let is_drawn_anew = |view: View| {
            let mut sites = drawn.iter().flat_map(|patch| &patch.sites_and_pieces);
            sites.any(|(site, _)| site.canvas.view == view)
        };
        let is_other_weather = self.picture.weather_on_squares() != scene.weather_on_squares();
        let again = |spots: &[Spot]| -> Vec<(Arc<Ground>, usize)> {
            let views = spots.iter().map(|spot| spot.view()).filter(|view| !is_drawn_anew(*view));
            let squares = views.filter_map(|view| self.picture.board.find(view)).filter_map(|square| {
                let pieces = self.pieces_on_a_square(&square.site.canvas, scene);
                let is_out_of_date = is_other_weather || square.shows_other_weather || square.pieces != pieces;
                let ground = square.ground.clone().filter(|ground| ground.site.style == scene.style);
                Some((ground.filter(|_| is_out_of_date)?, pieces))
            });
            squares.collect()
        };
        let on_screen = again(&wanted.on_screen);
        let has_no_time_for_the_rest = is_other_weather || self.tape.is_playing();
        if has_no_time_for_the_rest || !on_screen.is_empty() { on_screen } else { again(&wanted.all()) }
    }

    fn next_picture(&mut self, choice: Choice) -> Option<Order> {
        let is_laid_out = self.camera.size[0] >= 1.0;
        if self.picture.is_being_painted || !is_laid_out {
            return None;
        }
        let canvas = self.picture.shown.as_ref().map(|shown| shown.scene.canvas);
        let canvas = canvas.filter(|canvas| self.still_fits_the_view(canvas));
        let canvas = canvas.unwrap_or_else(|| self.canvas_for_the_view());
        let (scene, tiles) = self.scene(canvas, choice, self.weather_at_hand(&canvas, choice));
        let situation = Situation {
            scene,
            wanted: self.wanted(&canvas),
            changes_of_the_stock: [self.stock.pieces.changes(), self.stock.tiles.changes()],
            is_hurried: self.has_no_time_for_detail(),
            is_playing: self.tape.is_playing(),
        };
        if self.picture.had_nothing_to_do_in.as_ref() == Some(&situation) {
            return None;
        }
        let Situation { scene, wanted, is_hurried, .. } = &situation;
        let wanted = wanted.clone().most_urgent_first(&self.camera);
        let to_draw = self.what_to_draw(&wanted, scene, *is_hurried);
        let to_paint_again = self.what_to_paint_again(&wanted, scene, &to_draw);
        let is_new = self.picture.shown.as_ref().is_none_or(|shown| shown.scene != *scene);
        if is_new || !to_draw.is_empty() || !to_paint_again.is_empty() {
            return Some(self.order(On::Picture, situation.scene, tiles, to_draw, to_paint_again));
        }
        self.picture.had_nothing_to_do_in = Some(situation);
        None
    }

    fn weather_of_the_picture_from_afar(&self, layers: Layers) -> Option<WeatherAtHand> {
        let weather = self.picture.weather()?;
        let is_here = |readings: &[Reading]| self.stock.count_if_covered(readings, &ATLAS_CANVAS).is_some();
        let time = weather.own.first()?.time;
        let clouds = weather.extra(Element::Clouds).cloned().filter(|clouds| is_here(std::slice::from_ref(clouds)));
        let wind = self.extras(layers, time).into_iter().find(|(element, _)| *element == Element::Wind);
        let wind = wind.and_then(|(wind, time)| {
            let times = [time, self.time_of_the_wind_from_afar(time)];
            let last = self.atlas.weather().and_then(|last| last.extra(wind)).cloned();
            let mut winds = times.map(|time| self.stock.reading(wind, time)).into_iter().chain(last);
            winds.find(|wind| is_here(std::slice::from_ref(wind)))
        });
        let extras = clouds.into_iter().chain(wind).collect();
        is_here(&weather.own).then(|| WeatherAtHand { kind: weather.kind, own: weather.own.clone(), extras })
    }

    fn next_atlas(&self, choice: Choice) -> Option<Order> {
        if self.picture.shown.is_none() || self.atlas.is_being_painted {
            return None;
        }
        let (scene, tiles) = self.scene(ATLAS_CANVAS, choice, self.weather_of_the_picture_from_afar(choice.layers));
        let shown = self.atlas.shown.as_ref().map(|shown| &shown.scene);
        if shown == Some(&scene) {
            return None;
        }
        let has_no_outlines_as_it_is_enlarged = Finish::PictureWithoutOutlines;
        let site = Site {
            canvas: ATLAS_CANVAS,
            style: scene.style,
            tiles: scene.tiles.clone(),
            finish: has_no_outlines_as_it_is_enlarged,
        };
        let square = self.atlas.board.find(ATLAS_CANVAS.view).filter(|square| square.site == site);
        let ground = square.and_then(|square| Some((square, square.ground.clone()?)));
        let pieces = self.pieces_on_a_square(&ATLAS_CANVAS, &scene);
        let (to_draw, to_paint_again) = match ground {
            Some((square, ground)) => {
                let is_other_weather = self.atlas.weather_on_squares() != scene.weather_on_squares();
                let is_out_of_date = is_other_weather || square.pieces != pieces;
                (Vec::new(), is_out_of_date.then_some((ground, pieces)).into_iter().collect())
            }
            None => (vec![Patch { sites_and_pieces: vec![(site, pieces)], tiles: tiles.clone() }], Vec::new()),
        };
        Some(self.order(On::Atlas, scene, tiles, to_draw, to_paint_again))
    }

    fn order(
        &self,
        on: On,
        scene: Scene,
        tiles: Vec<Placed>,
        to_draw: Vec<Patch>,
        to_paint_again: Vec<(Arc<Ground>, usize)>,
    ) -> Order {
        let shown = self.print(on).shown.as_ref();
        let is_weather_shown = shown.is_some_and(|shown| shown.scene.has_the_same_weather_as(&scene));
        let brings_weather = !is_weather_shown || scene.weather_on_squares().is_some();
        let weather = scene.weather.as_ref().filter(|_| brings_weather);
        let packed = weather.map_or(Vec::new(), |weather| self.pack(weather, &scene.canvas));
        Order { scene, brings_weather, tiles, packed, fields: self.stock.fields.clone(), to_draw, to_paint_again }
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
        let Finished { scene, towns, painted, weather, unreadable } = finished;
        let has_failed = !unreadable.is_empty();
        for Unreadable { path, why } in unreadable {
            self.stock.pieces.forget(&path);
            self.failed = Some(why);
        }
        let print = self.print_mut(on);
        let is_other_weather = print.weather_on_squares() != scene.weather_on_squares();
        print.board.put_up(painted, scene.style, is_other_weather);
        print.is_being_painted = false;
        print.had_nothing_to_do_in = None;
        let shown = self.picture.shown.as_ref().map(|shown| &shown.scene);
        let is_page_new = has_failed || (on == On::Picture && shown != Some(&scene));
        if on == On::Picture {
            self.build_the_page_around(&scene, towns.as_deref(), layers);
            let wanted = self.wanted(&scene.canvas).all();
            self.picture.board.keep_what_is_wanted_or_seen_and_some_more(&wanted, &self.camera.screen());
        }
        let print = self.print_mut(on);
        let readings = match weather {
            Some(Weather { readings, for_a_lens }) => {
                print.weather_for_a_lens = for_a_lens;
                readings
            }
            None => print.shown.take().expect("weather that is not brought is shown already").readings,
        };
        print.shown = Some(Shown { scene, readings });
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
    use crate::map::world::View;
    use crate::map::{Index, Pieces};
    use crate::ui::app::State;
    use crate::ui::tests::open_in_a_window;
    use crate::weather::HOUR;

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
                assert!(!order.brings_weather && order.packed.is_empty(), "{design}: the weather is there already");
                s.map.camera.jump(View { center: [0.2, 0.4], ..s.map.camera.view });
                let far_away = s.map.next_picture(choice).expect("another picture");
                assert!(far_away.brings_weather, "{design}: the weather of another place is not known");
            });
        }
    }

    #[test]
    fn the_weather_stays_until_the_weather_of_a_new_list_is_here() {
        for design in ["pixel", "classic"] {
            let mut rt = open_in_a_window(design, "map", (360.0, 800.0));
            rt.update(|s, _| {
                let choice = s.map_choice();
                let shown = |s: &State| s.map.picture.weather().expect("weather on the map").clone();
                let from_the_old_list = shown(s);
                s.map.stock.index = Index::sample(s.now).with_every_frame_made_anew();
                s.map.camera.jump(View { center: [0.2, 0.4], ..s.map.camera.view });
                while s.paint_map(choice) {}
                assert_eq!(shown(s), from_the_old_list, "{design}");
                assert_eq!(s.map.atlas.weather().map(|weather| &weather.own), Some(&from_the_old_list.own));
                s.map.stock.pieces = Pieces::sample(&s.map.stock.index);
                while s.paint_map(choice) {}
                assert_eq!(shown(s).times().collect::<Vec<_>>(), from_the_old_list.times().collect::<Vec<_>>());
                assert_ne!(shown(s), from_the_old_list, "{design}: the new weather is never shown");
            });
        }
    }

    #[test]
    fn another_hour_seen_through_a_lens_paints_no_squares() {
        let mut rt = open_in_a_window("pixel", "map", (360.0, 800.0));
        rt.update(|s, _| {
            s.map.time_unless_latest = Some(s.map.time_shown(s.now) - 6 * HOUR);
            let order = s.map.next_picture(s.map_choice()).expect("the weather of that hour");
            assert!(order.to_draw.is_empty(), "squares are drawn");
            assert!(order.to_paint_again.is_empty(), "squares are painted again");
        });
    }
}
