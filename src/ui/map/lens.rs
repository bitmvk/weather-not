use super::camera::Camera;
use super::painter::ATLAS_CANVAS;
use crate::interpolation::smoothstep;
use crate::map::world::Canvas;
use crate::map::{Style, ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR};
use crate::ui::shader::{Parameters, Source};

static A_PICTURE_AS_IT_IS: Source = Source::new(include_str!("picture.wgsl"), &[]);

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

#[derive(Clone, Copy, Debug, PartialEq)]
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

pub fn source(style: Style) -> &'static Source {
    style.lens().map_or(&A_PICTURE_AS_IT_IS, |lens| lens.source)
}

pub struct PartsOfTheNextWeather {
    pub around_the_screen: f32,
    pub of_the_world: f32,
}

pub fn parameters(style: Style, camera: &Camera, weather: &Canvas, next: PartsOfTheNextWeather) -> Parameters {
    let pattern = Pattern::under(camera);
    let weather = Place::on_the_screen(camera, weather);
    let world = Place::on_the_screen(camera, &ATLAS_CANVAS);
    let streets = ZOOMS_WHERE_THE_STREETS_OF_A_DESIGN_APPEAR;
    let parameters = Parameters::default()
        .with("ZOOM", &[camera.view.zoom as f32])
        .with("GROWN", &[pattern.grown])
        .with("CORNER_OF_THE_PATTERN", &pattern.at_the_corner)
        .with("CORNER_ONCE_TWICE_AS_FINE", &pattern.at_the_corner_once_twice_as_fine)
        .with("BECOMES_TWICE_AS_FINE", &[pattern.becomes_twice_as_fine])
        .with("CORNER_OF_THE_WEATHER", &weather.corner)
        .with("SIZE_OF_THE_WEATHER", &weather.size)
        .with("PART_OF_THE_NEXT_WEATHER", &[next.around_the_screen])
        .with("PART_OF_THE_NEXT_WEATHER_OF_THE_WORLD", &[next.of_the_world])
        .with("CORNER_OF_THE_WORLD", &world.corner)
        .with("ZOOMS_WHERE_STREETS_APPEAR", &[streets.start as f32, streets.end as f32])
        .with("SPACE_PAST_THE_POLES", &style.space_past_the_poles().0);
    let parameters = style.coasts_and_borders().into_iter().fold(parameters, |all, (ink, strength)| {
        all.with("INK_OF_THE_LINES", &ink.0).with("STRENGTH_OF_THE_LINES", &[strength])
    });
    let Some(lens) = style.lens() else { return parameters };
    let parameters = lens.colors.iter().fold(parameters, |all, (name, color)| all.with(name, &color.0));
    lens.numbers.iter().fold(parameters, |all, (name, number)| all.with(name, &[*number]))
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
