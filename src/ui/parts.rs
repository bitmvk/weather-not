//! Small pieces shared by every screen: text styles, icons, buttons and page frames.

use super::app::State;
use super::palette::{Rgb, WHITE, rgb};
use rune::tok::{Family, TextStyle};
use rune::{
    Color, Curve, Cx, Easing, Edge, El, Haptic, ImpactStrength, LineCap, ScrollSpec, Shape, Transition, Tx, canvas,
    col, el, row, text,
};

/// Font families, by the names inside the files.
pub mod family {
    pub const PRINT: &str = "Archivo";
}

pub fn style(font: &'static str, size: f32, weight: f32) -> TextStyle {
    // Print is a little narrow, like a caption on television, with some air between the letters.
    let (variations, tracking) = if font == family::PRINT { ("'wdth' 85", size * 0.012) } else { ("", 0.0) };
    TextStyle {
        size,
        weight,
        family: Family::Named(font),
        line_height: size * 1.3,
        tracking,
        variations,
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

/// The background of settings and other plain pages.
pub const PAGE: Rgb = rgb(0x1B2738);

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

/// A square touch target holding an icon.
pub fn icon_button(icon: Icon, label: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    el().size(52.0, 52.0).center().role("button").label(label).press_scale(0.9).tap(press).child(icon.draw(24.0, WHITE))
}

/// A wide button. The filled kind is the main thing to do on a page.
pub fn button(words: &str, filled: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let (fill, ink) = if filled { (WHITE.alpha(1.0), PAGE) } else { (WHITE.alpha(0.13), WHITE) };
    el().w_full()
        .h(54.0)
        .center()
        .radius(27.0)
        .fill(fill)
        .role("button")
        .press_scale(0.97)
        .tap(press)
        .child(print(words, 17.0, 700.0, ink))
}

/// One choice out of several: a title, what it means, and a ring that fills when picked.
pub fn choice(title: &str, about: &str, picked: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let dot = el()
        .size(22.0, 22.0)
        .radius(11.0)
        .border(2.0, WHITE.alpha(if picked { 1.0 } else { 0.45 }))
        .center()
        .child(el().size(10.0, 10.0).radius(5.0).fill(WHITE.alpha(if picked { 1.0 } else { 0.0 })));
    let mut words = col().grow(1.0).shrink().gap(1.0).child(print(title, 17.0, 700.0, WHITE));
    if !about.is_empty() {
        words = words.child(print(about, 14.0, 400.0, WHITE.alpha(0.78)).wrap().w_full());
    }
    row()
        .w_full()
        .px(16.0)
        .py(13.0)
        .gap(14.0)
        .items_center()
        .radius(18.0)
        .fill(PAGE.mix(WHITE, if picked { 0.18 } else { 0.07 }).into())
        .role("radio")
        .label(title)
        .checked(picked)
        .press_scale(0.98)
        .pick(press)
        .child(words)
        .child(dot)
}

/// A small rounded filter.
pub fn chip(words: &str, picked: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let (fill, ink) = if picked { (WHITE.alpha(1.0), PAGE) } else { (WHITE.alpha(0.12), WHITE) };
    el().h(44.0)
        .px(15.0)
        .center()
        .radius(22.0)
        .fill(fill)
        .role("radio")
        .checked(picked)
        .press_scale(0.95)
        .pick(press)
        .child(print(words, 15.0, 600.0, ink))
}

/// A heading inside a page.
pub fn heading(words: &str) -> El {
    print(words, 22.0, 800.0, WHITE)
}

/// Explains something under a heading.
pub fn note(words: &str) -> El {
    print(words, 14.5, 400.0, WHITE.alpha(0.78)).wrap().w_full()
}

/// A full-screen page with a title, a back button and scrolling content.
pub fn page(cx: &Cx<State>, title: &str, key: &str, content: El) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let bar = row()
        .w_full()
        .pt(top + 4.0)
        .px(6.0)
        .items_center()
        .child(icon_button(Icon::Back, "Back", |s, _| {
            s.back();
        }))
        .child(print(title, 22.0, 800.0, WHITE));
    let body = content.w_full().px(20.0).pt(10.0).pb(bottom.max(cx.keyboard_inset()) + 32.0);
    col()
        .key(key)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(PAGE.into())
        .child(bar)
        .child(col().key("scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(body))
}
