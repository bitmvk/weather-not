use super::app::State;
use super::brush::Brush;
use super::design::{LETTERS_THIS_MUCH_LARGER_NEED_THE_WHOLE_WIDTH, small_pictures};
use super::palette::{Rgb, rgb};
use super::parts::{FeltPress, Icon, style};
use rune::text::measure;
use rune::{Color, Cx, El, Pixels, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input};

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
    pub group: Option<Group>,
    pub choices_in_a_row: ChoicesInARow,
    pub button: Button,
    pub corner_of_a_panel: f32,
    pub least_for_a_finger: f32,
    pub least_letters: f32,
    pub times_the_letters: f32,
    pub margin: f32,
    pub arrow_back: Icon,
    pub navigation_bar_on_every_main_page: Option<f32>,
    pub colours_instead_of_shades: Option<WholeColours>,
    pub brush: Option<Brush>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Titles {
    pub font: &'static str,
    pub times_the_size: f32,
    pub of_a_page: SizeAndWeight,
    pub of_a_section: SizeAndWeight,
    pub are_quiet_over_a_section: bool,
}

pub type SizeAndWeight = (f32, f32);

pub const AS_DESIGNED: f32 = 1.0;
const LARGEST_TIMES_THE_LETTERS_WHERE_THEY_CANNOT_WRAP: f32 = 1.25;
const HEIGHT_OF_A_LINE: f32 = 1.3;
const SMALLEST_PRINT: SizeAndWeight = (11.0, 500.0);

