//! How the pages look that every design shares: settings, the city list, the map's buttons. A design
//! gives its colours, letters and corners, and these pages are drawn with them.

use super::app::State;
use super::palette::Rgb;
use super::parts::{Icon, Press, style};
use rune::{Color, Cx, El, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Behind settings and other plain pages.
    pub page: Rgb,
    /// Behind the bottom bar and the city list.
    pub bar: Rgb,
    /// Behind what lies over the map.
    pub panel: Rgb,
    pub ink: Rgb,
    /// The main button and what is picked, and the ink on them.
    pub main: Rgb,
    pub on_main: Rgb,
    /// The family of the letters.
    pub font: &'static str,
    /// Corners are this much as round as in Classic.
    pub round: f32,
    /// For a design with only whole colours. The others make shades with see-through ink.
    pub whole: Option<Whole>,
}

/// The colours that stand in for shades.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whole {
    /// Words that matter less.
    pub quiet: Rgb,
    /// Behind buttons and boxes.
    pub tint: Rgb,
}

impl Theme {
    /// Paler ink, for words that matter less.
    pub fn soft(&self, alpha: f32) -> Color {
        self.whole.map_or(self.ink.alpha(alpha), |whole| whole.quiet.into())
    }

    /// A little ink over the ground, to set a box apart.
    pub fn tint(&self, alpha: f32) -> Color {
        self.whole.map_or(self.ink.alpha(alpha), |whole| whole.tint.into())
    }

    /// The edge of a panel over the map, which sets it apart from dark land.
    pub fn edge(&self) -> Color {
        self.soft(0.14)
    }

    pub fn corner(&self, radius: f32) -> f32 {
        radius * self.round
    }

    pub fn print(&self, words: impl Into<String>, size: f32, weight: f32, color: impl Into<Color>) -> El {
        text(words.into()).font(style(self.font, size, weight)).color(color.into())
    }

    /// A square touch target holding an icon.
    pub fn icon_button(&self, icon: Icon, label: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let button = el().size(52.0, 52.0).center().role("button").label(label).press_scale(0.9).tap(press);
        button.child(icon.draw(24.0, self.ink))
    }

    /// The main thing to do on a page.
    pub fn button(&self, words: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        el().w_full()
            .h(54.0)
            .center()
            .radius(self.corner(27.0))
            .fill(self.main.into())
            .role("button")
            .press_scale(0.97)
            .tap(press)
            .child(self.print(words, 17.0, 700.0, self.on_main))
    }

    /// One choice out of several: a title, what it means, and a ring that fills when picked.
    pub fn choice(&self, title: &str, about: &str, picked: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let ring = if picked { self.ink.into() } else { self.soft(0.45) };
        let dot = el()
            .size(22.0, 22.0)
            .radius(self.corner(11.0))
            .border(2.0, ring)
            .center()
            .children(picked.then(|| el().size(10.0, 10.0).radius(self.corner(5.0)).fill(self.ink.into())));
        let mut words = col().grow(1.0).shrink().gap(1.0).child(self.print(title, 17.0, 700.0, self.ink));
        if !about.is_empty() {
            words = words.child(self.print(about, 14.0, 400.0, self.soft(0.78)).wrap().w_full());
        }
        // Solid, as it can be on a sky.
        let shade = self.page.mix(self.ink, if picked { 0.18 } else { 0.07 });
        row()
            .w_full()
            .px(16.0)
            .py(13.0)
            .gap(14.0)
            .items_center()
            .radius(self.corner(18.0))
            .fill(self.whole.map_or(shade, |whole| whole.tint).into())
            .role("radio")
            .label(title)
            .checked(picked)
            .press_scale(0.98)
            .pick(press)
            .child(words)
            .child(dot)
    }

    /// A small rounded filter.
    pub fn chip(&self, words: &str, picked: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let (fill, ink) = if picked { (self.main.into(), self.on_main) } else { (self.tint(0.12), self.ink) };
        el().h(44.0)
            .px(15.0)
            .center()
            .radius(self.corner(22.0))
            .fill(fill)
            .role("radio")
            .checked(picked)
            .press_scale(0.95)
            .pick(press)
            .child(self.print(words, 15.0, 600.0, ink))
    }

    /// A heading inside a page.
    pub fn heading(&self, words: &str) -> El {
        self.print(words, 22.0, 800.0, self.ink)
    }

    /// A part of a page, under its heading.
    pub fn section(&self, title: &str) -> El {
        col().w_full().gap(8.0).child(self.heading(title))
    }

    /// Explains something under a heading.
    pub fn note(&self, words: &str) -> El {
        self.print(words, 14.5, 400.0, self.soft(0.78)).wrap().w_full()
    }

    /// A row that opens something.
    pub fn link(&self, words: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        row()
            .w_full()
            .min_h(54.0)
            .px(16.0)
            .items_center()
            .justify_between()
            .radius(self.corner(18.0))
            .fill(self.tint(0.07))
            .role("button")
            .press_scale(0.98)
            .tap(press)
            .child(self.print(words, 17.0, 600.0, self.ink).shrink())
            .child(Icon::Right.draw(18.0, self.ink))
    }

    /// A box to type in.
    pub fn field(&self, edit: &TextEdit, hint: &str, lens: impl Fn(&mut State) -> &mut TextEdit + 'static) -> El {
        text_input(edit, style(self.font, 16.0, 400.0))
            .key("field")
            .label(hint)
            .placeholder(hint, self.soft(0.7))
            .color(self.ink.into())
            .w_full()
            .h(50.0)
            .px(16.0)
            .py(14.0)
            .radius(self.corner(16.0))
            .fill(self.tint(0.12))
            .on_edit(lens)
    }

    /// A full-screen page with a title, a back button and scrolling content.
    pub fn page(&self, cx: &Cx<State>, title: &str, key: &str, content: El) -> El {
        let [top, _, bottom, _] = cx.safe_area();
        let back = self.icon_button(Icon::Back, "Back", |s, _| {
            s.back();
        });
        let bar = row()
            .w_full()
            .pt(top + 4.0)
            .px(6.0)
            .items_center()
            .child(back)
            .child(self.print(title, 22.0, 800.0, self.ink));
        let body = content.w_full().px(20.0).pt(10.0).pb(bottom.max(cx.keyboard_inset()) + 32.0);
        col()
            .key(key)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(self.page.into())
            .child(bar)
            .child(col().key("scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(body))
    }

    /// Something that lies over the map.
    pub fn panel(&self) -> El {
        col().radius(self.corner(14.0)).fill(self.panel.into()).border(1.0, self.edge())
    }

    /// The smallest words on those.
    pub fn small(&self, words: impl Into<String>) -> El {
        self.print(words, 11.0, 500.0, self.soft(0.82))
    }
}
