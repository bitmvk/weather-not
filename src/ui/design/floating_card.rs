use super::{button_that_closes_the_details_and_reads_them_aloud, slide};
use crate::interpolation::{lerp, neighbours_and_part_between};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::tide::Side;
use crate::weather::Hour;
use rune::{Curve, Cx, El, Live, Transition, el};
use std::rc::Rc;

pub const FROM_THE_ROW: f32 = 8.0;

pub struct Marks {
    picked_row: Live<[f32; 2]>,
    dot: Live<[f32; 2]>,
    card_with_its_top_at_the_row: Live<[f32; 2]>,
    from_there_to_its_side_of_the_row: Live<[f32; 2]>,
}

impl Default for Marks {
    fn default() -> Marks {
        let live = || Live::new([0.0; 2]);
        Marks {
            picked_row: live(),
            dot: live(),
            card_with_its_top_at_the_row: live(),
            from_there_to_its_side_of_the_row: live(),
        }
    }
}

#[derive(Clone)]
pub struct Line {
    pub y_and_x: Rc<[[f32; 2]]>,
    pub row: f32,
    pub height_of_the_card: f32,
    pub height_of_the_heads: f32,
}

pub fn room_for_a_card(tall: f32) -> f32 {
    tall + FROM_THE_ROW
}

pub fn x_of_the_line(y_and_x: &[[f32; 2]], y: f32) -> f32 {
    let (from, to, part) = neighbours_and_part_between(y_and_x, |point| point[0], y);
    lerp(from[1], to[1], part)
}

impl Line {
    fn foot_of_a_card_above(&self, top_of_the_row: f32) -> f32 {
        const CLEAR_OF_THE_HEADS: f32 = 4.0;
        let foot = top_of_the_row - FROM_THE_ROW;
        let cuts_the_heads = (-self.height_of_the_heads..0.0).contains(&foot);
        if cuts_the_heads { -self.height_of_the_heads - CLEAR_OF_THE_HEADS } else { foot }
    }

    fn put(&self, marks: &Marks, y: f32, side: Side, move_to: fn(&Live<[f32; 2]>, [f32; 2]) -> bool) {
        let top = y - self.row / 2.0;
        move_to(&marks.picked_row, [0.0, top]);
        move_to(&marks.dot, [slide::Marks::x_of_the_line(self, y), y]);
        move_to(&marks.card_with_its_top_at_the_row, [0.0, top]);
        let from_the_row = match side {
            Side::Above => self.foot_of_a_card_above(top) - self.height_of_the_card - top,
            Side::Below => self.row + FROM_THE_ROW,
        };
        marks.from_there_to_its_side_of_the_row.set([0.0, from_the_row]);
    }
}

impl slide::Marks for Line {
    fn x_of_the_line(&self, y: f32) -> f32 {
        x_of_the_line(&self.y_and_x, y)
    }

    fn settle(&self, s: &State, y: f32) {
        self.put(&s.bubble.marks, y, s.bubble.side_of_the_row, Live::set);
    }

    fn grab(&self, s: &mut State, y: f32, _: bool) {
        self.follow(s, y);
    }

    fn follow(&self, s: &State, y: f32) {
        self.put(&s.bubble.marks, y, s.bubble.side_of_the_row, Live::snap);
    }
}

pub fn picked_row(s: &State, look: El, glide: Curve) -> El {
    look.key("picked")
        .absolute(0.0, 0.0)
        .live_offset(s.bubble.marks.picked_row.smooth_with(glide))
        .transition(Transition::opacity())
}

pub fn dot(s: &State, look: El, size: f32, glide: Curve) -> El {
    look.key("dot")
        .absolute(-size / 2.0, -size / 2.0)
        .size(size, size)
        .radius(size / 2.0)
        .live_offset(s.bubble.marks.dot.smooth_with(glide))
        .transition(Transition::scale(0.3).combined(Transition::opacity()))
}

pub struct Card {
    pub look: El,
    pub left: f32,
    pub size: [f32; 2],
    pub more_away_from_the_row: [f32; 2],
    pub glide: Curve,
}

pub fn card(s: &State, card: Card, words: impl Fn(&Report, &Hour) -> El + 'static) -> El {
    let marks = &s.bubble.marks;
    let Card { look, left, size: [wide, tall], more_away_from_the_row: [more_above, more_below], glide } = card;
    let whole = more_above + tall + more_below;
    let details = s.bubble.details.view("details", move |s: &State, _: &mut Cx<State>| {
        let Some(report) = s.report() else { return el() };
        let hour = s.hour.and_then(|time| report.forecast.hours.iter().find(|hour| hour.time == time));
        hour.map_or_else(el, |hour| {
            button_that_closes_the_details_and_reads_them_aloud(&report, hour)
                .key("bubble")
                .size(wide, whole)
                .child(words(&report, hour).size(wide, tall))
        })
    });
    let look = look
        .absolute(0.0, -more_above)
        .size(wide, whole)
        .live_offset(marks.from_there_to_its_side_of_the_row.smooth_with(glide))
        .child(details.size(wide, whole));
    el().key("place")
        .absolute(left, 0.0)
        .size(wide, tall)
        .live_offset(marks.card_with_its_top_at_the_row.smooth_with(glide))
        .transition(Transition::scale(0.9).combined(Transition::opacity()))
        .child(look)
}
