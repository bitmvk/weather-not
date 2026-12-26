mod air;
mod card;
mod hours;
mod letters;
mod week;
pub mod widget;

pub use air::{Climate, FindTheWeather, WeatherBehindAPage, sky_over, weather_that_leaves_as_the_page_scrolls};
pub use card::Marks;
pub use hours::{hours, hours_and_what_their_card_may_reach_over};
pub use letters::{Letters, Size};
pub use week::week;

use crate::report::{Detail, NextTwoHours};
use crate::ui::palette::Rgb;
use crate::ui::parts::{Icon, SkyInks, wind_arrow};
use crate::ui::theme::Group;
use crate::units::DegreesFromNorth;
use rune::{Color, Curve, Cx, El, col, el, row};

pub const LEAST_FOR_A_FINGER: f32 = 48.0;
const ARROW_OR_DROP: f32 = 16.0;
const LETTERS_THIS_MUCH_LARGER_NEED_THE_WHOLE_WIDTH: f32 = 1.3;
const SMALLEST_TIMES_THE_LETTERS: f32 = 0.85;
const LARGEST_TIMES_THE_LETTERS: f32 = 2.0;

pub fn times_the_letters<S>(cx: &Cx<S>) -> f32 {
    cx.system_text_scale().clamp(SMALLEST_TIMES_THE_LETTERS, LARGEST_TIMES_THE_LETTERS)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub weight_of_a_name: f32,
    pub value: Size,
    pub title: Size,
    pub body: Size,
    pub small: Size,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnIts {
    pub ground: Rgb,
    pub ink: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub ground: Rgb,
    pub ink: Rgb,
    pub quiet: Rgb,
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
pub struct LookOfTheHours {
    pub now: Pair,
    pub sun: Pair,
    pub icon_of_the_sun: Rgb,
    pub corner_of_the_sun: Option<f32>,
    pub picked: Rgb,
    pub around_the_picked: Rgb,
    pub corner_when_picked: f32,
    pub thickness_of_the_line: f32,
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
    pub strength_of_a_ground: f32,
    pub hours: LookOfTheHours,
    pub card: Card,
    pub glide: Curve,
}

impl Look {
    pub fn ground_of_a_block(&self) -> Color {
        self.inks.ground.alpha(self.strength_of_a_ground)
    }

    pub fn width_of_a_group(&self) -> f32 {
        (self.width - 2.0 * self.margin).max(1.0)
    }

    fn has_letters_that_need_the_whole_width(&self) -> bool {
        self.letters.times >= LETTERS_THIS_MUCH_LARGER_NEED_THE_WHOLE_WIDTH
    }

    pub fn item(&self, index: usize, count: usize) -> El {
        row()
            .w_full()
            .min_h(LEAST_FOR_A_FINGER)
            .px(self.padding)
            .py(12.0)
            .gap(12.0)
            .items_center()
            .corners(self.group.corners([index, count], [0, 1]))
            .fill(self.ground_of_a_block())
            .children(self.group.line_above(index, self.padding))
    }

    pub fn group(&self, items: impl IntoIterator<Item = El>) -> El {
        col().w_full().px(self.margin).gap(self.group.gap).children(items)
    }

    fn wind(&self, words: String, from: DegreesFromNorth, ink: Rgb) -> El {
        row().gap(3.0).items_center().child(wind_arrow(from, ink)).child(self.letters.say(words, self.sizes.small, ink))
    }

    pub fn icon(&self, size: f32) -> f32 {
        const MOST_TIMES: f32 = 1.5;
        size * self.letters.times.clamp(1.0, MOST_TIMES)
    }

    fn rain(&self, words: String, ink: Rgb) -> Option<El> {
        let words = Some(words).filter(|words| !words.is_empty())?;
        let size = self.letters.height(self.sizes.small) * 0.8;
        let words = self.letters.say(words, self.sizes.small.weighing(700.0), ink);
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
                self.tile(detail).corners(self.group.corners([i, rows], [k, pair.len()])).fill(self.ground_of_a_block())
            });
            let line = self.group.line_above(i, self.padding);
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
