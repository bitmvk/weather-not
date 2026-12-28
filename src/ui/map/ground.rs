use super::camera::Camera;
use super::grid;
use super::marks::{Dot, Inks, pinned, write};
use super::names::Signpost;
use super::page::Layout;
use super::painter::Shown;
use super::renderer::{SLOT_OF_THE_GROUND, SLOT_OF_THE_WIND};
use super::{Map, tape, tracks};
use crate::map::world::Point;
use crate::map::{Kind, Layer, Number};
use crate::ui::app::State;
use crate::units::Units;
use rune::{El, canvas, canvas_live};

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
    let beneath_the_wind = ground
        .moves_with_the_camera("beneath the wind")
        .children(has(Layer::Night).then(|| {
            let sheet = canvas_live(&s.map.night.shape).key("night").absolute(0.0, 0.0);
            sheet.size(layout.width, layout.height)
        }))
        .children(has(Layer::Grid).then(|| ground.grid()));
    let above_the_wind = ground
        .moves_with_the_camera("above the wind")
        .children(s.map.storm_on_card().map(|storm| tracks::track(s, layout, storm, &ground.inks)))
        .children(ground.signs(has(Layer::Labels)))
        .children(ground.city.map(|city| ground.city(city)))
        .children(has(Layer::Tropical).then(|| tracks::marks(s, &ground.inks)).into_iter().flatten());
    s.map.page_laid_out_for.set(Some(camera.view));
    s.map.reveal_what_fits_the_view();
    let figures_of_the_grid = has(Layer::Grid).then(|| ground.figures_of_the_grid());
    everything
        .child(layout.sheet().key("ground").effect(SLOT_OF_THE_GROUND))
        .child(beneath_the_wind)
        .children(has(Layer::Wind).then(|| layout.sheet().key("wind").effect(SLOT_OF_THE_WIND)))
        .child(above_the_wind)
        .children(figures_of_the_grid)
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

    fn number(&self, kind: Kind, at: Point) -> Option<Number> {
        self.shown.number(kind, at, self.s.map.head(self.s.now))
    }

    fn temp(&self, at: Point) -> Option<String> {
        if !self.has_temps {
            return None;
        }
        let kind = self.shown.kind().filter(|kind| kind.is_degrees()).unwrap_or(Kind::Temperature);
        Some(in_words(self.number(kind, at)?, self.s.units()))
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
        let what_the_map_is_about = self.shown.kind().and_then(|kind| self.number(kind, at));
        let number = match what_the_map_is_about {
            Some(number) => Some(in_words(number, self.s.units())),
            None => self.temp(at),
        };
        let dots =
            [Dot::new(24.0, letters.ink.alpha(0.28)), Dot::new(13.0, letters.ink), Dot::new(7.0, letters.around)];
        pinned(self.camera().place_on_page(at), &dots)
            .key("city")
            .children(number.map(|number| write(letters, &number, 19.0, 850.0).absolute(16.0, -12.0)))
    }
}
