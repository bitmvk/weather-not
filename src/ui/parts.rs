use super::app::State;
use super::palette::{Rgb, WHITE, rgb};
use crate::units::DegreesFromNorth;
use crate::weather::Sky;
use rune::tok::{Family, TextStyle};
use rune::{Color, Curve, Easing, Edge, El, Haptic, ImpactStrength, LineCap, Shape, Transition, Tx, canvas, col, text};

pub mod family {
    pub const PRINT: &str = "Archivo";
    pub const TELETEXT: &str = "Bedstead";
    pub const TELETEXT_NARROW: &str = "Bedstead Condensed";
    pub const TELETEXT_TALL: &str = "Bedstead Ultra Condensed";
    pub const PIXEL: &str = "Jersey 10";
    pub const MATERIAL: &str = "Google Sans Flex";
    pub const ONE_UI: &str = "Inter";
    pub const LINE_PRINTER: &str = "Cousine";
    pub const NEWS: &str = "Newsreader";
    pub const NUMBER_IN_THE_NEWS: &str = "Newsreader Display";
    pub const POSTER: &str = "League Gothic";
    pub const BOOK: &str = "Spectral";
    pub const BOOK_IN_ITALICS: &str = "Spectral Italic";
    pub const LABEL_IN_THE_NEWS: &str = "Libre Franklin";
}

pub fn style(font: &'static str, size: f32, weight: f32) -> TextStyle {
    let spacing_like_a_caption_on_television = if font == family::PRINT { size * 0.012 } else { 0.0 };
    TextStyle {
        size,
        weight,
        family: Family::Named(font),
        line_height: size * 1.3,
        tracking: spacing_like_a_caption_on_television,
        variations: "",
        features: "",
        optical_size: rune::tok::OpticalSize::Auto,
        italic: false,
    }
}

pub fn print(words: impl Into<String>, size: f32, weight: f32, color: impl Into<Color>) -> El {
    text(words.into()).font(style(family::PRINT, size, weight)).color(color.into())
}

pub fn always_in_its_place(part: Option<El>) -> El {
    col().w_full().children(part)
}

