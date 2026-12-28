use super::board::{Square, nearest_zoom_that_is_drawn};
use super::camera::Camera;
use super::grid::Grid;
use super::marks::{Inks, dot, pinned, write};
use super::names::Signpost;
use super::page::Layout;
use super::painter::{ATLAS_CANVAS, Shown};
use super::{Map, tape, tracks};
use crate::map::look::Lens;
use crate::map::world::{Canvas, EVERY_COPY_IN_REACH, Point};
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
    let everything = layout.sheet();
    let Some(shown) = &picture.shown else { return everything };
    let has = |layer: Layer| s.settings.map_layers.has(layer, s.map.kind.topic());
    let ground = Ground {
        s,
        layout,
        shown,
        inks: Inks::now(s, shown.scene.style),
        city: s.city_on_map(),
        has_temps: has(Layer::CityTemps) && s.map.has_room_for_city_temps(),
    };
    let overlay = |key: &str, shape: &LiveShape| {
        canvas_live(shape).key(key.to_owned()).absolute(0.0, 0.0).size(layout.width, layout.height)
    };
    let below_the_overlays = match shown.scene.style.lens() {
        Some(lens) => ground.seen_through(lens),
        None => ground.pictures(),
    };
    let overlays = ground
        .moves_with_the_camera("overlays")
        .children(has(Layer::Night).then(|| overlay("night", &s.map.night.shape)))
        .children(has(Layer::Grid).then(|| ground.grid()))
        .children(has(Layer::Wind).then(|| overlay("streaks", &s.map.breeze.shape)))
        .children(s.map.storm_on_card().map(|storm| tracks::track(s, layout, storm, &ground.inks)))
        .children(ground.signs(has(Layer::Labels)))
        .children(ground.city.map(|city| ground.city(city)))
        .children(has(Layer::Tropical).then(|| tracks::marks(s, &ground.inks)).into_iter().flatten());
    s.map.page_laid_out_for.set(Some(camera.view));
    s.map.reveal_what_fits_the_view();
    everything.child(below_the_overlays).child(overlays)
}

struct Ground<'a> {
    s: &'a State,
    layout: &'a Layout,
    shown: &'a Shown,
    inks: Inks,
    city: Option<Point>,
    has_temps: bool,
}

impl Ground<'_> {
    fn camera(&self) -> &Camera {
        &self.s.map.camera
    }

    fn moves_with_the_camera(&self, name: &str) -> El {
        let Camera { scale, offset, .. } = self.camera();
        self.layout.sheet().key(name.to_owned()).origin(0.0, 0.0).live_scale(scale).live_offset(offset)
    }

    fn seen_through(&self, lens: &'static Lens) -> El {
        let Map { dots, picture, atlas, .. } = &self.s.map;
        let space = self.shown.scene.style.space_past_the_poles();
        let shader = dots.seen_through(lens, space);
        let shader = shader.texture(&picture.weather_for_a_lens).texture(&atlas.weather_for_a_lens);
        self.layout.sheet().key("lens").child(self.pictures()).shader(shader)
    }

    fn pictures(&self) -> El {
        self.moves_with_the_camera("ground").child(self.atlas()).children(self.squares())
    }

    fn squares(&self) -> [El; 2] {
        let camera = self.camera();
        let square = |square: &Square| {
            let Canvas { view, size, .. } = square.site.canvas;
            let [left, top] = std::array::from_fn(|i| {
                let middle = (view.center[i] - camera.base.center[i]) * camera.base.zoom;
                (middle - f64::from(size[i]) / 2.0 * camera.base.zoom / view.zoom) as f32 + camera.size[i] / 2.0
            });
            let [width, height] = square.site.canvas.at_zoom(camera.base.zoom).size;
            let [x, y] = view.center;
            let place = el().key(format!("square {x} {y} {}", view.zoom)).absolute(left, top).size(width, height);
            place.pixels(&square.pixels)
        };
        let map = &self.s.map;
        let on_top = nearest_zoom_that_is_drawn(camera.view.zoom);
        let (top, beneath): (Vec<&Square>, Vec<&Square>) =
            map.picture.board.furthest_zoom_first(on_top).partition(|square| square.site.canvas.view.zoom == on_top);
        map.zoom_of_the_squares_on_top.set(on_top);
        let sheet = |name: &str, squares: Vec<&Square>| {
            self.layout.sheet().key(name.to_owned()).children(squares.into_iter().map(square))
        };
        let beneath = sheet("squares beneath", beneath).live_opacity(&map.opacity_of_the_squares_beneath);
        [beneath, sheet("picture", top)]
    }

    fn atlas(&self) -> El {
        let atlas = &self.s.map.atlas;
        let base = self.camera().base;
        let side = base.zoom as f32;
        let [left, top] = [0, 1].map(|i| (-base.center[i] * base.zoom) as f32);
        let copy = |turn: f64, square: &Square| {
            let left = left + self.layout.width / 2.0 + turn as f32 * side;
            el().absolute(left, top + self.layout.height / 2.0).size(side, side).pixels(&square.pixels)
        };
        let world = atlas.board.find(ATLAS_CANVAS.view);
        let copies = world.map(|world| EVERY_COPY_IN_REACH.map(|turn| copy(turn, world)));
        let sheet = self.layout.sheet().key("atlas").live_opacity(&self.s.map.atlas_opacity);
        sheet.children(copies.into_iter().flatten())
    }

    fn grid(&self) -> El {
        let strength = if self.shown.scene.style.is_light() { 0.3 } else { 0.2 };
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
        let kind = self.shown.kind().filter(|kind| kind.is_degrees()).unwrap_or(Kind::Temperature);
        Some(in_words(self.shown.number(kind, at)?, self.s.units()))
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
        let what_the_map_is_about = self.shown.kind().and_then(|kind| self.shown.number(kind, at));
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
