use super::app::State;
use super::palette::Rgb;
use super::parts::{FeltPress, Icon, style};
use rune::{Color, Cx, El, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub page: Rgb,
    pub bar_and_cities: Rgb,
    pub panel_over_the_map: Rgb,
    pub ink: Rgb,
    pub picked: Rgb,
    pub ink_on_picked: Rgb,
    pub font: &'static str,
    pub titles: Titles,
    pub roundness: Roundness,
    pub colours_instead_of_shades: Option<WholeColours>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Titles {
    pub font: &'static str,
    pub times_the_size: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WholeColours {
    pub quiet_words: Rgb,
    pub box_ground: Rgb,
    pub edge: Rgb,
    pub layer_that_is_on: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Roundness {
    Times(f32),
    NearestOf(&'static [f32]),
}

impl Theme {
    pub fn soft_ink(&self, alpha: f32) -> Color {
        self.colours_instead_of_shades.map_or(self.ink.alpha(alpha), |whole| whole.quiet_words.into())
    }

    pub fn tint(&self, alpha: f32) -> Color {
        self.colours_instead_of_shades.map_or(self.ink.alpha(alpha), |whole| whole.box_ground.into())
    }

    pub fn layer_that_is_on(&self) -> Color {
        self.colours_instead_of_shades.map_or(self.ink.alpha(0.18), |whole| whole.layer_that_is_on.into())
    }

    pub fn panel_edge(&self) -> Color {
        self.colours_instead_of_shades.map_or(self.ink.alpha(0.14), |whole| whole.edge.into())
    }

    pub fn corner(&self, radius: f32) -> f32 {
        match self.roundness {
            Roundness::Times(times) => radius * times,
            Roundness::NearestOf(corners) => {
                let apart = |corner: &f32| (corner - radius).abs();
                corners.iter().copied().min_by(|a, b| apart(a).total_cmp(&apart(b))).unwrap_or(radius)
            }
        }
    }

    pub fn print(&self, words: impl Into<String>, size: f32, weight: f32, color: impl Into<Color>) -> El {
        text(words.into()).font(style(self.font, size, weight)).color(color.into())
    }

    pub fn title(&self, words: impl Into<String>, size: f32, weight: f32, color: impl Into<Color>) -> El {
        let Titles { font, times_the_size } = self.titles;
        text(words.into()).font(style(font, size * times_the_size, weight)).color(color.into())
    }

    pub fn icon_button(&self, icon: Icon, label: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let button = el().size(52.0, 52.0).center().role("button").label(label).press_scale(0.9).tap(press);
        button.child(icon.draw(24.0, self.ink))
    }

    pub fn button(&self, words: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        el().w_full()
            .h(54.0)
            .center()
            .radius(self.corner(27.0))
            .fill(self.picked.into())
            .role("button")
            .press_scale(0.97)
            .tap(press)
            .child(self.print(words, 17.0, 700.0, self.ink_on_picked))
    }

    pub fn choice(&self, title: &str, about: &str, picked: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let ring = if picked { self.ink.into() } else { self.soft_ink(0.45) };
        let dot = el()
            .size(22.0, 22.0)
            .radius(self.corner(11.0))
            .border(2.0, ring)
            .center()
            .children(picked.then(|| el().size(10.0, 10.0).radius(self.corner(5.0)).fill(self.ink.into())));
        let mut words = col().grow(1.0).shrink().gap(1.0).child(self.print(title, 17.0, 700.0, self.ink));
        if !about.is_empty() {
            words = words.child(self.print(about, 14.0, 400.0, self.soft_ink(0.78)).wrap().w_full());
        }
        let solid_even_over_a_sky = self.page.mix(self.ink, if picked { 0.18 } else { 0.07 });
        row()
            .w_full()
            .px(16.0)
            .py(13.0)
            .gap(14.0)
            .items_center()
            .radius(self.corner(18.0))
            .fill(self.colours_instead_of_shades.map_or(solid_even_over_a_sky, |whole| whole.box_ground).into())
            .role("radio")
            .label(title)
            .checked(picked)
            .press_scale(0.98)
            .pick(press)
            .child(words)
            .child(dot)
    }

    pub fn chip(&self, words: &str, picked: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let (fill, ink) = if picked { (self.picked.into(), self.ink_on_picked) } else { (self.tint(0.12), self.ink) };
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

    pub fn heading(&self, words: &str) -> El {
        self.title(words, 22.0, 800.0, self.ink)
    }

    pub fn section(&self, title: &str) -> El {
        col().w_full().gap(8.0).child(self.heading(title))
    }

    pub fn note(&self, words: &str) -> El {
        self.print(words, 14.5, 400.0, self.soft_ink(0.78)).wrap().w_full()
    }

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

    pub fn field(&self, edit: &TextEdit, hint: &str, lens: impl Fn(&mut State) -> &mut TextEdit + 'static) -> El {
        text_input(edit, style(self.font, 16.0, 400.0))
            .key("field")
            .label(hint)
            .placeholder(hint, self.soft_ink(0.7))
            .color(self.ink.into())
            .w_full()
            .h(50.0)
            .px(16.0)
            .py(14.0)
            .radius(self.corner(16.0))
            .fill(self.tint(0.12))
            .on_edit(lens)
    }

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
            .child(self.title(title, 22.0, 800.0, self.ink));
        let body = content.w_full().px(20.0).pt(10.0).pb(bottom.max(cx.keyboard_inset()) + 32.0);
        col()
            .key(key)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(self.page.into())
            .child(bar)
            .child(col().key("scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(body))
    }

    pub fn panel(&self) -> El {
        col().radius(self.corner(14.0)).fill(self.panel_over_the_map.into()).border(1.0, self.panel_edge())
    }

    pub fn smallest_print(&self, words: impl Into<String>) -> El {
        self.print(words, 11.0, 500.0, self.soft_ink(0.82))
    }
}
