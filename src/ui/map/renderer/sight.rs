use crate::map::world::{Canvas, Edges, View};
use crate::map::{Between, PaintedGround, ShownAs, Texels};
use crate::ui::map::Map;
use crate::ui::map::board::{Detail, Square, most_a_drawn_zoom_is_stretched, nearest_zoom_that_is_drawn};
use crate::ui::map::breeze::Streak;
use crate::ui::map::camera::{Camera, Place};
use crate::ui::map::lens::{self, PartsOfTheNextWeather};
use crate::ui::map::painter::Print;
use crate::ui::palette::Rgb;
use crate::ui::shader::{Parameters, Source};
use crate::units::UnixSeconds;

#[derive(PartialEq)]
pub struct PlacedPrint {
    pub print: PaintedGround,
    pub pixels: Place,
    pub opacity: f32,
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
    pub facts: Canvas,
    pub source: &'static Source,
    pub parameters: Parameters,
    pub weather_around_the_screen: Option<Between<Texels>>,
    pub weather_of_the_world: Option<Between<Texels>>,
    pub weather_that_shows_soon: Vec<Texels>,
    pub textures_of_its_own: Option<[Texels; 2]>,
    pub wind: Wind,
}

impl Sight {
    pub fn of(map: &Map, now: UnixSeconds, pixels_to_a_point: f32) -> Option<Sight> {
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
        let (facts, textures_of_its_own) = match style.shown_as() {
            ShownAs::ThroughALens(lens) => {
                (sheet_that_lies_still_on_the_land(camera), lens.textures.map(|textures| textures()))
            }
            ShownAs::Painted { .. } => (Canvas { scale: pixels_to_a_point, ..camera.screen() }, None),
        };
        let (source, parameters) = lens::shader(style, camera, &facts, &shown.scene.canvas, next);
        Some(Sight {
            size: camera.size,
            from_the_lowest: prints_on(&facts, map),
            facts,
            source,
            parameters,
            weather_around_the_screen,
            weather_of_the_world,
            weather_that_shows_soon: stills
                .flat_map(|shown| &shown.stills)
                .map(|still| still.picture.clone())
                .collect(),
            textures_of_its_own,
            wind,
        })
    }
}

fn sheet_that_lies_still_on_the_land(camera: &Camera) -> Canvas {
    const BETWEEN_PIXELS_SO_FOUR_EVEN_OUT_HOW_FACTS_ARE_ROUNDED: f64 = 0.5;
    const FURTHEST_A_LENS_READS_PAST_THE_SCREEN: f32 = 16.0;
    let zoom = nearest_zoom_that_is_drawn(camera.view.zoom);
    let scale = Detail::Full.pixels_to_a_point();
    let pixels_around_the_world = zoom * f64::from(scale);
    let pixels = camera.size.map(|side| {
        let points = (side + 2.0 * FURTHEST_A_LENS_READS_PAST_THE_SCREEN) * most_a_drawn_zoom_is_stretched();
        f64::from((points * scale).ceil())
    });
    let center = std::array::from_fn(|i| {
        let corner = camera.view.center[i] * pixels_around_the_world - pixels[i] / 2.0;
        let corner = corner.round() + BETWEEN_PIXELS_SO_FOUR_EVEN_OUT_HOW_FACTS_ARE_ROUNDED;
        (corner + pixels[i] / 2.0) / pixels_around_the_world
    });
    Canvas { view: View { center, zoom }, size: pixels.map(|side| side as f32 / scale), scale }
}

fn pixels_under(edges: &Edges, sheet: &Canvas) -> Place {
    let [corner, opposite] = [[edges.left, edges.top], [edges.right, edges.bottom]].map(|at| sheet.pixel(at));
    Place { corner, size: std::array::from_fn(|i| opposite[i] - corner[i]) }
}

fn prints_on(sheet: &Canvas, Map { camera, picture, atlas, .. }: &Map) -> Vec<PlacedPrint> {
    let (edges, zoom) = (sheet.edges(), nearest_zoom_that_is_drawn(camera.view.zoom));
    let around_the_screen = picture.board.seen_from_the_lowest(zoom, edges);
    let of_the_world = if around_the_screen.cover_all_of_the_place {
        Vec::new()
    } else {
        atlas.board.seen_from_the_lowest(zoom, edges).squares
    };
    let squares = of_the_world.into_iter().chain(around_the_screen.squares);
    let placed = |square: &Square, copy: Edges| PlacedPrint {
        print: square.print.clone(),
        pixels: pixels_under(&copy, sheet),
        opacity: square.opacity,
    };
    squares.flat_map(|square| square.copies_within(&edges).into_iter().map(|copy| placed(square, copy))).collect()
}
