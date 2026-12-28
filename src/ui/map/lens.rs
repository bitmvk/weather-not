use super::camera::Camera;
use super::painter::ATLAS_CANVAS;
use crate::map::look::{Lens, rises};
use crate::map::world::Canvas;
use crate::ui::palette::Rgb;
use crate::ui::shader::Parameters;
use rune::{ElementShader, Live};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Grid {
    zoom: f32,
    dots_around_the_world: f32,
    side_of_a_dot: f32,
    split: f32,
    first: [f32; 2],
    inside_the_first: [f32; 2],
}

const DOTS_AROUND_THE_WORLD_AT_HOME: f64 = 4096.0;
const DOTS_START_TO_SPLIT_AFTER: f32 = 0.35;
const DOTS_ARE_SPLIT_AFTER: f32 = 0.65;

impl Grid {
    fn under(camera: &Camera) -> Grid {
        let zoom = camera.view.zoom;
        let doublings_from_home = (zoom / Camera::HOME_ZOOM).log2();
        let dots_around_the_world = DOTS_AROUND_THE_WORLD_AT_HOME * doublings_from_home.floor().exp2();
        let edges = camera.screen().edges();
        let corner = [edges.left, edges.top].map(|edge| edge * dots_around_the_world);
        Grid {
            zoom: zoom as f32,
            dots_around_the_world: dots_around_the_world as f32,
            side_of_a_dot: (zoom / dots_around_the_world) as f32,
            split: rises(
                DOTS_START_TO_SPLIT_AFTER,
                DOTS_ARE_SPLIT_AFTER,
                (doublings_from_home - doublings_from_home.floor()) as f32,
            ),
            first: corner.map(|cell| cell.floor() as f32),
            inside_the_first: corner.map(|cell| (cell - cell.floor()) as f32),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    corner: [f32; 2],
    size: [f32; 2],
}

impl Place {
    fn on_the_screen(camera: &Camera, canvas: &Canvas) -> Place {
        let (edges, screen) = (canvas.edges(), camera.screen().edges());
        let points = |widths_of_the_world: f64| (widths_of_the_world * camera.view.zoom) as f32;
        Place {
            corner: [edges.left - screen.left, edges.top - screen.top].map(points),
            size: [edges.right - edges.left, edges.bottom - edges.top].map(points),
        }
    }
}

struct LivePlace {
    corner: [Live<f32>; 2],
    size: [Live<f32>; 2],
}

impl LivePlace {
    fn new() -> LivePlace {
        let still = || [Live::new(0.0), Live::new(0.0)];
        LivePlace { corner: still(), size: still() }
    }

    fn snap(&self, Place { corner, size }: Place) {
        snap_both(&self.corner, corner);
        snap_both(&self.size, size);
    }
}

pub struct Dots {
    zoom: Live<f32>,
    dots_around_the_world: Live<f32>,
    side_of_a_dot: Live<f32>,
    split: Live<f32>,
    first: [Live<f32>; 2],
    inside_the_first: [Live<f32>; 2],
    weather: LivePlace,
    world: LivePlace,
}

impl Default for Dots {
    fn default() -> Dots {
        let still = || Live::new(0.0);
        Dots {
            zoom: still(),
            dots_around_the_world: still(),
            side_of_a_dot: still(),
            split: still(),
            first: [still(), still()],
            inside_the_first: [still(), still()],
            weather: LivePlace::new(),
            world: LivePlace::new(),
        }
    }
}

fn snap_both(lives: &[Live<f32>; 2], values: [f32; 2]) {
    for (live, value) in lives.iter().zip(values) {
        live.snap(value);
    }
}

impl Dots {
    pub fn follow(&self, camera: &Camera, weather: Option<&Canvas>) {
        let grid = Grid::under(camera);
        self.zoom.snap(grid.zoom);
        self.dots_around_the_world.snap(grid.dots_around_the_world);
        self.side_of_a_dot.snap(grid.side_of_a_dot);
        self.split.snap(grid.split);
        snap_both(&self.first, grid.first);
        snap_both(&self.inside_the_first, grid.inside_the_first);
        self.weather.snap(weather.map(|canvas| Place::on_the_screen(camera, canvas)).unwrap_or_default());
        self.world.snap(Place::on_the_screen(camera, &ATLAS_CANVAS));
    }

    pub fn seen_through(&self, lens: &'static Lens, space_past_the_poles: Rgb) -> ElementShader {
        let colors: Vec<f32> = lens.colors.iter().flat_map(|color| color.0).collect();
        Parameters::default()
            .with_live("ZOOM", &self.zoom)
            .with_live("DOTS_AROUND_THE_WORLD", &self.dots_around_the_world)
            .with_live("SIDE_OF_A_DOT", &self.side_of_a_dot)
            .with_live("SPLIT", &self.split)
            .with_live("FIRST_COLUMN", &self.first[0])
            .with_live("FIRST_ROW", &self.first[1])
            .with_live("INSIDE_THE_FIRST_COLUMN", &self.inside_the_first[0])
            .with_live("INSIDE_THE_FIRST_ROW", &self.inside_the_first[1])
            .with_live("LEFT_OF_THE_WEATHER", &self.weather.corner[0])
            .with_live("TOP_OF_THE_WEATHER", &self.weather.corner[1])
            .with_live("WIDTH_OF_THE_WEATHER", &self.weather.size[0])
            .with_live("HEIGHT_OF_THE_WEATHER", &self.weather.size[1])
            .with_live("LEFT_OF_THE_WORLD", &self.world.corner[0])
            .with_live("TOP_OF_THE_WORLD", &self.world.corner[1])
            .with("SPACE_PAST_THE_POLES", &space_past_the_poles.0)
            .with("FROM_DARK_TO_LIGHT", &colors)
            .of(&lens.source)
            .hide_while_compiling()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::world::View;

    fn camera(zoom: f64) -> Camera {
        let mut camera = Camera::new([0.7, 0.4], 2e6);
        camera.set_size([360.0, 800.0]);
        camera.jump(View { center: [0.7, 0.4], zoom });
        camera
    }

    #[test]
    fn a_dot_split_in_four_is_four_dots_of_the_next_zoom() {
        for doublings in -4..7 {
            let whole = Camera::HOME_ZOOM * f64::from(doublings).exp2();
            let [before, after] = [whole * 0.999_999, whole].map(|zoom| Grid::under(&camera(zoom)));
            assert!((before.side_of_a_dot / 2.0 - after.side_of_a_dot).abs() < 1e-4);
            assert_eq!([before.split, after.split], [1.0, 0.0]);
            assert_eq!(after.dots_around_the_world, 2.0 * before.dots_around_the_world);
        }
    }

    #[test]
    fn dots_at_every_zoom_are_about_as_large_as_at_home() {
        let at_home = Grid::under(&camera(Camera::HOME_ZOOM)).side_of_a_dot;
        for step in -40..70 {
            let grid = Grid::under(&camera(Camera::HOME_ZOOM * (f64::from(step) / 10.0).exp2()));
            let times_split = if grid.split > 0.5 { 2.0 } else { 1.0 };
            let of_home = grid.side_of_a_dot / times_split / at_home;
            assert!((0.7..1.42).contains(&of_home), "{step}: {of_home}");
        }
    }

    #[test]
    fn a_dot_moves_with_the_ground_under_it() {
        let mut camera = camera(Camera::HOME_ZOOM * 1.3);
        let place = |grid: Grid| (grid.first[0] + grid.inside_the_first[0]) * grid.side_of_a_dot;
        let before = Grid::under(&camera);
        camera.pan([-31.0, 0.0]);
        assert!((place(Grid::under(&camera)) - place(before) - 31.0).abs() < 0.01);
    }
}