pub trait FeltPress {
    fn tap(self, press: impl Fn(&mut State, &mut Tx) + 'static) -> Self;
    fn pick(self, press: impl Fn(&mut State, &mut Tx) + 'static) -> Self;
}

impl FeltPress for El {
    fn tap(self, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        felt(self, Haptic::Impact(ImpactStrength::Light), press)
    }

    fn pick(self, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        felt(self, Haptic::Selection, press)
    }
}

pub trait Slides {
    fn slides(self, from: Edge) -> Self;
}

impl Slides for El {
    fn slides(self, from: Edge) -> El {
        self.transition(Transition::move_edge(from).combined(Transition::opacity()))
            .transition_motion(Curve::tween(0.24, Easing::EASE_OUT), Curve::tween(0.18, Easing::EASE_OUT))
    }
}

fn felt(el: El, haptic: Haptic, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    el.on_press(move |s: &mut State, tx: &mut Tx| {
        tx.haptic(haptic);
        press(s, tx);
    })
}

const GRID: f32 = 24.0;

pub struct LinesOfAnIcon {
    pub path: rune::Path,
    pub thickness: f32,
    pub side: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Sliders,
    Globe,
    Down,
    Back,
    Close,
    Pin,
    Right,
    Play,
    Pause,
    Up,
    Info,
    Check,
    Cloud,
    Label,
    Night,
    Grid,
    Heat,
    Storm,
    Rain,
    Wind,
    Gusts,
    Drop,
    Percent,
    Dew,
    Person,
    Dark,
    Map,
    Satellite,
    Warning,
    Arrow,
    More,
    ListOfCities,
    Sunny,
    Clock,
    Calendar,
    Leaf,
    Dial,
    Eye,
    Horizon,
}

impl Icon {
    fn path(self) -> &'static str {
        match self {
            Icon::Sliders => {
                "M4 7H13M18.5 7H20M4 17H6M11.5 17H20M13 7A2.7 2.7 0 1 0 18.4 7A2.7 2.7 0 1 0 13 7M6 17A2.7 2.7 0 1 0 11.4 17A2.7 2.7 0 1 0 6 17"
            }
            Icon::Globe => {
                "M2.8 12A9.2 9.2 0 1 0 21.2 12A9.2 9.2 0 1 0 2.8 12M2.8 12H21.2M12 2.8C17.6 8.2 17.6 15.8 12 21.2C6.4 15.8 6.4 8.2 12 2.8"
            }
            Icon::Down => "M5 9.5L12 15.5L19 9.5",
            Icon::Back => "M14.5 5L8 12L14.5 19",
            Icon::Warning => "M12 3.5L21.5 20H2.5L12 3.5M12 10V14.5M12 17.2V17.3",
            Icon::Arrow => "M20 12H4.5M11 5L4 12L11 19",
            Icon::More => "M12 5V5.1M12 12V12.1M12 19V19.1",
            Icon::ListOfCities => {
                "M4 6H14M4 12H10M4 18H10M17.5 21C14.5 17.6 13.6 16 13.6 14.2A3.9 3.9 0 0 1 21.4 14.2C21.4 16 20.5 17.6 17.5 21M17.5 14.2V14.3"
            }
            Icon::Sunny => {
                "M7.5 12A4.5 4.5 0 1 0 16.5 12A4.5 4.5 0 1 0 7.5 12M12 2.5V4.5M12 19.5V21.5M2.5 12H4.5M19.5 12H21.5M5.3 5.3L6.7 6.7M17.3 17.3L18.7 18.7M5.3 18.7L6.7 17.3M17.3 6.7L18.7 5.3"
            }
            Icon::Clock => "M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12M12 7V12L15.5 14",
            Icon::Calendar => "M4 6.5H20V20H4V6.5M4 10.5H20M8 4V7M16 4V7",
            Icon::Leaf => "M5 19C4 11 9 5 20 4C20.5 14 15.5 20 8 18M5 19C7.5 14.5 10.5 11.8 14.5 10",
            Icon::Dial => "M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12M12 12.5L15.5 8.5M7 15.5H17",
            Icon::Eye => {
                "M2.5 12C6 6.5 9 5.5 12 5.5C15 5.5 18 6.5 21.5 12C18 17.5 15 18.5 12 18.5C9 18.5 6 17.5 2.5 12M9.2 12A2.8 2.8 0 1 0 14.8 12A2.8 2.8 0 1 0 9.2 12"
            }
            Icon::Horizon => "M7 17A5 5 0 0 1 17 17M2.5 17H4M20 17H21.5M12 6V8M4.6 9.6L6 11M19.4 9.6L18 11M5 21H19",
            Icon::Close => "M6 6L18 18M18 6L6 18",
            Icon::Pin => {
                "M12 21C7 15.5 5 12.5 5 9.5A7 7 0 0 1 19 9.5C19 12.5 17 15.5 12 21M9.5 9.5A2.5 2.5 0 1 0 14.5 9.5A2.5 2.5 0 1 0 9.5 9.5"
            }
            Icon::Right => "M9.5 5L16 12L9.5 19",
            Icon::Play => "M8.5 5.5L18.5 12L8.5 18.5V5.5",
            Icon::Pause => "M8.5 6V18M15.5 6V18",
            Icon::Up => "M5 14.5L12 8.5L19 14.5",
            Icon::Info => "M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12M12 11V16.5M12 7.4V7.5",
            Icon::Check => "M5 12.5L10 17.5L19 7",
            Icon::Cloud => "M7 18.5A4.3 4.3 0 0 1 6.6 10A5.8 5.8 0 0 1 17.7 9.2A4.7 4.7 0 0 1 17.2 18.5H7",
            Icon::Label => {
                "M3.5 18L8.5 6L13.5 18M5.3 14H11.7M15.6 16A2.3 2.3 0 1 0 20.2 16A2.3 2.3 0 1 0 15.6 16M20.4 12.8V18.4"
            }
            Icon::Night => "M19.5 14.6A8.2 8.2 0 1 1 10 4.5A6.6 6.6 0 0 0 19.5 14.6",
            Icon::Grid => "M9 4V20M15.5 4V20M4 9H20M4 15.5H20",
            Icon::Heat => "M9.5 14V5.8A2.3 2.3 0 0 1 14.1 5.8V14A4 4 0 1 1 9.5 14M11.8 10V16.8",
            Icon::Rain => {
                "M7 14.5A3.8 3.8 0 0 1 6.7 7A5.4 5.4 0 0 1 17 6.2A4.2 4.2 0 0 1 17 14.5H7M8.5 18L7.5 21M12.7 18L11.7 21M16.9 18L15.9 21"
            }
            Icon::Wind => "M3 9H14A2.8 2.8 0 1 0 11.2 6.2M3 13H18A2.7 2.7 0 1 1 15.3 15.7M3 17H9.5",
            Icon::Gusts => "M3 8H15.5A3 3 0 1 0 12.5 5M3 12H21M3 16H15.5A3 3 0 1 1 12.5 19",
            Icon::Drop => "M12 3.5C8 8.5 5.8 11.5 5.8 14.6A6.2 6.2 0 0 0 18.2 14.6C18.2 11.5 16 8.5 12 3.5",
            Icon::Percent => {
                "M18 6L6 18M5 7.5A2.5 2.5 0 1 0 10 7.5A2.5 2.5 0 1 0 5 7.5M14 16.5A2.5 2.5 0 1 0 19 16.5A2.5 2.5 0 1 0 14 16.5"
            }
            Icon::Dew => "M12 3C9.3 6.5 7.8 8.6 7.8 11A4.2 4.2 0 0 0 16.2 11C16.2 8.6 14.7 6.5 12 3M4 20H20",
            Icon::Person => {
                "M8.5 7.5A3.5 3.5 0 1 0 15.5 7.5A3.5 3.5 0 1 0 8.5 7.5M5 20C5 15.8 8 13.8 12 13.8C16 13.8 19 15.8 19 20"
            }
            Icon::Dark => "M12 3A9 9 0 1 0 12 21A9 9 0 1 0 12 3V21M12 7.5H19.5M12 12H21M12 16.5H19.5",
            Icon::Map => "M3.5 6.5L9 4L15 6.5L20.5 4V17.5L15 20L9 17.5L3.5 20V6.5M9 4V17.5M15 6.5V20",
            Icon::Satellite => {
                "M9.2 12L12 9.2L14.8 12L12 14.8L9.2 12M10.6 10.6L8.3 8.3M13.4 13.4L15.7 15.7M3.5 8L8 3.5L10.5 6L6 10.5L3.5 8M13.5 18L18 13.5L20.5 16L16 20.5L13.5 18M4 15A5.5 5.5 0 0 0 9 20"
            }
            Icon::Storm => {
                "M7.8 12A4.2 4.2 0 1 0 16.2 12A4.2 4.2 0 1 0 7.8 12M8.8 8.6C11 4 16 2.6 20 3.8C16 5 14.6 6.6 14.4 8.4M15.2 15.4C13 20 8 21.4 4 20.2C8 19 9.4 17.4 9.6 15.6"
            }
        }
    }

    fn thickness(self) -> f32 {
        match self {
            Icon::More => 4.0,
            _ => 1.9,
        }
    }

    pub fn lines(self) -> LinesOfAnIcon {
        LinesOfAnIcon { path: rune::Path::from_svg(self.path()), thickness: self.thickness(), side: GRID }
    }

    pub fn draw(self, size: f32, color: impl Into<Color>) -> El {
        let shape =
            Shape::new().stroke_svg(self.path(), self.thickness(), LineCap::Round, color.into()).view_box(GRID, GRID);
        canvas(shape).size(size, size)
    }
}

pub fn storm_mark(size: f32, is_south: bool, ink: Rgb, around: Rgb) -> El {
    let path = rune::Path::from_svg(Icon::Storm.path());
    let mut shape = Shape::new();
    for (width, color) in [(5.4, around.alpha(0.75)), (2.5, ink.alpha(1.0))] {
        for part in &path.subpaths {
            let turning_with_the_storm = |&[x, y]: &[f32; 2]| [if is_south { GRID - x } else { x }, y];
            let points: Vec<[f32; 2]> = part.points.iter().map(turning_with_the_storm).collect();
            shape = shape.stroke_with(points, part.closed, width, LineCap::Round, color);
        }
    }
    canvas(shape.view_box(GRID, GRID)).size(size, size)
}

pub fn sun_on_the_horizon(ink: Rgb) -> El {
    sun_on_the_horizon_in(ink, 16.0)
}

pub fn sun_on_the_horizon_in(ink: Rgb, wide: f32) -> El {
    let ink = ink.into();
    let shape = Shape::new()
        .fill_svg("M4 10A4 4 0 0 1 12 10Z", ink)
        .stroke_svg("M0.5 10.5H15.5M8 0.5V3M1.5 3.500L3 5M14.5 3.500L13 5", 1.5, LineCap::Round, ink)
        .view_box(16.0, 12.0);
    canvas(shape).size(wide, wide * 0.75)
}

pub fn wind_arrow(from: DegreesFromNorth, color: Rgb) -> El {
    let towards = from + 180.0;
    let (sin, cos) = towards.to_radians().sin_cos();
    let turn = |[x, y]: [f32; 2]| [6.5 + x * cos - y * sin, 6.5 + x * sin + y * cos];
    let points = [[0.0, -6.0], [4.0, 5.0], [0.0, 2.5], [-4.0, 5.0]].map(turn).to_vec();
    canvas(Shape::new().fill(points, color.into())).size(13.0, 13.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyInks {
    pub cloud: Rgb,
    pub rain: Rgb,
    pub gold: Rgb,
}

pub fn sky_icon(sky: Sky, is_dark: bool, size: f32, ink: Rgb) -> El {
    let is_on_something_dark = ink == WHITE;
    let rain = if is_on_something_dark { rgb(0xBFE2FF) } else { rgb(0x3B7FC0) };
    sky_icon_in(SkyInks { cloud: ink, rain, gold: rgb(0xFFD27A) }, sky, is_dark, size)
}

pub fn sky_icon_in(inks: SkyInks, sky: Sky, is_dark: bool, size: f32) -> El {
    const CLOUD: &str = "M5 11A3.6 3.6 0 0 1 5.3 4A4.6 4.6 0 0 1 14.1 5A3.1 3.1 0 0 1 14 11Z";
    const LOW_CLOUD: &str = "M4.5 16A3.3 3.3 0 0 1 4.8 9.6A4.2 4.2 0 0 1 12.8 10.5A2.8 2.8 0 0 1 12.8 16Z";
    let (cloud, rain, gold) = (inks.cloud.into(), inks.rain.into(), inks.gold.into());
    let dot = |shape: Shape, x: f32, y: f32| shape.line([x, y], [x, y + 0.01], 2.6, LineCap::Round, cloud);
    let shape = Shape::new();
    let shape = match sky {
        Sky::Clear if is_dark => {
            shape.fill_svg("M12.500 2.500A7.600 7.600 0 1 0 17.500 13A6.400 6.400 0 0 1 12.500 2.500Z", gold)
        }
        Sky::Partly if is_dark => {
            shape.fill_svg("M13 2A5 5 0 1 0 18.300 9.500A4.300 4.300 0 0 1 13 2Z", gold).fill_svg(LOW_CLOUD, cloud)
        }
        Sky::Clear => shape.line([10.0, 10.0], [10.0, 10.01], 9.2, LineCap::Round, gold).stroke_svg(
            "M10 1.5V3M10 17V18.5M1.5 10H3M17 10H18.5M4 4L5 5M15 15L16 16M4 16L5 15M15 5L16 4",
            1.7,
            LineCap::Round,
            gold,
        ),
        Sky::Partly => shape.line([13.0, 7.0], [13.0, 7.01], 7.6, LineCap::Round, gold).fill_svg(LOW_CLOUD, cloud),
        Sky::Cloudy => {
            shape.fill_svg("M5 14.5A3.6 3.6 0 0 1 5.3 7.5A4.6 4.6 0 0 1 14.1 8.5A3.1 3.1 0 0 1 14 14.5Z", cloud)
        }
        Sky::Fog => shape.stroke_svg("M3 6H15M5 10H17M3 14H13", 2.0, LineCap::Round, cloud),
        Sky::Drizzle => shape.fill_svg(CLOUD, cloud).stroke_svg(
            "M8 13.500L7.300 16.300M12.500 13.500L11.800 16.300",
            1.7,
            LineCap::Round,
            rain,
        ),
        Sky::Rain => {
            shape.fill_svg(CLOUD, cloud).stroke_svg("M6 13L5 17M10.5 13L9.5 17M15 13L14 17", 1.7, LineCap::Round, rain)
        }
        Sky::Ice => dot(
            shape.fill_svg(CLOUD, cloud).stroke_svg("M6 13L5 17M14.5 13L13.5 17", 1.7, LineCap::Round, rain),
            10.0,
            15.0,
        ),
        Sky::Snow => dot(dot(dot(shape.fill_svg(CLOUD, cloud), 6.0, 14.6), 10.0, 17.0), 14.0, 14.6),
        Sky::Thunder => {
            shape.fill_svg(CLOUD, cloud).fill_svg("M10.5 11.5L6.500 16.500H9.500L8.500 19.800L13 14.500H10Z", gold)
        }
    };
    canvas(shape.view_box(20.0, 20.0)).size(size, size)
}
