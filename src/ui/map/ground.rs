use super::camera::Camera;
use super::grid::Grid;
use super::marks::{Inks, dot, pinned, write};
use super::names::Signpost;
use super::page::Layout;
use super::painter::Painted;
use super::{Map, tape, tracks};
use crate::map::world::{EVERY_COPY_IN_REACH, Point};
use crate::map::{Kind, Layer, Number};
use crate::ui::app::State;
use crate::units::Units;
use rune::{El, LiveShape, canvas, canvas_live, el};

fn in_words(number: Number, units: Units) -> String {
    match number {
        Number::Celsius(celsius) => units.temp(celsius),
        Number::Kmh(kmh) => units.wind_with_unit(kmh),
        Number::Percent(percent) => format!("{percent:.0}%"),
    }
}

pub fn view(s: &State, layout: &Layout) -> El {
    let Map { camera, picture, .. } = &s.map;
    let world = layout.sheet().origin(0.0, 0.0).live_scale(&camera.scale).live_offset(&camera.offset);
    let Some(painted) = &picture.painted else { return world };
    let has = |layer: Layer| s.settings.map_layers.has(layer, s.map.kind.topic());
    let ground = Ground {
        s,
        layout,
        painted,
        inks: Inks::now(s, painted.ground.site.style),
        city: s.city_on_map(),
        has_temps: has(Layer::CityTemps) && s.map.has_room_for_city_temps(),
    };
    let overlay = |key: &str, shape: &LiveShape| {
        canvas_live(shape).key(key.to_owned()).absolute(0.0, 0.0).size(layout.width, layout.height)
    };
    let world = world
        .child(ground.atlas())
        .child(ground.picture())
        .children(has(Layer::Night).then(|| overlay("night", &s.map.night.shape)))
        .children(has(Layer::Grid).then(|| ground.grid()))
        .children(has(Layer::Wind).then(|| overlay("streaks", &s.map.breeze.shape)))
        .children(s.map.storm_on_card().map(|storm| tracks::track(s, layout, storm, &ground.inks)))
        .children(ground.signs(has(Layer::Labels)))
        .children(ground.city.map(|city| ground.city(city)))
        .children(has(Layer::Tropical).then(|| tracks::marks(s, &ground.inks)).into_iter().flatten());
    s.map.page_laid_out_for.set(Some(camera.view));
    s.map.opacity_of_what_is_laid_out_for_a_view.snap(1.0);
    world
}

struct Ground<'a> {
    s: &'a State,
    layout: &'a Layout,
    painted: &'a Painted,
    inks: Inks,
    city: Option<Point>,
    has_temps: bool,
}

impl Ground<'_> {
    fn camera(&self) -> &Camera {
        &self.s.map.camera
    }

    fn picture(&self) -> El {
        let [width, height] = self.painted.ground.site.canvas.size;
        el().absolute((self.layout.width - width) / 2.0, (self.layout.height - height) / 2.0)
            .size(width, height)
            .key("picture")
            .pixels(&self.s.map.picture.pixels)
    }

    fn atlas(&self) -> El {
        let atlas = &self.s.map.atlas;
        let base = self.camera().base;
        let side = base.zoom as f32;
        let [left, top] = [0, 1].map(|i| (-base.center[i] * base.zoom) as f32);
        let copy = |turn: f64| {
            let left = left + self.layout.width / 2.0 + turn as f32 * side;
            el().absolute(left, top + self.layout.height / 2.0).size(side, side).pixels(&atlas.pixels)
        };
        let copies = atlas.painted.is_some().then(|| EVERY_COPY_IN_REACH.map(copy));
        let sheet = self.layout.sheet().key("atlas").live_opacity(&self.s.map.atlas_opacity);
        sheet.children(copies.into_iter().flatten())
    }

    fn grid(&self) -> El {
        let strength = if self.painted.ground.site.style.is_light() { 0.3 } else { 0.2 };
        let grid = Grid { camera: self.camera(), top_of_the_figures: self.layout.top + 2.0 };
        let lines = canvas(grid.lines(self.inks.on_ground.ink.alpha(strength))).absolute(0.0, 0.0);
        let figures = self.layout.sheet().live_opacity(&self.s.map.opacity_of_what_is_laid_out_for_a_view);
        self.layout
            .sheet()
            .key("grid")
            .child(lines.size(self.layout.width, self.layout.height))
            .child(figures.children(grid.figures(|at| self.inks.at(at))))
    }

    fn temp(&self, at: Point) -> Option<String> {
        if !self.has_temps {
            return None;
        }
        let kind = self.painted.kind().filter(|kind| kind.is_degrees()).unwrap_or(Kind::Temperature);
        Some(in_words(self.painted.number(kind, at)?, self.s.units()))
    }

    fn signs(&self, are_named: bool) -> Vec<El> {
        let map = &self.s.map;
        let width_of_the_winds = map.storm_on_card().map_or(0.0, |_| tape::WIDTH_OF_STORM_WINDS);
        let signpost = Signpost {
            camera: self.camera(),
            city: self.city.map(|city| self.camera().place_on_page(city)),
            are_named,
            letters: self.inks.on_ground,
            temp: &|town| self.temp(town.at),
            left_edge_of_the_tape: self.layout.width - tape::WIDTH - width_of_the_winds - 12.0,
            height_of_the_tape: self.layout.height_of_the_tape(),
        };
        let signs = if are_named || self.has_temps { signpost.signs(&map.names) } else { Default::default() };
        let sheets = signs.iter().zip(&map.names).enumerate().map(|(i, (signs, group))| {
            let sheet = self.layout.sheet().key(format!("names {i}")).live_opacity(&group.opacity);
            sheet.children(signs.iter().map(|sign| sign.draw(self.camera(), &self.inks)))
        });
        sheets.collect()
    }

    fn city(&self, at: Point) -> El {
        let letters = self.inks.at(at);
        let what_the_map_is_about = self.painted.kind().and_then(|kind| self.painted.number(kind, at));
        let number = match what_the_map_is_about {
            Some(number) => Some(in_words(number, self.s.units())),
            None => self.temp(at),
        };
        pinned(self.camera(), at)
            .key("city")
            .child(dot(24.0, letters.ink.alpha(0.28)))
            .child(dot(13.0, letters.ink))
            .child(dot(7.0, letters.around))
            .children(number.map(|number| write(letters, &number, 19.0, 850.0).absolute(16.0, -12.0)))
    }
}
