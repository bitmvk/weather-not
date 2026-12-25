mod card;
mod hours;
mod letters;
mod week;

pub use card::Marks;
pub use hours::{hours, hours_and_what_their_card_may_reach_over};
pub use letters::{Letters, Size};
pub use week::week;

use crate::report::{Detail, NextTwoHours};
use crate::ui::palette::Rgb;
use crate::ui::parts::{Icon, SkyInks, wind_arrow};
use crate::units::DegreesFromNorth;
use rune::{Color, Cx, El, Spring, col, el, row};

pub const LEAST_FOR_A_FINGER: f32 = 48.0;
const LETTERS_THIS_MUCH_LARGER_NEED_THE_WHOLE_WIDTH: f32 = 1.3;
const SMALLEST_TIMES_THE_LETTERS: f32 = 0.85;
const LARGEST_TIMES_THE_LETTERS: f32 = 2.0;

pub fn times_the_letters<S>(cx: &Cx<S>) -> f32 {
    cx.system_text_scale().clamp(SMALLEST_TIMES_THE_LETTERS, LARGEST_TIMES_THE_LETTERS)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub value: Size,
    pub title: Size,
    pub body: Size,
    pub small: Size,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub ground: Rgb,
    pub ink: Rgb,
    pub quiet: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub gap: f32,
    pub corner_at_the_ends: f32,
    pub corner_inside: f32,
    pub corner_when_picked: f32,
    pub line_between: Option<Rgb>,
}

#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub inks: Pair,
    pub corner: f32,
    pub shadow: Shadow,
}

#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    pub down: f32,
    pub blur: f32,
    pub color: Color,
}

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub letters: Letters,
    pub sizes: Sizes,
    pub width: f32,
    pub margin: f32,
    pub padding: f32,
    pub inks: Pair,
    pub accent: Rgb,
    pub track: Rgb,
    pub sky: SkyInks,
    pub group: Group,
    pub card: Card,
    pub glide: Spring,
}

impl Look {
    pub fn width_of_a_group(&self) -> f32 {
        (self.width - 2.0 * self.margin).max(1.0)
    }

    fn has_letters_that_need_the_whole_width(&self) -> bool {
        self.letters.times >= LETTERS_THIS_MUCH_LARGER_NEED_THE_WHOLE_WIDTH
    }

    fn corners(&self, [row, rows]: [usize; 2], [column, columns]: [usize; 2]) -> [f32; 4] {
        let Group { corner_at_the_ends, corner_inside, .. } = self.group;
        let (top, bottom) = (row == 0, row + 1 == rows);
        let (left, right) = (column == 0, column + 1 == columns);
        [top && left, top && right, bottom && right, bottom && left]
            .map(|is_a_corner_of_the_group| if is_a_corner_of_the_group { corner_at_the_ends } else { corner_inside })
    }

    fn line_above(&self, row: usize) -> Option<El> {
        let line = self.group.line_between.filter(|_| row > 0)?;
        Some(el().pin(Some(self.padding), Some(0.0), Some(self.padding), None).h(1.0).fill(line.into()))
    }

    pub fn item(&self, index: usize, count: usize) -> El {
        row()
            .w_full()
            .min_h(LEAST_FOR_A_FINGER)
            .px(self.padding)
            .py(12.0)
            .gap(12.0)
            .items_center()
            .corners(self.corners([index, count], [0, 1]))
            .fill(self.inks.ground.into())
            .children(self.line_above(index))
    }

    pub fn group(&self, items: impl IntoIterator<Item = El>) -> El {
        col().w_full().px(self.margin).gap(self.group.gap).children(items)
    }

    fn wind(&self, words: String, from: DegreesFromNorth, ink: Rgb) -> El {
        row().gap(3.0).items_center().child(wind_arrow(from, ink)).child(self.letters.say(words, self.sizes.small, ink))
    }

    fn rain(&self, words: String) -> Option<El> {
        let words = Some(words).filter(|words| !words.is_empty())?;
        let size = self.letters.height(self.sizes.small) * 0.8;
        let words = self.letters.say(words, self.sizes.small.weighing(700.0), self.accent);
        Some(row().gap(2.0).items_center().child(Icon::Drop.draw(size, self.accent)).child(words))
    }

    pub fn rain_soon(&self, soon: &NextTwoHours) -> El {
        const TALLEST: f32 = 44.0;
        const LEAST: f32 = 4.0;
        const POURS_FROM: f32 = 2.5;
        let amounts = &soon.millimetres_per_hour_by_quarter;
        let most = amounts.iter().copied().fold(POURS_FROM, f32::max);
        let bars = amounts.iter().map(|amount| {
            let tall = (amount / most * TALLEST).max(LEAST);
            let color = if *amount > 0.0 { self.accent } else { self.track };
            el().grow(1.0).h(tall).radius(4.0).fill(color.into())
        });
        let time = |words: &str| self.letters.say(words, self.sizes.small, self.inks.quiet);
        col()
            .w_full()
            .gap(8.0)
            .child(self.letters.tell(&soon.sentence, self.sizes.title, self.inks.ink))
            .child(row().w_full().h(TALLEST).gap(6.0).items_end().children(bars))
            .child(row().w_full().justify_between().child(time("Now")).child(time("+1 hour")).child(time("+2 hours")))
    }

    pub fn details(&self, details: &[Detail]) -> El {
        let columns = if self.has_letters_that_need_the_whole_width() { 1 } else { 2 };
        let rows = details.len().div_ceil(columns);
        self.group(details.chunks(columns).enumerate().map(|(i, pair)| {
            let tiles = pair.iter().enumerate().map(|(k, detail)| {
                self.tile(detail).corners(self.corners([i, rows], [k, pair.len()])).fill(self.inks.ground.into())
            });
            let line = self.line_above(i);
            row().w_full().items_stretch().gap(self.group.gap).children(tiles).children(line)
        }))
    }

    fn tile(&self, Detail { value, name, note }: &Detail) -> El {
        let note = Some(note).filter(|note| !note.is_empty());
        col()
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .px(self.padding)
            .py(14.0)
            .child(self.letters.tell(*name, self.sizes.small, self.inks.quiet))
            .child(self.letters.tell(value, self.sizes.value, self.inks.ink))
            .children(note.map(|note| self.letters.tell(note, self.sizes.small, self.inks.quiet)))
    }
}
