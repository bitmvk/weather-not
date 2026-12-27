use super::breeze::Flow;
use super::{Choice, Map, names};
use crate::map::world::{Canvas, Point, View};
use crate::map::{
    Element, Fields, Ground, Kind, Layers, Moment, Number, PackedMoment, Placed, Site, TileId, Unreadable,
};
use crate::ui::app::State;
use crate::units::UnixSeconds;
use rune::{Pixels, Tx};
use std::sync::Arc;

const LARGER_THAN_THE_SCREEN: [f32; 2] = [1.5, 1.3];
const PIXELS_TO_A_POINT: f32 = 2.0;

const SIDE_OF_THE_ATLAS: f32 = 640.0;
pub const ATLAS_CANVAS: Canvas = Canvas {
    view: View { center: [0.5; 2], zoom: SIDE_OF_THE_ATLAS as f64 },
    size: [SIDE_OF_THE_ATLAS; 2],
    scale: 1.5,
};

#[derive(Clone, Debug, PartialEq)]
pub struct WeatherAtHand {
    kind: Kind,
    time: UnixSeconds,
    extras: Vec<(Element, UnixSeconds)>,
    pieces: usize,
}

pub struct Painted {
    pub ground: Arc<Ground>,
    pub flow: Option<Flow>,
    weather: Option<WeatherAtHand>,
    moments: Vec<(Element, Moment)>,
}

impl Painted {
    pub fn kind(&self) -> Option<Kind> {
        self.weather.as_ref().map(|weather| weather.kind)
    }

    pub fn number(&self, kind: Kind, at: Point) -> Option<Number> {
        kind.number(&find_all(&self.moments, kind)?, at)
    }
}

fn find(moments: &[(Element, Moment)], element: Element) -> Option<&Moment> {
    moments.iter().find(|(known, _)| *known == element).map(|(_, moment)| moment)
}

fn find_all(moments: &[(Element, Moment)], kind: Kind) -> Option<Vec<&Moment>> {
    kind.made_of().iter().map(|&element| find(moments, element)).collect()
}

#[derive(Default)]
pub struct Print {
    pub pixels: Pixels,
    pub painted: Option<Painted>,
    is_being_painted: bool,
}