pub const LARGE_AND_HEAVY: SizeAndWeight = (22.0, 800.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Button {
    pub height: f32,
    pub corner: f32,
    pub letters: f32,
    pub weight: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surface {
    pub ground: Option<Color>,
    pub edge: Option<(f32, Color)>,
}

impl Surface {
    pub fn filled(ground: impl Into<Color>) -> Surface {
        Surface { ground: Some(ground.into()), edge: None }
    }

    pub fn with_an_edge(self, wide: f32, color: impl Into<Color>) -> Surface {
        Surface { edge: Some((wide, color.into())), ..self }
    }

    pub fn under(self, el: El, name: &str, brush: Option<Brush>) -> El {
        if let Some(brush) = brush {
            return brush.paint(el, name, self);
        }
        let el = if let Some(ground) = self.ground { el.fill(ground) } else { el };
        if let Some((wide, color)) = self.edge { el.border(wide, color) } else { el }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WholeColours {
    pub quiet_words: Rgb,
    pub box_ground: Rgb,
    pub edge: Rgb,
    pub layer_that_is_on: Rgb,
    pub ink_on_a_layer: Rgb,
    pub control_that_is_on: Rgb,
    pub track: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Roundness {
    Times(f32),
    NearestOf(&'static [f32]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub gap: f32,
    pub corner_at_the_ends: f32,
    pub corner_inside: f32,
    pub corner_when_picked: Option<f32>,
    pub line_between: Option<Rgb>,
    pub padding: f32,
    pub words_around_it_are_further_in: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChoicesInARow {
    InATrough { corner_of_a_choice: Option<f32> },
    Apart { gap: f32, corner_inside: f32 },
}

impl Group {
    pub fn corners(&self, [row, rows]: [usize; 2], [column, columns]: [usize; 2]) -> [f32; 4] {
        let (top, bottom) = (row == 0, row + 1 == rows);
        let (left, right) = (column == 0, column + 1 == columns);
        [top && left, top && right, bottom && right, bottom && left].map(|is_a_corner_of_the_group| {
            if is_a_corner_of_the_group { self.corner_at_the_ends } else { self.corner_inside }
        })
    }

    pub fn line_above(&self, row: usize, from_the_sides: f32) -> Option<El> {
        let line = self.line_between.filter(|_| row > 0)?;
        Some(el().pin(Some(from_the_sides), Some(0.0), Some(from_the_sides), None).h(1.0).fill(line.into()))
    }
}

pub struct Choice {
    view: El,
    is_picked: bool,
    is_held: bool,
}

impl Choice {
    pub fn held(view: El) -> Choice {
        Choice { is_held: true, ..Choice::from(view) }
    }
}

impl From<El> for Choice {
    fn from(view: El) -> Choice {
        Choice { view, is_picked: false, is_held: false }
    }
}

pub struct Tick<'a> {
    pub title: &'a str,
    pub value: &'a str,
    pub is_on: bool,
    pub has_room: bool,
    pub is_held: bool,
}

const GAP_IN_A_SECTION: f32 = 8.0;
const PADDING_OF_HALF_A_ROW: f32 = 8.0;

fn half_of_a_row() -> El {
    col().grow(1.0).flex_basis(0.0).min_w(0.0).px(PADDING_OF_HALF_A_ROW)
}

impl Theme {
    pub fn with_letters_up_to(self, times: f32) -> Theme {
        Theme { times_the_letters: self.times_the_letters.min(times), ..self }
    }

    pub fn where_letters_cannot_wrap(self) -> Theme {
        self.with_letters_up_to(LARGEST_TIMES_THE_LETTERS_WHERE_THEY_CANNOT_WRAP)
    }

    pub fn with_room_for(&self, letters: f32, height: f32) -> f32 {
        height + (letters * HEIGHT_OF_A_LINE * (self.times_the_letters - AS_DESIGNED)).max(0.0)
    }

    pub fn height_of_a_button(&self) -> f32 {
        self.where_letters_cannot_wrap().with_room_for(self.button.letters, self.button.height)
    }

    pub fn has_letters_that_need_the_whole_width(&self) -> bool {
        self.times_the_letters >= LETTERS_THIS_MUCH_LARGER_NEED_THE_WHOLE_WIDTH
    }

    pub fn on_one_line_if_letters_are_small(&self, words: El) -> El {
        if self.has_letters_that_need_the_whole_width() { words.wrap() } else { words.truncate() }
    }

    pub fn painted(&self, el: El, name: &str, surface: Surface) -> El {
        surface.under(el, name, self.brush)
    }

    fn padding_of_an_option(&self) -> f32 {
        const WITHOUT_A_GROUP: f32 = 16.0;
        self.group.map_or(WITHOUT_A_GROUP, |group| group.padding)
    }

    fn beside_a_group(&self, words: El) -> El {
        match self.group.map(|group| group.words_around_it_are_further_in) {
            Some(further_in) if further_in > 0.0 => row().w_full().px(further_in).child(words),
            _ => words,
        }
    }

    pub fn options(&self, options: impl IntoIterator<Item = impl Into<Choice>>) -> Vec<El> {
        let options: Vec<Choice> = options.into_iter().map(Into::into).collect();
        let Some(group) = self.group else { return options.into_iter().map(|option| option.view).collect() };
        let count = options.len();
        let joined = options.into_iter().enumerate().map(|(i, Choice { view, is_picked, is_held })| {
            if is_held {
                return view.radius(group.corner_at_the_ends);
            }
            let corners = match group.corner_when_picked.filter(|_| is_picked) {
                Some(corner) => [corner; 4],
                None => group.corners([i, count], [0, 1]),
            };
            view.corners(corners).children(group.line_above(i, group.padding))
        });
        vec![col().w_full().gap(group.gap).children(joined)]
    }

    pub fn soft_ink(&self, alpha: f32) -> Color {
        self.colours_instead_of_shades.map_or(self.ink.alpha(alpha), |whole| whole.quiet_words.into())
    }

    pub fn tint(&self, alpha: f32) -> Color {
        self.colours_instead_of_shades.map_or(self.ink.alpha(alpha), |whole| whole.box_ground.into())
    }

    pub fn layer_that_is_on(&self) -> Color {
        self.colours_instead_of_shades.map_or(self.ink.alpha(0.18), |whole| whole.layer_that_is_on.into())
    }

    pub fn ink_on_a_layer(&self) -> Color {
        self.colours_instead_of_shades.map_or(self.ink, |whole| whole.ink_on_a_layer).into()
    }

    fn control_that_is_on(&self) -> Rgb {
        self.colours_instead_of_shades.map_or(self.ink, |whole| whole.control_that_is_on)
    }

    pub fn track(&self) -> Color {
        self.colours_instead_of_shades.map_or(rgb(0).alpha(0.18), |whole| whole.track.into())
    }

    pub fn ink_on_picked_over_the_map(&self) -> Rgb {
        self.colours_instead_of_shades.map_or(self.panel_over_the_map, |_| self.ink_on_picked)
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

    pub fn tall_enough(&self, height: f32) -> f32 {
        height.max(self.least_for_a_finger)
    }

    pub fn half_of_its_height(&self, half: f32) -> f32 {
        match self.roundness {
            Roundness::Times(times) => half * times,
            Roundness::NearestOf(_) => half,
        }
    }

    pub fn print(&self, words: impl Into<String>, size: f32, weight: f32, color: impl Into<Color>) -> El {
        text(words.into()).font(style(self.font, size * self.times_the_letters, weight)).color(color.into())
    }

    pub fn width_of(&self, words: &str, size: f32, weight: f32) -> f32 {
        measure(words, &[], style(self.font, size * self.times_the_letters, weight), None).0
    }

    pub fn title(&self, words: impl Into<String>, size: f32, weight: f32, color: impl Into<Color>) -> El {
        let Titles { font, times_the_size, .. } = self.titles;
        text(words.into()).font(style(font, size * times_the_size * self.times_the_letters, weight)).color(color.into())
    }

    pub fn icon_button(&self, icon: Icon, label: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let button = el().size(52.0, 52.0).center().role("button").label(label).press_scale(0.9).tap(press);
        button.child(icon.draw(24.0, self.ink))
    }

    pub fn button(&self, words: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let button = el().w_full().h(self.height_of_a_button()).px(8.0).center().radius(self.button.corner);
        self.painted(button, words, Surface::filled(self.picked)).role("button").press_scale(0.97).tap(press).child(
            self.where_letters_cannot_wrap().print(words, self.button.letters, self.button.weight, self.ink_on_picked),
        )
    }

    fn title_and_about(&self, title: &str, about: &str) -> El {
        let mut words =
            col().grow(1.0).shrink().gap(1.0).child(self.print(title, 17.0, 700.0, self.ink).wrap().w_full());
        if !about.is_empty() {
            words = words.child(self.print(about, 14.0, 400.0, self.soft_ink(0.78)).wrap().w_full());
        }
        words
    }

    fn mark_of_a_choice(&self, picked: bool) -> El {
        let on = self.control_that_is_on();
        let ring = if picked { on.into() } else { self.soft_ink(0.45) };
        let dot = || {
            let dot = el().size(10.0, 10.0).radius(self.half_of_its_height(5.0));
            self.painted(dot, "dot of a choice", Surface::filled(on))
        };
        let mark = el().size(22.0, 22.0).radius(self.half_of_its_height(11.0)).center();
        self.painted(mark, "mark of a choice", Surface::default().with_an_edge(2.0, ring)).children(picked.then(dot))
    }

    fn ground_of_a_choice(&self, picked: bool) -> Color {
        let solid_even_over_a_sky = self.page.mix(self.ink, if picked { 0.18 } else { 0.07 });
        self.colours_instead_of_shades.map_or(solid_even_over_a_sky, |whole| whole.box_ground).into()
    }

    fn small_picture(&self, pixels: &Pixels, name: &str, corner: f32) -> El {
        let ground = self.ground_of_a_choice(false);
        el().aspect_ratio(small_pictures::WIDTH_BY_HEIGHT)
            .radius(self.corner(corner))
            .fill(self.tint(0.12))
            .pixels(pixels)
            .children(self.uneven_edges_of_a_picture(name, ground))
    }

    pub fn choice_by_a_picture(
        &self,
        picture: &Pixels,
        name: &str,
        picked: bool,
        press: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> Choice {
        const LARGEST_TIMES_THE_LETTERS_OF_A_NAME: f32 = 1.5;
        let name_and_mark = row()
            .w_full()
            .px(2.0)
            .pb(2.0)
            .gaps(4.0, 4.0)
            .flex_wrap()
            .items_center()
            .justify_between()
            .child(
                self.with_letters_up_to(LARGEST_TIMES_THE_LETTERS_OF_A_NAME)
                    .print(name, 15.0, 700.0, self.ink)
                    .wrap()
                    .shrink()
                    .min_w(0.0),
            )
            .child(self.mark_of_a_choice(picked));
        let outline = if picked { self.control_that_is_on().into() } else { rgb(0).alpha(0.0) };
        let view = half_of_a_row().py(PADDING_OF_HALF_A_ROW).gap(PADDING_OF_HALF_A_ROW).radius(self.corner(18.0));
        let surface = Surface::filled(self.ground_of_a_choice(picked)).with_an_edge(3.0, outline);
        let view = self
            .painted(view, name, surface)
            .role("radio")
            .label(name)
            .checked(picked)
            .press_scale(0.98)
            .pick(press)
            .child(self.small_picture(picture, name, 10.0).w_full())
            .child(name_and_mark);
        Choice { is_picked: picked, ..Choice::from(view) }
    }

    pub fn options_in_two_columns(&self, options: impl IntoIterator<Item = Choice>) -> El {
        const COLUMNS: usize = 2;
        const GAP_WITHOUT_A_GROUP: f32 = 10.0;
        let gap = self.group.map_or(GAP_WITHOUT_A_GROUP, |group| group.gap);
        let ground = self.ground_of_a_choice(false);
        let empty = || if self.group.is_some() { half_of_a_row().fill(ground) } else { half_of_a_row() };
        let mut options: Vec<Choice> = options.into_iter().collect();
        let rows = options.len().div_ceil(COLUMNS);
        options.resize_with(rows * COLUMNS, || Choice::from(empty()));
        let mut cells = options.into_iter().enumerate().map(|(i, Choice { view, is_picked, .. })| {
            let Some(group) = self.group else { return view };
            view.corners(if is_picked {
                [group.corner_when_picked.unwrap_or(group.corner_at_the_ends); 4]
            } else {
                group.corners([i / COLUMNS, rows], [i % COLUMNS, COLUMNS])
            })
        });
        let rows = (0..rows).map(|_| row().w_full().gap(gap).children(cells.by_ref().take(COLUMNS)));
        let grid = col().w_full().gap(gap).children(rows);
        match self.group.filter(|group| group.gap == 0.0) {
            Some(group) => grid.radius(group.corner_at_the_ends).fill(ground),
            None => grid,
        }
    }

    pub fn choice(
        &self,
        title: &str,
        about: &str,
        picked: bool,
        press: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> Choice {
        let view =
            row().w_full().px(self.padding_of_an_option()).py(13.0).gap(14.0).items_center().radius(self.corner(18.0));
        let view = self
            .painted(view, title, Surface::filled(self.ground_of_a_choice(picked)))
            .role("radio")
            .label(title)
            .checked(picked)
            .press_scale(0.98)
            .pick(press)
            .child(self.title_and_about(title, about))
            .child(self.mark_of_a_choice(picked));
        Choice { is_picked: picked, ..Choice::from(view) }
    }

    fn mark_of_a_tick(&self, title: &str, is_on: bool, has_room: bool) -> El {
        const LARGEST_TIMES_THE_LETTERS: f32 = 1.4;
        let on = self.control_that_is_on();
        let unseen = rgb(0).alpha(0.0);
        let (ground, ring) = match (is_on, has_room) {
            (true, _) => (on.into(), on.into()),
            (false, true) => (unseen, self.soft_ink(0.45)),
            (false, false) => (unseen, unseen),
        };
        let size = 24.0 * self.times_the_letters.clamp(AS_DESIGNED, LARGEST_TIMES_THE_LETTERS);
        let mark = el().size(size, size).radius(self.corner(7.0)).center();
        self.painted(mark, title, Surface::filled(ground).with_an_edge(2.0, ring))
            .children(is_on.then(|| Icon::Check.draw(size * 0.72, self.page)))
    }

    pub fn row_to_tick(
        &self,
        Tick { title, value, is_on, has_room, is_held }: Tick,
        handle: Option<El>,
        press: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> El {
        let ink_of_the_title = if has_room { self.ink.into() } else { self.soft_ink(0.78) };
        let label = if value.is_empty() { title.to_owned() } else { format!("{title}, {value}") };
        let value = (!value.is_empty()).then(|| self.print(value, 15.0, 400.0, self.soft_ink(0.78)));
        let title_and_value = row()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .flex_wrap()
            .gaps(14.0, 1.0)
            .items_center()
            .justify_between()
            .child(self.print(title, 17.0, 600.0, ink_of_the_title).wrap().shrink())
            .children(value);
        let tick = row()
            .grow(1.0)
            .min_w(0.0)
            .min_h(54.0)
            .py(6.0)
            .pl(self.padding_of_an_option())
            .pr(if handle.is_some() { 4.0 } else { self.padding_of_an_option() })
            .gap(14.0)
            .items_center()
            .role("checkbox")
            .label(label)
            .checked(is_on)
            .disabled(!has_room)
            .pick(press)
            .child(self.mark_of_a_tick(title, is_on, has_room))
            .child(title_and_value);
        let row_of_a_tick = row().w_full().items_stretch().radius(self.corner(18.0));
        let ground = Surface::filled(self.ground_of_a_choice(false));
        let surface = if is_held { ground.with_an_edge(2.0, self.picked) } else { ground };
        self.painted(row_of_a_tick, title, surface).child(tick).children(handle)
    }

    pub fn between_options(&self) -> f32 {
        self.group.map_or(GAP_IN_A_SECTION, |group| group.gap)
    }

    pub fn chip(&self, words: &str, picked: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let (fill, ink) = if picked { (self.picked.into(), self.ink_on_picked) } else { (self.tint(0.12), self.ink) };
        let height = self.tall_enough(self.with_room_for(15.0, 44.0));
        let chip = el().h(height).px(15.0).center().radius(self.half_of_its_height(height / 2.0));
        self.painted(chip, words, Surface::filled(fill))
            .role("radio")
            .checked(picked)
            .press_scale(0.95)
            .pick(press)
            .child(self.print(words, 15.0, 600.0, ink))
    }

    pub fn heading(&self, words: &str) -> El {
        let (size, weight) = self.titles.of_a_section;
        let words = |ink: Color| self.title(words, size, weight, ink);
        let quiet = self.titles.are_quiet_over_a_section;
        self.beside_a_group(words(if quiet { self.soft_ink(0.78) } else { self.ink.into() }).wrap().w_full())
    }

    pub fn section(&self, title: &str) -> El {
        col().w_full().gap(GAP_IN_A_SECTION).child(self.heading(title))
    }

    pub fn note(&self, words: &str) -> El {
        self.beside_a_group(self.print(words, 14.5, 400.0, self.soft_ink(0.78)).wrap().w_full())
    }

    pub fn link(&self, words: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        self.link_around(words, self.print(words, 17.0, 600.0, self.ink).wrap().shrink(), press)
    }

    pub fn link_and_about(&self, title: &str, about: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        self.link_around(title, self.title_and_about(title, about), press)
    }

    fn link_around(&self, name: &str, words: El, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let link = row()
            .w_full()
            .min_h(54.0)
            .py(8.0)
            .px(self.padding_of_an_option())
            .gap(10.0)
            .items_center()
            .justify_between()
            .radius(self.corner(18.0));
        self.painted(link, name, Surface::filled(self.tint(0.07)))
            .role("button")
            .press_scale(0.98)
            .tap(press)
            .child(words)
            .child(Icon::Right.draw(18.0, self.ink))
    }

    pub fn link_with_a_picture(
        &self,
        picture: &Pixels,
        [title, about]: [&str; 2],
        label: &str,
        press: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> El {
        const WIDTH: f32 = 64.0;
        const PADDING: f32 = 12.0;
        let corner = self.group.map_or(self.corner(18.0), |group| group.corner_at_the_ends);
        let link = row().w_full().px(PADDING).py(PADDING).gap(14.0).items_center().radius(corner);
        self.painted(link, title, Surface::filled(self.ground_of_a_choice(false)))
            .role("button")
            .label(label)
            .press_scale(0.98)
            .tap(press)
            .child(self.small_picture(picture, title, 8.0).w(WIDTH))
            .child(self.title_and_about(title, about))
            .child(Icon::Right.draw(18.0, self.ink))
    }

    pub fn field(&self, edit: &TextEdit, hint: &str, lens: impl Fn(&mut State) -> &mut TextEdit + 'static) -> El {
        let field = text_input(edit, style(self.font, 16.0 * self.times_the_letters, 400.0))
            .key("field")
            .label(hint)
            .placeholder(hint, self.soft_ink(0.7))
            .color(self.ink.into())
            .w_full()
            .h(self.with_room_for(16.0, 50.0))
            .px(16.0)
            .py(14.0)
            .radius(self.corner(16.0))
            .on_edit(lens);
        self.painted(field, hint, Surface::filled(self.tint(0.12)))
    }

    pub fn page(&self, cx: &Cx<State>, title: &str, key: &str, content: El) -> El {
        let [top, _, bottom, _] = cx.safe_area();
        let back = self.icon_button(self.arrow_back, "Back", |s, _| {
            s.back();
        });
        let (size, weight) = self.titles.of_a_page;
        let bar = row()
            .w_full()
            .pt(top + 4.0)
            .pl(6.0)
            .pr(self.margin)
            .items_center()
            .child(back)
            .child(self.title(title, size, weight, self.ink).wrap().shrink());
        let body = content.w_full().px(self.margin).pt(10.0).pb(bottom.max(cx.keyboard_inset()) + 32.0);
        col()
            .key(key)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(self.page.into())
            .child(bar)
            .child(col().key("scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(body))
    }

    pub fn surface_of_the_cities(&self) -> Surface {
        const LINE_THAT_PARTS_INK_FROM_INK: f32 = 1.4;
        let surface = Surface::filled(self.bar_and_cities);
        if self.brush.is_some() {
            surface.with_an_edge(LINE_THAT_PARTS_INK_FROM_INK, self.panel_edge())
        } else {
            surface
        }
    }

    pub fn uneven_edges_of_a_picture(&self, name: &str, around: impl Into<Color>) -> Option<El> {
        self.brush.map(|brush| brush.page_around_a_picture(name, around.into()))
    }

    pub fn most_it_reaches_in(&self, surface: Surface) -> f32 {
        self.brush.map_or(0.0, |brush| brush.most_it_reaches_in(surface))
    }

    pub fn surface_over_the_map(&self) -> Surface {
        Surface::filled(self.panel_over_the_map).with_an_edge(1.0, self.panel_edge())
    }

    pub fn panel(&self, name: &str) -> El {
        self.painted(col().key(name.to_owned()).radius(self.corner_of_a_panel), name, self.surface_over_the_map())
    }

    pub fn smallest_print(&self, words: impl Into<String>) -> El {
        let (size, weight) = SMALLEST_PRINT;
        self.print(words, size, weight, self.soft_ink(0.82))
    }

    pub fn width_of_the_smallest_print(&self, words: &str) -> f32 {
        let (size, weight) = SMALLEST_PRINT;
        self.width_of(words, size, weight)
    }
}
