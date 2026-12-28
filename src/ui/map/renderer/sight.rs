use crate::map::{PaintedGround, Texels};
use crate::ui::map::Map;
use crate::ui::map::board::nearest_zoom_that_is_drawn;
use crate::ui::map::breeze::Streak;
use crate::ui::map::camera::Camera;
use crate::ui::map::lens::{self, PartsOfTheNextWeather};
use crate::ui::map::painter::{ATLAS_CANVAS, Print};
use crate::ui::map::stills::Between;
use crate::ui::palette::Rgb;
use crate::ui::shader::{Parameters, Source};
use crate::units::UnixSeconds;

const ALL_THERE: f32 = 1.0;

#[derive(PartialEq)]
pub struct PlacedPrint {
    pub print: PaintedGround,
    pub corner: [f32; 2],
    pub size: [f32; 2],
    pub opacity: f32,
}

pub struct Wind {
    pub streaks: Vec<Streak>,
    pub offset_of_the_page: [f32; 2],
    pub scale_of_the_page: f32,
    pub ink: Rgb,
}

#[derive(Clone, Copy)]
pub enum Sharpness {
    PixelsToAPoint(f32),
    AsTheScreen,
}

pub struct Sight {
    pub size: [f32; 2],
    pub from_the_lowest: Vec<PlacedPrint>,
    pub sharpness_of_the_ground: Sharpness,
    pub source: &'static Source,
    pub parameters: Parameters,
    pub weather_around_the_screen: Option<Between<Texels>>,
    pub weather_of_the_world: Option<Between<Texels>>,
    pub weather_that_shows_soon: Vec<Texels>,
    pub textures_of_its_own: Option<[Texels; 2]>,
    pub wind: Wind,
}

impl Sight {
    pub fn of(map: &Map, now: UnixSeconds) -> Option<Sight> {
        const PIXELS_TO_A_POINT_OF_WHAT_A_LENS_READS: f32 = 2.0;
        let Map { camera, picture, atlas, breeze, .. } = map;
        let shown = picture.shown.as_ref()?;
        let (style, head) = (shown.scene.style, map.head(now));
        let weather_of = |print: &Print| {
            let Between { first, next, part_of_the_next } = print.shown.as_ref()?.weather_at(head)?;
            Some(Between { first: first.picture.clone(), next: next.picture.clone(), part_of_the_next })
        };
        let [weather_around_the_screen, weather_of_the_world] = [picture, atlas].map(weather_of);
        let part_of_the_next =
            |weather: &Option<Between<Texels>>| weather.as_ref().map_or(0.0, |weather| weather.part_of_the_next);
        let next = PartsOfTheNextWeather {
            around_the_screen: part_of_the_next(&weather_around_the_screen),
            of_the_world: part_of_the_next(&weather_of_the_world),
        };
        let stills = [picture, atlas].into_iter().filter_map(|print| print.shown.as_ref());
        let wind = Wind {
            streaks: breeze.streaks().collect(),
            offset_of_the_page: camera.offset.get(),
            scale_of_the_page: camera.scale.get(),
            ink: style.wind_streaks(),
        };
        Some(Sight {
            size: camera.size,
            from_the_lowest: prints_on_the_screen(map),
            sharpness_of_the_ground: match style.lens() {
                Some(_) => Sharpness::PixelsToAPoint(PIXELS_TO_A_POINT_OF_WHAT_A_LENS_READS),
                None => Sharpness::AsTheScreen,
            },
            source: lens::source(style),
            parameters: lens::parameters(style, camera, &shown.scene.canvas, next),
            weather_around_the_screen,
            weather_of_the_world,
            weather_that_shows_soon: stills
                .flat_map(|shown| &shown.stills)
                .map(|still| still.picture.clone())
                .collect(),
            textures_of_its_own: style.lens().and_then(|lens| lens.textures).map(|textures| textures()),
            wind,
        })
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