impl Print {
    pub fn is_awaited(&self) -> bool {
        self.is_being_painted || self.painted.is_none()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum On {
    Picture,
    Atlas,
}

struct Order {
    site: Site,
    tiles: Vec<Placed>,
    earlier_ground: Option<Arc<Ground>>,
    weather: Option<WeatherAtHand>,
    packed: Vec<(Element, PackedMoment)>,
    fields: Fields,
}

struct Finished {
    painted: Painted,
    picture: Vec<u8>,
    unreadable: Vec<Unreadable>,
}

impl Order {
    fn carry_out(self) -> Finished {
        let Order { site, tiles, earlier_ground, weather, packed, fields } = self;
        let ground = match earlier_ground {
            Some(same) if same.site == site => same,
            Some(earlier) => Arc::new(Ground::helped_by(&earlier, site, &tiles)),
            None => Arc::new(Ground::new(site, &tiles)),
        };
        let (mut moments, mut unreadable) = (Vec::new(), Vec::new());
        for (element, packed) in packed {
            match fields.unpack(&packed) {
                Ok(moment) => moments.push((element, moment)),
                Err(error) => unreadable.push(error),
            }
        }
        let flow = find(&moments, Element::Wind).map(|wind| Flow::new(&ground.site.canvas, wind));
        let map = weather.as_ref().and_then(|weather| Some((weather.kind, find_all(&moments, weather.kind)?)));
        let clouds = find(&moments, Element::Clouds);
        let picture = ground.paint(map.as_ref().map(|(kind, moments)| (*kind, moments.as_slice())), clouds);
        Finished { painted: Painted { ground, flow, weather, moments }, picture, unreadable }
    }
}

impl Map {
    pub fn canvas_for_the_view(&self) -> Canvas {
        let to_an_even_number = |points: f32| (points / 2.0).round() * 2.0;
        let size = std::array::from_fn(|i| to_an_even_number(self.camera.size[i] * LARGER_THAN_THE_SCREEN[i]));
        Canvas { view: self.camera.view, size, scale: PIXELS_TO_A_POINT }.starting_where_a_drawing_can_start()
    }

    pub(super) fn is_picture_of_the_time_shown(&self, choice: Choice) -> bool {
        let time = self.time_shown(choice.now);
        let weather = self.picture.painted.as_ref().and_then(|painted| painted.weather.as_ref());
        weather.is_some_and(|weather| {
            (weather.kind, weather.time) == (self.kind, time) && weather.extras == self.extras(choice.layers, time)
        })
    }

    fn weather_at_hand(&self, canvas: &Canvas, choice: Choice) -> Option<WeatherAtHand> {
        let time = self.time_shown(choice.now);
        let last = self.picture.painted.as_ref().and_then(|painted| painted.weather.as_ref());
        let mut pieces = 0;
        let mut time_at_hand = |elements: &[Element], time: UnixSeconds, stand_in: Option<UnixSeconds>| {
            [Some(time), stand_in].into_iter().flatten().find(|&time| {
                let count = self.stock.count_if_covered(elements, time, canvas);
                pieces += count.unwrap_or(0);
                count.is_some()
            })
        };
        let last_of_this_kind = last.filter(|last| last.kind == self.kind).map(|last| last.time);
        let painted_time = time_at_hand(self.kind.made_of(), time, last_of_this_kind)?;
        let extras = self.extras(choice.layers, time).into_iter().filter_map(|(element, time)| {
            let last = last.and_then(|last| last.extras.iter().find(|(known, _)| *known == element));
            Some((element, time_at_hand(&[element], time, last.map(|(_, time)| *time))?))
        });
        let extras = extras.collect();
        Some(WeatherAtHand { kind: self.kind, time: painted_time, extras, pieces })
    }

    fn still_fits_the_view(&self, canvas: &Canvas) -> bool {
        let camera = &self.camera;
        let ratio = camera.view.zoom / canvas.view.zoom;
        let is_sharp = if self.fingers.are_zooming || camera.is_moving() {
            (0.75..1.4).contains(&ratio)
        } else {
            (ratio - 1.0).abs() < 0.001
        };
        let is_near = (0..2).all(|i| {
            let moved = (camera.view.center[i] - canvas.view.center[i]).abs() * camera.view.zoom;
            let spare = f64::from((canvas.size[i] - camera.size[i]) / 2.0);
            moved < spare * 0.5
        });
        canvas.size == self.canvas_for_the_view().size && is_sharp && is_near
    }

    fn next_picture(&self, choice: Choice) -> Option<Order> {
        let is_laid_out = self.camera.size[0] >= 1.0;
        if self.picture.is_being_painted || !is_laid_out {
            return None;
        }
        let painted = self.picture.painted.as_ref().map(|painted| painted.ground.site.canvas);
        let canvas = painted.filter(|canvas| self.still_fits_the_view(canvas));
        let canvas = canvas.unwrap_or_else(|| self.canvas_for_the_view());
        let has_outlines = true;
        self.order_if_new(&self.picture, canvas, has_outlines, choice, self.weather_at_hand(&canvas, choice))
    }

    fn next_atlas(&self, choice: Choice) -> Option<Order> {
        let is_moving = self.fingers.are_zooming || self.camera.is_moving() || self.tape.is_moving_by_itself();
        let is_busy = self.picture.is_being_painted || self.atlas.is_being_painted || is_moving;
        if is_busy || !self.is_picture_of_the_time_shown(choice) {
            return None;
        }
        let mut weather = self.weather_at_hand(&ATLAS_CANVAS, choice);
        let shows_from_afar = |element: Element| element == Element::Clouds;
        weather.iter_mut().for_each(|weather| weather.extras.retain(|(element, _)| shows_from_afar(*element)));
        let has_outlines_though_it_is_enlarged = false;
        self.order_if_new(&self.atlas, ATLAS_CANVAS, has_outlines_though_it_is_enlarged, choice, weather)
    }

    fn order_if_new(
        &self,
        print: &Print,
        canvas: Canvas,
        has_outlines: bool,
        choice: Choice,
        weather: Option<WeatherAtHand>,
    ) -> Option<Order> {
        let tiles = self.stock.tiles.best_from_the_coarsest(&TileId::covering(choice.style, &canvas));
        let site = Site { canvas, style: choice.style, tiles: tiles.iter().map(|(id, _)| *id).collect(), has_outlines };
        let painted = print.painted.as_ref();
        if painted.is_some_and(|painted| painted.ground.site == site && painted.weather == weather) {
            return None;
        }
        let packed = weather.as_ref().map_or(Vec::new(), |weather| self.pack(weather, &canvas));
        let earlier_ground = painted.map(|painted| painted.ground.clone());
        Some(Order { site, tiles, earlier_ground, weather, packed, fields: self.stock.fields.clone() })
    }

    fn pack(&self, weather: &WeatherAtHand, canvas: &Canvas) -> Vec<(Element, PackedMoment)> {
        let own = weather.kind.made_of().iter().map(|&element| (element, weather.time));
        let mut packed: Vec<(Element, PackedMoment)> = Vec::new();
        for (element, time) in own.chain(weather.extras.iter().copied()) {
            if packed.iter().all(|(known, _)| *known != element) {
                let frames = self.stock.index.times(element).around(time);
                packed.extend(self.stock.pieces.gather(&frames, canvas).map(|moment| (element, moment)));
            }
        }
        packed
    }

    fn print_mut(&mut self, on: On) -> &mut Print {
        match on {
            On::Picture => &mut self.picture,
            On::Atlas => &mut self.atlas,
        }
    }

    fn hang(&mut self, on: On, finished: Finished, layers: Layers) {
        let Finished { painted, picture, unreadable } = finished;
        for Unreadable { path, why } in unreadable {
            self.stock.pieces.forget(&path);
            self.failed = Some(why);
        }
        if on == On::Picture {
            self.build_the_page_around(&painted.ground, layers);
        }
        let print = self.print_mut(on);
        let [width, height] = painted.ground.site.canvas.pixels();
        print.pixels.set(width, height, picture);
        print.painted = Some(painted);
        print.is_being_painted = false;
    }

    fn build_the_page_around(&mut self, ground: &Arc<Ground>, layers: Layers) {
        let was = self.camera.base;
        self.camera.rebase(ground.site.canvas.view);
        self.breeze.keep_over_the_ground(was, self.camera.base, self.camera.size);
        if self.is_wind_standing(layers) {
            self.breeze.clear();
        }
        let last = self.picture.painted.as_ref();
        if last.is_none_or(|last| !Arc::ptr_eq(&last.ground, ground)) {
            let groups = names::spread(&self.camera, ground);
            self.names.iter_mut().zip(groups).for_each(|(group, towns)| group.towns = towns);
        }
    }
}

impl State {
    pub(super) fn paint_map(&mut self, choice: Choice) -> bool {
        let mut is_page_new = false;
        for on in [On::Picture, On::Atlas] {
            let order = match on {
                On::Picture => self.map.next_picture(choice),
                On::Atlas => self.map.next_atlas(choice),
            };
            let Some(order) = order else { continue };
            let paints_right_here = self.handle().is_none();
            if paints_right_here {
                self.map.hang(on, order.carry_out(), choice.layers);
                is_page_new |= on == On::Picture;
                continue;
            }
            let hang = move |s: &mut State, finished: Finished, tx: &mut Tx| {
                s.map.hang(on, finished, s.settings.map_layers);
                tx.instant();
            };
            let has_started = self.in_background_for_the_map("map picture", move || order.carry_out(), hang);
            self.map.print_mut(on).is_being_painted = has_started;
        }
        is_page_new
    }
}
