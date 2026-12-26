use super::colors::Colors;
use super::dots::{Dots, is_on_the_chequerboard, threshold};
use super::hours::{Hours, ROW, WORDS_IN_A_ROW};
use super::lettering::print;
use super::look::Look;
use super::sprite::Sprite;
use crate::report::{FactOfAnHour, Report};
use crate::ui::design::slide::RoomForABubble;
use crate::ui::design::{button_that_closes_the_details, details_read_aloud};
use crate::ui::palette::Rgb;
use crate::ui::tide::Side;
use crate::units::ZeroToOne;
use crate::weather::Hour;
use rune::{El, col, el, row};

pub const WIDE: i32 = 118;
const BODY: i32 = 51;
const ARROW: i32 = 5;
const OUTLINE: i32 = 2;
const MOST_EXTRA: i32 = 8;
pub const TALL_WITH_ALL_IT_MAY_NEED: i32 = BODY + MOST_EXTRA + ARROW;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub colors: Colors,
    pub wetness: ZeroToOne,
}

impl Face {
    fn depth_of_the_water(self) -> i32 {
        match self.wetness {
            dry if dry <= 0.0 => 0,
            damp if damp < 0.3 => 3,
            wet if wet < 0.65 => 13,
            _ => 24,
        }
    }

    fn color(self, x: i32, below_the_surface: i32) -> Rgb {
        let is_water = match below_the_surface {
            0.. => true,
            -1 => is_on_the_chequerboard(x, below_the_surface),
            -2 => x % 4 == 0,
            _ => false,
        };
        let is_wet = is_water && self.wetness > 0.0;
        if is_wet { self.colors.deep() } else { self.colors.ground() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub side: Side,
    pub body: i32,
    pub arrow: i32,
    pub face: Face,
    pub last_face: Face,
    pub share_of_the_new_face: ZeroToOne,
}

impl Card {
    pub fn top_of_the_body(side: Side, body: i32) -> i32 {
        match side {
            Side::Above => TALL_WITH_ALL_IT_MAY_NEED - ARROW - body,
            Side::Below => ARROW,
        }
    }

    pub fn from_the_top_of_the_row(side: Side) -> i32 {
        match side {
            Side::Above => -TALL_WITH_ALL_IT_MAY_NEED,
            Side::Below => ROW,
        }
    }

    pub fn nearest_place_for_the_arrow(x: f32) -> i32 {
        const FROM_A_CORNER: i32 = 12;
        (x.round() as i32).clamp(FROM_A_CORNER, WIDE - 1 - FROM_A_CORNER)
    }

    fn has(&self, x: i32, y: i32) -> bool {
        const CUT_FROM_A_CORNER: i32 = 4;
        let y = y - Card::top_of_the_body(self.side, self.body);
        if (0..self.body).contains(&y) {
            let from_the_corner = x.min(WIDE - 1 - x) + y.min(self.body - 1 - y);
            return (0..WIDE).contains(&x) && from_the_corner >= CUT_FROM_A_CORNER;
        }
        let into_the_arrow = if self.side == Side::Above { y - self.body } else { -1 - y };
        (0..ARROW).contains(&into_the_arrow) && (x - self.arrow).abs() <= ARROW - into_the_arrow
    }

    pub fn paint(&self) -> Dots {
        let bottom = Card::top_of_the_body(self.side, self.body) + self.body;
        Dots::paint(WIDE as usize, TALL_WITH_ALL_IT_MAY_NEED as usize, |x, y| {
            let has_all_at =
                |far: i32| [[far, 0], [-far, 0], [0, far], [0, -far]].into_iter().all(|[i, j]| self.has(x + i, y + j));
            if !self.has(x, y) {
                return None;
            }
            if !has_all_at(1) {
                return Some(self.face.colors.ground());
            }
            let threshold_unlike_that_of_the_light = threshold(x * 3 + 1, y * 5);
            let is_new = threshold_unlike_that_of_the_light < self.share_of_the_new_face;
            let face = if is_new { self.face } else { self.last_face };
            if !has_all_at(OUTLINE) {
                return Some(face.colors.ink());
            }
            Some(face.color(x, y - (bottom - face.depth_of_the_water())))
        })
    }
}

pub fn body_that_cuts_no_words(hours: &Hours, row: usize, side: Side) -> i32 {
    let ends_in_words = |body: &i32| {
        let top = hours.rows[row].top;
        let others = hours.rows.iter().enumerate().filter(|&(i, _)| i != row);
        others.map(|(_, other)| WORDS_IN_A_ROW.map(|dots| other.top + dots)).any(|[from, to]| match side {
            Side::Above => (from - OUTLINE + 1..to).contains(&(top - ARROW - body)),
            Side::Below => (from + 1..to + OUTLINE).contains(&(top + ROW + ARROW + body)),
        })
    };
    (BODY..=BODY + MOST_EXTRA).find(|body| !ends_in_words(body)).unwrap_or(BODY)
}

pub fn room_beside(hours: &Hours, row: usize) -> RoomForABubble {
    const CLEAR_OF_THE_COLUMN_NAMES: i32 = 2;
    let room = |side| ARROW + body_that_cuts_no_words(hours, row, side);
    let [above, below] = [room(Side::Above), room(Side::Below)];
    let covers_no_title = hours.rows[row].top - above >= CLEAR_OF_THE_COLUMN_NAMES;
    let raster = hours.look.raster;
    RoomForABubble { above: covers_no_title.then_some(raster.points(above)), below: raster.points(below) }
}

pub fn words(look: Look, report: &Report, hour: &Hour, colors: Colors, side: Side, body: i32) -> El {
    const SPACE_AT_THE_SIDES: f32 = 16.0;
    const SPACE_ON_TOP: f32 = 10.0;
    let raster = look.raster;
    let gap = 8.0 + raster.points(body - BODY);
    button_that_closes_the_details()
        .key("bubble")
        .absolute(0.0, raster.points(Card::top_of_the_body(side, body)))
        .size(raster.points(WIDE), raster.points(body))
        .px(SPACE_AT_THE_SIDES)
        .pt(SPACE_ON_TOP)
        .gap(gap)
        .child(sky_and_fall(look, report, hour, colors.ink()))
        .child(facts(look, report, hour, colors.ink()))
        .child(details_read_aloud(report, hour))
}

fn label(words: impl Into<String>, ink: Rgb) -> El {
    print(words, 11.5, 400.0, ink)
}

fn sky_and_fall(look: Look, report: &Report, hour: &Hour, ink: Rgb) -> El {
    let two_rows = |big: String, small: Option<String>| {
        col().child(look.big(big, 26.0, ink)).children(small.map(|small| label(small, ink)))
    };
    let fall = report.fall_in(hour);
    let what = fall.name();
    let (big, small) = match fall.chance {
        Some(chance) => (chance, format!("{} {what}", fall.amount_with_unit)),
        None => (fall.amount_with_unit, what.to_owned()),
    };
    let margin = hour.margin.map(|margin| format!("temp {}", report.units.margin_in_words(margin)));
    row()
        .w_full()
        .h(38.0)
        .gap(5.0)
        .items_center()
        .child(Sprite::of(hour.sky, report.is_dark(hour)).draw(look.raster, ink))
        .child(two_rows(hour.sky.name().to_owned(), margin))
        .child(el().grow(1.0))
        .child(two_rows(big, Some(small)).items_end())
}

fn facts(look: Look, report: &Report, hour: &Hour, ink: Rgb) -> El {
    let fact = |fact: FactOfAnHour| {
        col().items_center().child(look.big(fact.value, 20.0, ink)).child(label(fact.name_in_short, ink))
    };
    row().w_full().justify_between().children(report.facts_of(hour).into_iter().map(fact))
}
