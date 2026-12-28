use crate::map::look::Lens;
use crate::map::{PaintedGround, Texels};
use crate::ui::map::board::nearest_zoom_that_is_drawn;
use crate::ui::map::breeze::Streak;
use crate::ui::map::camera::Camera;
use crate::ui::map::painter::ATLAS_CANVAS;
use crate::ui::map::{Map, lens};
use crate::ui::palette::Rgb;
use crate::ui::shader::Parameters;

const ALL_THERE: f32 = 1.0;

#[derive(PartialEq)]
pub struct PlacedPrint {
    pub print: PaintedGround,
    pub corner: [f32; 2],
    pub size: [f32; 2],
    pub opacity: f32,
}

pub struct ThroughALens {
    pub lens: &'static Lens,
    pub parameters: Parameters,
    pub weather_around_the_screen: Option<Texels>,
    pub weather_of_the_world: Option<Texels>,
}

pub struct Wind {
    pub streaks: Vec<Streak>,
    pub offset_of_the_page: [f32; 2],
    pub scale_of_the_page: f32,
    pub ink: Rgb,
}

pub struct Sight {
    pub size: [f32; 2],
    pub from_the_lowest: Vec<PlacedPrint>,
    pub through_a_lens: Option<ThroughALens>,
    pub wind: Wind,
}

impl Sight {
    pub fn of(map: &Map) -> Option<Sight> {
        let Map { camera, picture, atlas, breeze, .. } = map;
        let scene = &picture.shown.as_ref()?.scene;
        let through_a_lens = scene.style.lens().map(|lens| ThroughALens {
            lens,
            parameters: lens::parameters(lens, scene.style.space_past_the_poles(), camera, Some(&scene.canvas)),
            weather_around_the_screen: picture.weather_for_a_lens.clone(),
            weather_of_the_world: atlas.weather_for_a_lens.clone(),
        });
        let wind = Wind {
            streaks: breeze.streaks().collect(),
            offset_of_the_page: camera.offset.get(),
            scale_of_the_page: camera.scale.get(),
            ink: scene.style.wind_streaks(),
        };
        Some(Sight { size: camera.size, from_the_lowest: prints_on_the_screen(map), through_a_lens, wind })
    }
}

fn prints_on_the_screen(Map { camera, picture, atlas, .. }: &Map) -> Vec<PlacedPrint> {
    let screen = camera.screen().edges();
    let seen = picture.board.seen_from_the_lowest(nearest_zoom_that_is_drawn(camera.view.zoom), screen);
    let world = atlas.board.find(ATLAS_CANVAS.view).filter(|_| !seen.cover_all_of_the_place);
    let mut prints = Vec::new();
    for square in world.into_iter().chain(seen.squares) {
        for place in square.copies_within(&screen) {
            let [corner, opposite] =
                [[place.left, place.top], [place.right, place.bottom]].map(|at| on_screen(camera, at));
            let mut put_up = |print: &PaintedGround, opacity: f32| {
                let size = std::array::from_fn(|i| opposite[i] - corner[i]);
                prints.push(PlacedPrint { print: print.clone(), corner, size, opacity });
            };
            if let Some(before) = &square.print_from_before {
                put_up(before, ALL_THERE);
            }
            put_up(&square.print, square.opacity);
        }
    }
    prints
}

fn on_screen(camera: &Camera, at: [f64; 2]) -> [f32; 2] {
    let from_the_middle = |i: usize| ((at[i] - camera.view.center[i]) * camera.view.zoom) as f32;
    std::array::from_fn(|i| from_the_middle(i) + camera.size[i] / 2.0)
}
