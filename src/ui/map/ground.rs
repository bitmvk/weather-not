use super::board::{Prints, Square, nearest_zoom_that_is_drawn};
use super::camera::Camera;
use super::grid;
use super::lens::WIDTH_OF_A_HALF;
use super::marks::{Inks, dot, pinned, write};
use super::names::Signpost;
use super::page::Layout;
use super::painter::{ATLAS_CANVAS, Shown};
use super::{Map, tape, tracks};
use crate::map::look::Lens;
use crate::map::world::{Edges, Point};
use crate::map::{Kind, Layer, Number};
use crate::ui::app::State;
use crate::units::Units;
use rune::{El, LiveShape, Pixels, canvas, canvas_live, el};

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
        None => {
            let everything = 1.0;
            ground.moves_with_the_camera("ground").children(ground.pictures(everything, |prints| Some(&prints.ground)))
        }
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
    let figures_of_the_grid = has(Layer::Grid).then(|| ground.figures_of_the_grid());
    everything.child(below_the_overlays).child(overlays).children(figures_of_the_grid)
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
        let Map { eyepiece, picture, atlas, camera, .. } = &self.s.map;
        let space = self.shown.scene.style.space_past_the_poles();
        let shader = eyepiece.seen_through(lens, space);
        let shader = shader.texture(&picture.weather_for_a_lens).texture(&atlas.weather_for_a_lens);
        let of_its_own = lens.textures.map_or_else(Vec::new, |textures| textures().to_vec());
        let shader = of_its_own.iter().fold(shader, |shader, texture| shader.texture(texture));
        let [width, height] = [self.layout.width * WIDTH_OF_A_HALF, self.layout.height];
        let half = |name: &str, left: f32, children: Vec<El>| {
            let moves_with_the_camera = el()
                .absolute(0.0, 0.0)
                .size(width, height)
                .origin(0.0, 0.0)
                .live_scale(&camera.scale)
                .live_offset(&eyepiece.offset_of_a_half);
            let half = el().key(name.to_owned()).absolute(left, 0.0).size(width, height).clip_rounded(0.0);
            half.child(moves_with_the_camera.children(children))
        };
        let land = self.pictures(WIDTH_OF_A_HALF, |prints| Some(&prints.ground));
        let streets = self.pictures(WIDTH_OF_A_HALF, |prints| prints.streets.as_ref());
        let both = self.layout.sheet().child(half("land", 0.0, land)).child(half("streets", width, streets));
        self.layout.sheet().key("lens").child(both).shader(shader)
    }

    fn pictures(&self, times_the_width: f32, print: impl Fn(&Prints) -> Option<&Pixels>) -> Vec<El> {
        let Map { camera, picture, atlas, .. } = &self.s.map;
        let on_top = nearest_zoom_that_is_drawn(camera.view.zoom);
        let reach = camera.all_it_can_reach_on_this_page();
        let world = atlas.board.find(ATLAS_CANVAS.view);
        let from_the_lowest = world.into_iter().chain(picture.board.from_the_lowest(on_top));
        let copies = from_the_lowest.flat_map(|square| {
            square.copies_within(&reach).into_iter().map(move |(turn, place)| (square, turn, place))
        });
        copies.flat_map(|(square, turn, place)| self.square(square, turn, place, times_the_width, &print)).collect()
    }

    fn square(
        &self,
        square: &Square,
        turn: f64,
        place: Edges,
        times_the_width: f32,
        print: &impl Fn(&Prints) -> Option<&Pixels>,
    ) -> Vec<El> {
        let camera = self.camera();
        let view = square.site.canvas.view;
        let corner = [place.left, place.top];
        let [left, top] = std::array::from_fn(|i| {
            ((corner[i] - camera.base.center[i]) * camera.base.zoom) as f32 + camera.size[i] / 2.0
        });
        let [width, height] = square.site.canvas.at_zoom(camera.base.zoom).size;
        let [x, y] = view.center;
        let put_up = |name: &str, pixels: &Pixels| {
            let place = el().key(format!("{name} {x} {y} {} {turn}", view.zoom));
            place.absolute(left * times_the_width, top).size(width * times_the_width, height).pixels(pixels)
        };
        let before = square.prints_from_before.as_ref().and_then(print).map(|pixels| put_up("square before", pixels));
        let now = print(&square.prints).map(|pixels| put_up("square", pixels).live_opacity(&square.opacity));
        before.into_iter().chain(now).collect()
    }

    fn grid(&self) -> El {
        let strength = if self.shown.scene.style.is_light() { 0.3 } else { 0.2 };
        let lines = canvas(grid::lines(self.camera(), self.inks.on_ground.ink.alpha(strength)));
        lines.key("grid").absolute(0.0, 0.0).size(self.layout.width, self.layout.height)
    }

    fn figures_of_the_grid(&self) -> El {
        let top = self.layout.top + 2.0;
        let figures = self.s.map.grid.lay_out_figures(self.camera(), top, |at| self.inks.at(at));
        self.layout.sheet().key("figures of the grid").children(figures)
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
        pinned(self.camera().place_on_page(at))
            .key("city")
            .child(dot(24.0, letters.ink.alpha(0.28)))
            .child(dot(13.0, letters.ink))
            .child(dot(7.0, letters.around))
            .children(number.map(|number| write(letters, &number, 19.0, 850.0).absolute(16.0, -12.0)))
    }
}
