mod air;
mod card;
mod hours;
mod letters;
pub mod widget;

pub use air::{Climate, WEATHER_IS_GONE_AFTER};
pub use hours::{HoursInABlock, hours_in_a_block};
pub use letters::{Letters, Size};

use crate::report::{NextTwoHours, Subject};
use crate::ui::design::LETTERS_THIS_MUCH_LARGER_NEED_THE_WHOLE_WIDTH;
use crate::ui::palette::Rgb;
use crate::ui::parts::{Icon, SkyInks, wind_arrow};
use crate::units::DegreesFromNorth;
use rune::{Color, Curve, El, col, el, row};

pub const LEAST_FOR_A_FINGER: f32 = 48.0;
pub const GAP: f32 = 12.0;
const ARROW_OR_DROP: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub weight_of_a_name: f32,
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
    pub now: Option<OnIts>,
    pub icon_of_the_sun: Rgb,
    pub picked: Rgb,
    pub corner_of_a_row: f32,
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
    pub corner: f32,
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

    pub fn say(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.letters.say(words, size, ink)
    }

    pub fn tell(&self, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.letters.tell(words, size, ink)
    }

    pub fn tell_within_a_group(&self, padding: f32, words: impl Into<String>, size: Size, ink: Rgb) -> El {
        self.letters.tell_within(self.width_of_a_group() - 2.0 * padding, words, size, ink)
    }

    pub fn letters_no_larger_than(&self, most: f32) -> Letters {
        Letters { times: self.letters.times.min(most), ..self.letters }
    }

    pub fn beside_the_edges(&self, block: El) -> El {
        el().w_full().px(self.margin).pb(GAP).child(block)
    }

    pub fn has_letters_that_need_the_whole_width(&self) -> bool {
        self.letters.times >= LETTERS_THIS_MUCH_LARGER_NEED_THE_WHOLE_WIDTH
    }

    fn wind(&self, words: String, from: DegreesFromNorth, ink: Rgb) -> El {
        row().gap(3.0).items_center().child(wind_arrow(from, ink)).child(self.letters.say(words, self.sizes.small, ink))
    }

    pub fn icon(&self, size: f32) -> f32 {
        const MOST_TIMES: f32 = 1.5;
        size * self.letters.times.clamp(1.0, MOST_TIMES)
    }

    pub fn rain(&self, words: String, ink: Rgb) -> Option<El> {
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

    pub fn two_by_two(&self, gap: f32, tiles: Vec<El>) -> El {
        let columns = if self.has_letters_that_need_the_whole_width() { 1 } else { 2 };
        let mut tiles = tiles.into_iter();
        let rows = std::iter::from_fn(|| {
            let pair: Vec<El> = tiles.by_ref().take(columns).collect();
            (!pair.is_empty()).then(|| row().w_full().items_stretch().gap(gap).children(pair))
        });
        col().w_full().px(self.margin).gap(gap).children(rows.collect::<Vec<_>>())
    }
}

pub fn icon_of(subject: Subject) -> Icon {
    match subject {
        Subject::Humidity => Icon::Drop,
        Subject::DewPoint => Icon::Dew,
        Subject::PeakUv => Icon::Sunny,
        Subject::AirQuality => Icon::Leaf,
        Subject::Pressure => Icon::Dial,
        Subject::Visibility => Icon::Eye,
        Subject::GustsNow | Subject::TopGust => Icon::Gusts,
        Subject::WindNow | Subject::StrongestWind => Icon::Wind,
        Subject::CloudCover => Icon::Cloud,
        Subject::Daylight | Subject::NextSunrise => Icon::Horizon,
        Subject::LikelyRange => Icon::Heat,
        Subject::RainAndSnow => Icon::Rain,
        Subject::Moon => Icon::Night,
    }
}
