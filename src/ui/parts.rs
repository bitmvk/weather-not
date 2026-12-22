//! Small pieces shared by every screen: text styles, icons, buttons and page frames.

use super::app::State;
use super::palette::{Rgb, WHITE, rgb};
use rune::tok::{Family, TextStyle};
use rune::{Color, Cx, El, Haptic, ImpactStrength, LineCap, ScrollSpec, Shape, Tx, canvas, col, el, row, text};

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
    Sheets,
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
            Icon::Sheets => "M12 4L20.5 9L12 14L3.5 9L12 4M4.5 13.5L12 18L19.5 13.5",
        }
    }

    pub fn draw(self, size: f32, color: impl Into<Color>) -> El {
        let shape = Shape::new().stroke_svg(self.path(), 1.9, LineCap::Round, color.into()).view_box(24.0, 24.0);
        canvas(shape).size(size, size)
    }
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
