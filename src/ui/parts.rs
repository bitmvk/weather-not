//! Small pieces shared by every screen: text styles, presses and pictures.

use super::app::State;
use super::palette::{Rgb, WHITE, rgb};
use crate::weather::Sky;
use rune::tok::{Family, TextStyle};
use rune::{Color, Curve, Easing, Edge, El, Haptic, ImpactStrength, LineCap, Shape, Transition, Tx, canvas, text};

/// Font families, by the names inside the files.
pub mod family {
    pub const PRINT: &str = "Archivo";
    /// Letters from televisions, 0.6 of their size wide, and the same at 0.45 and at 0.3.
    pub const TELETEXT: &str = "Bedstead";
    pub const TELETEXT_NARROW: &str = "Bedstead Condensed";
    pub const TELETEXT_TALL: &str = "Bedstead Ultra Condensed";
}

pub fn style(font: &'static str, size: f32, weight: f32) -> TextStyle {
    // Print is a little narrow, like a caption on television, with some air between the letters. How
    // narrow is up to `tools/fonts.py`.
    let tracking = if font == family::PRINT { size * 0.012 } else { 0.0 };
    TextStyle {
        size,
        weight,
        family: Family::Named(font),
        line_height: size * 1.3,
        tracking,
        variations: "",
        features: "",
        optical_size: rune::tok::OpticalSize::Auto,
        italic: false,
    }
}

/// Printed text.
pub fn print(words: impl Into<String>, size: f32, weight: f32, color: impl Into<Color>) -> El {
    text(words.into()).font(style(family::PRINT, size, weight)).color(color.into())
}

/// Presses that can be felt. Everything that takes a press goes through one of these.
pub trait Press {
    /// For what opens, closes or does something.
    fn tap(self, press: impl Fn(&mut State, &mut Tx) + 'static) -> Self;
    /// For what chooses one of several.
    fn pick(self, press: impl Fn(&mut State, &mut Tx) + 'static) -> Self;
}

impl Press for El {
    fn tap(self, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        felt(self, Haptic::Impact(ImpactStrength::Light), press)
    }

    fn pick(self, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        felt(self, Haptic::Selection, press)
    }
}

/// How panels come and go.
pub trait Slides {
    /// From and to a side of the screen.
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

/// Line icons, drawn on a 24 by 24 grid.
#[derive(Clone, Copy)]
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

    pub fn draw(self, size: f32, color: impl Into<Color>) -> El {
        let shape = Shape::new().stroke_svg(self.path(), 1.9, LineCap::Round, color.into()).view_box(24.0, 24.0);
        canvas(shape).size(size, size)
    }
}

/// The mark of a tropical storm on the map. Its arms turn as the storm does, which is the other way
/// round in the south.
pub fn storm_mark(size: f32, is_south: bool, ink: Rgb, around: Rgb) -> El {
    let path = rune::Path::from_svg(Icon::Storm.path());
    let mut shape = Shape::new();
    for (width, color) in [(5.4, around.alpha(0.75)), (2.5, ink.alpha(1.0))] {
        for part in &path.subpaths {
            let turn = |&[x, y]: &[f32; 2]| [if is_south { 24.0 - x } else { x }, y];
            let points: Vec<[f32; 2]> = part.points.iter().map(turn).collect();
            shape = shape.stroke_with(points, part.closed, width, LineCap::Round, color);
        }
    }
    canvas(shape.view_box(24.0, 24.0)).size(size, size)
}

/// Points where the wind is going.
pub fn wind_arrow(from: f32, color: Rgb) -> El {
    let (sin, cos) = (from + 180.0).to_radians().sin_cos();
    let turn = |[x, y]: [f32; 2]| [6.5 + x * cos - y * sin, 6.5 + x * sin + y * cos];
    let points = [[0.0, -6.0], [4.0, 5.0], [0.0, 2.5], [-4.0, 5.0]].map(turn).to_vec();
    canvas(Shape::new().fill(points, color.into())).size(13.0, 13.0)
}

/// A small picture of the weather, on a 20 by 20 grid, with clouds in `ink`. A clear sky has a moon in
/// it when `dark`.
pub fn sky_icon(sky: Sky, dark: bool, size: f32, ink: Rgb) -> El {
    const CLOUD: &str = "M5 11A3.6 3.6 0 0 1 5.3 4A4.6 4.6 0 0 1 14.1 5A3.1 3.1 0 0 1 14 11Z";
    const LOW_CLOUD: &str = "M4.5 16A3.3 3.3 0 0 1 4.8 9.6A4.2 4.2 0 0 1 12.8 10.5A2.8 2.8 0 0 1 12.8 16Z";
    // Rain that shows on what the ink is for.
    let blue = if ink == WHITE { rgb(0xBFE2FF) } else { rgb(0x3B7FC0) };
    let (white, blue, gold) = (ink.into(), blue.into(), rgb(0xFFD27A).into());
    let dot = |shape: Shape, x: f32, y: f32| shape.line([x, y], [x, y + 0.01], 2.6, LineCap::Round, white);
    let shape = Shape::new();
    let shape = match sky {
        Sky::Clear if dark => {
            shape.fill_svg("M12.500 2.500A7.600 7.600 0 1 0 17.500 13A6.400 6.400 0 0 1 12.500 2.500Z", gold)
        }
        Sky::Partly if dark => {
            shape.fill_svg("M13 2A5 5 0 1 0 18.300 9.500A4.300 4.300 0 0 1 13 2Z", gold).fill_svg(LOW_CLOUD, white)
        }
        Sky::Clear => shape.line([10.0, 10.0], [10.0, 10.01], 9.2, LineCap::Round, gold).stroke_svg(
            "M10 1.5V3M10 17V18.5M1.5 10H3M17 10H18.5M4 4L5 5M15 15L16 16M4 16L5 15M15 5L16 4",
            1.7,
            LineCap::Round,
            gold,
        ),
        Sky::Partly => shape.line([13.0, 7.0], [13.0, 7.01], 7.6, LineCap::Round, gold).fill_svg(LOW_CLOUD, white),
        Sky::Cloudy => {
            shape.fill_svg("M5 14.5A3.6 3.6 0 0 1 5.3 7.5A4.6 4.6 0 0 1 14.1 8.5A3.1 3.1 0 0 1 14 14.5Z", white)
        }
        Sky::Fog => shape.stroke_svg("M3 6H15M5 10H17M3 14H13", 2.0, LineCap::Round, white),
        Sky::Drizzle => shape.fill_svg(CLOUD, white).stroke_svg(
            "M8 13.500L7.300 16.300M12.500 13.500L11.800 16.300",
            1.7,
            LineCap::Round,
            blue,
        ),
        Sky::Rain => {
            shape.fill_svg(CLOUD, white).stroke_svg("M6 13L5 17M10.5 13L9.5 17M15 13L14 17", 1.7, LineCap::Round, blue)
        }
        Sky::Ice => dot(
            shape.fill_svg(CLOUD, white).stroke_svg("M6 13L5 17M14.5 13L13.5 17", 1.7, LineCap::Round, blue),
            10.0,
            15.0,
        ),
        Sky::Snow => dot(dot(dot(shape.fill_svg(CLOUD, white), 6.0, 14.6), 10.0, 17.0), 14.0, 14.6),
        Sky::Thunder => {
            shape.fill_svg(CLOUD, white).fill_svg("M10.5 11.5L6.500 16.500H9.500L8.500 19.800L13 14.500H10Z", gold)
        }
    };
    canvas(shape.view_box(20.0, 20.0)).size(size, size)
}
