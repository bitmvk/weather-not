use super::camera::Camera;
use super::painter::ATLAS_CANVAS;
use crate::interpolation::smoothstep;
use crate::map::ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR;
use crate::map::look::Lens;
use crate::map::world::Canvas;
use crate::ui::palette::Rgb;
use crate::ui::shader::Parameters;
use rune::{ElementShader, Live};

pub const WIDTH_OF_A_HALF: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pattern {
    grown: f32,
    at_the_corner: [f32; 2],
    at_the_corner_once_twice_as_fine: [f32; 2],
    becomes_twice_as_fine: f32,
}

impl Pattern {
    fn under(camera: &Camera) -> Pattern {
        const POINTS_UNTIL_IT_STARTS_AGAIN: f64 = 7.0 * Camera::HOME_ZOOM;
        const STARTS_TO_CHANGE_AFTER: f32 = 0.35;
        const HAS_CHANGED_AFTER: f32 = 0.65;
        let doublings_from_home = (camera.view.zoom / Camera::HOME_ZOOM).log2();
        let whole_doublings = doublings_from_home.floor();
        let left_over = (doublings_from_home - whole_doublings) as f32;
        let edges = camera.screen().edges();
        let corner = [edges.left + camera.turns_around_the_world, edges.top];
        let at_the_corner = |doublings: f64| {
            let points_around_the_world = Camera::HOME_ZOOM * doublings.exp2();
            corner.map(|edge| (edge * points_around_the_world).rem_euclid(POINTS_UNTIL_IT_STARTS_AGAIN) as f32)
        };
        let changed = (left_over - STARTS_TO_CHANGE_AFTER) / (HAS_CHANGED_AFTER - STARTS_TO_CHANGE_AFTER);
        Pattern {
            grown: left_over.exp2(),
            at_the_corner: at_the_corner(whole_doublings),
            at_the_corner_once_twice_as_fine: at_the_corner(whole_doublings + 1.0),
            becomes_twice_as_fine: smoothstep(changed.clamp(0.0, 1.0)),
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
        let nearest = canvas.copy_nearest_to(camera.view.center[0]);
        let (edges, screen) = (nearest.edges(), camera.screen().edges());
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

pub struct Eyepiece {
    pub offset_of_a_half: Live<[f32; 2]>,
    zoom: Live<f32>,
    grown: Live<f32>,
    at_the_corner: [Live<f32>; 2],
    at_the_corner_once_twice_as_fine: [Live<f32>; 2],
    becomes_twice_as_fine: Live<f32>,
    weather: LivePlace,
    world: LivePlace,
}

impl Default for Eyepiece {
    fn default() -> Eyepiece {
        let still = || Live::new(0.0);
        Eyepiece {
            offset_of_a_half: Live::new([0.0; 2]),
            zoom: still(),
            grown: still(),
            at_the_corner: [still(), still()],
            at_the_corner_once_twice_as_fine: [still(), still()],
            becomes_twice_as_fine: still(),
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

impl Eyepiece {
    pub fn follow(&self, camera: &Camera, weather: Option<&Canvas>) {
        let pattern = Pattern::under(camera);
        let [across, down] = camera.offset.get();
        self.offset_of_a_half.snap([across * WIDTH_OF_A_HALF, down]);
        self.zoom.snap(camera.view.zoom as f32);
        self.grown.snap(pattern.grown);
        snap_both(&self.at_the_corner, pattern.at_the_corner);
        snap_both(&self.at_the_corner_once_twice_as_fine, pattern.at_the_corner_once_twice_as_fine);
        self.becomes_twice_as_fine.snap(pattern.becomes_twice_as_fine);
        self.weather.snap(weather.map(|canvas| Place::on_the_screen(camera, canvas)).unwrap_or_default());
        self.world.snap(Place::on_the_screen(camera, &ATLAS_CANVAS));
    }

    pub fn seen_through(&self, lens: &'static Lens, space_past_the_poles: Rgb) -> ElementShader {
        let streets = ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR;
        let parameters = Parameters::default()
            .with_live("ZOOM", &self.zoom)
            .with_live("GROWN", &self.grown)
            .with_live("LEFT_OF_THE_PATTERN", &self.at_the_corner[0])
            .with_live("TOP_OF_THE_PATTERN", &self.at_the_corner[1])
            .with_live("LEFT_ONCE_TWICE_AS_FINE", &self.at_the_corner_once_twice_as_fine[0])
            .with_live("TOP_ONCE_TWICE_AS_FINE", &self.at_the_corner_once_twice_as_fine[1])
            .with_live("BECOMES_TWICE_AS_FINE", &self.becomes_twice_as_fine)
            .with_live("LEFT_OF_THE_WEATHER", &self.weather.corner[0])
            .with_live("TOP_OF_THE_WEATHER", &self.weather.corner[1])
            .with_live("WIDTH_OF_THE_WEATHER", &self.weather.size[0])
            .with_live("HEIGHT_OF_THE_WEATHER", &self.weather.size[1])
            .with_live("LEFT_OF_THE_WORLD", &self.world.corner[0])
            .with_live("TOP_OF_THE_WORLD", &self.world.corner[1])
            .with("ZOOMS_WHERE_STREETS_APPEAR", &[streets.start as f32, streets.end as f32])
            .with("SPACE_PAST_THE_POLES", &space_past_the_poles.0);
        let parameters = lens.colors.iter().fold(parameters, |all, (name, color)| all.with(name, &color.0));
        let parameters = lens.numbers.iter().fold(parameters, |all, (name, number)| all.with(name, &[*number]));
        parameters.of(lens.source).hide_while_compiling()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::world::View;
    use std::ops::Range;

    fn camera(zoom: f64) -> Camera {
        let mut camera = Camera::new([0.7, 0.4], 2e6);
        camera.set_size([360.0, 800.0]);
        camera.jump(View { center: [0.7, 0.4], zoom });
        camera
    }

    #[test]
    fn a_pattern_twice_as_fine_is_the_pattern_of_the_next_zoom() {
        for doublings in -4..7 {
            let whole = Camera::HOME_ZOOM * f64::from(doublings).exp2();
            let [before, after] = [whole * 0.999_999, whole].map(|zoom| Pattern::under(&camera(zoom)));
            assert!((before.grown / 2.0 - after.grown).abs() < 1e-4);
            assert_eq!([before.becomes_twice_as_fine, after.becomes_twice_as_fine], [1.0, 0.0]);
            for (before, after) in before.at_the_corner_once_twice_as_fine.iter().zip(after.at_the_corner) {
                assert!((before - after).abs() < 0.1, "{before} {after}");
            }
        }
    }

    #[test]
    fn a_pattern_at_every_zoom_is_about_as_large_as_at_home() {
        for step in -40..70 {
            let pattern = Pattern::under(&camera(Camera::HOME_ZOOM * (f64::from(step) / 10.0).exp2()));
            let times_finer = if pattern.becomes_twice_as_fine > 0.5 { 2.0 } else { 1.0 };
            assert!((0.7..1.42).contains(&(pattern.grown / times_finer)), "{step}: {pattern:?}");
        }
    }

    #[test]
    fn a_pattern_stands_still_while_the_streets_appear() {
        let Range { start, end } = ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR;
        for step in 0..=100 {
            let zoom = start * (end / start).powf(f64::from(step) / 100.0);
            let part = Pattern::under(&camera(zoom)).becomes_twice_as_fine;
            assert!(part <= 0.0 || part >= 1.0, "{zoom}: {part}");
        }
    }

    #[test]
    fn a_pattern_moves_with_the_ground_under_it() {
        let mut camera = camera(Camera::HOME_ZOOM * 1.3);
        let before = Pattern::under(&camera);
        camera.pan([-31.0, 0.0]);
        let now = Pattern::under(&camera);
        assert!(((now.at_the_corner[0] - before.at_the_corner[0]) * now.grown - 31.0).abs() < 0.01);
    }

    #[test]
    fn a_pattern_goes_on_over_the_date_line() {
        let mut camera = camera(Camera::HOME_ZOOM);
        camera.jump(View { center: [0.99, 0.4], zoom: Camera::HOME_ZOOM });
        camera.pan([-200.0, 0.0]);
        let before = Pattern::under(&camera);
        camera.rebase(camera.view);
        assert!(camera.view.center[0] < 0.1);
        let now = Pattern::under(&camera);
        assert!((now.at_the_corner[0] - before.at_the_corner[0]).abs() < 0.01, "{before:?} {now:?}");
    }
}
