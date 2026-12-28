use super::scroll::Scroll;
use super::{floating_card, row_of_an_hour};
use crate::ui::app::State;
use crate::ui::parts::FeltPress;
use crate::ui::tide::Side;
use crate::units::{Extent, UnixSeconds};
use rune::{Drag, El, Haptic, ImpactStrength, Phase, RegionToken, RetainedRegion, Tx, el};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

#[derive(Default)]
pub struct Bubble {
    pub side_of_the_row: Side,
    pub is_held: bool,
    has_a_side: bool,
    pub details: RetainedRegion,
    pub marks: floating_card::Marks,
    y_of_the_hours_on_screen: HashMap<Scroll, f32>,
}

impl Bubble {
    pub fn appear_beside_the_row(&mut self) {
        (self.side_of_the_row, self.has_a_side, self.is_held) = (Side::default(), false, false);
    }

    pub fn side_or(&self, side_that_comes_first: Side) -> Side {
        if self.has_a_side { self.side_of_the_row } else { side_that_comes_first }
    }
}

pub trait Marks: Clone + 'static {
    fn x_of_the_line(&self, y: f32) -> f32;
    fn settle(&self, s: &State, y: f32);
    fn grab(&self, s: &mut State, y: f32, were_shown: bool);
    fn follow(&self, s: &State, y: f32);
    fn side_that_comes_first(&self) -> Side {
        Side::Above
    }
    fn also_shows_which_hour_it_is(&self, _: &State) -> Option<RegionToken> {
        None
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub scroll: Scroll,
    pub visible_from_top_to_bottom: [f32; 2],
    pub is_covered: bool,
}

impl Screen {
    pub const OF_AN_EXAMPLE: Screen =
        Screen { scroll: Scroll::Example, visible_from_top_to_bottom: [0.0, 0.0], is_covered: true };
}

#[derive(Clone, Copy, Debug)]
pub struct RoomForABubble {
    pub above: Option<f32>,
    pub below: f32,
}

impl RoomForABubble {
    pub fn below_the_title(from_the_first_row: f32, above: f32, below: f32) -> RoomForABubble {
        let covers_no_title = from_the_first_row >= above;
        RoomForABubble { above: covers_no_title.then_some(above), below }
    }
}

pub fn layer_that_stays_when_empty_so_nothing_after_it_moves(key: &'static str) -> El {
    el().key(key).absolute(0.0, 0.0)
}

pub fn height_that_cuts_no_number(
    least: f32,
    from: f32,
    side: Side,
    numbers: impl IntoIterator<Item = [f32; 2]>,
) -> f32 {
    let is_cut_at = |edge: f32| numbers.into_iter().find(|&[top, bottom]| top < edge && edge < bottom);
    match side {
        Side::Above => is_cut_at(from - least).map_or(least, |[top, _]| from - top),
        Side::Below => is_cut_at(from + least).map_or(least, |[_, bottom]| bottom - from),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlaceOfAnHour {
    pub time: UnixSeconds,
    pub y: f32,
    pub room: RoomForABubble,
}

impl PlaceOfAnHour {
    fn side_of_the_bubble(&self, y_of_the_hours: f32, row: f32, screen: Screen, last: Side) -> Option<Side> {
        let [top, bottom] = screen.visible_from_top_to_bottom;
        let y = y_of_the_hours + self.y;
        let is_out_of_sight = y + row <= top || y >= bottom;
        if is_out_of_sight {
            return None;
        }
        let fits_above = self.room.above.is_some_and(|room| y - room >= top);
        let fits_below = y + row + self.room.below <= bottom;
        Some(match last {
            Side::Above if !fits_above && fits_below => Side::Below,
            Side::Below if !fits_below && fits_above => Side::Above,
            last => last,
        })
    }
}

#[derive(Clone)]
pub struct Grip<M> {
    pub hours: Rc<[PlaceOfAnHour]>,
    pub row: f32,
    pub marks: M,
    pub screen: Screen,
}

impl<M: Marks> Grip<M> {
    pub fn open_row(&self, s: &State) -> Option<usize> {
        let time = s.hour.filter(|_| !self.screen.is_covered)?;
        self.hours.iter().position(|hour| hour.time == time)
    }

    pub fn settle_unless_held(&self, s: &State) {
        if let Some(row) = self.open_row(s).filter(|_| !s.bubble.is_held) {
            self.marks.settle(s, self.middle(row));
        }
    }

    pub fn watch_where_the_hours_are(&self, hours: El) -> El {
        let grip = self.clone();
        hours.on_layout_tx(move |s: &mut State, [_, y, _, _], tx| {
            s.bubble.y_of_the_hours_on_screen.insert(grip.screen.scroll, y);
            let Some(row) = grip.open_row(s) else { return tx.live_only() };
            let last = s.bubble.side_or(grip.marks.side_that_comes_first());
            s.bubble.has_a_side = true;
            match grip.side_of_the_bubble(s, row, last) {
                Some(side) if side == s.bubble.side_of_the_row => tx.live_only(),
                Some(side) => {
                    s.bubble.side_of_the_row = side;
                    start_moving_the_marks(tx);
                }
                None => s.hour = None,
            }
        })
    }

    pub fn row_that_opens_its_hour(&self, row: usize, label: String, is_open: bool) -> El {
        let grip = self.clone();
        row_of_an_hour(self.hours[row].time, label, is_open).pick(move |s, tx| grip.open_or_close(s, row, tx))
    }

    pub fn handle(&self, row: usize, key: &'static str, [from, to]: [f32; 2]) -> El {
        let (tapped, held) = (self.clone(), self.clone());
        el().key(key)
            .absolute(from, 0.0)
            .size(to - from, self.row)
            .pick(move |s, tx| tapped.open_or_close(s, row, tx))
            .on_long_press_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| match drag.phase {
                Phase::Down => held.grab(s, row, drag.y, ImpactStrength::Heavy, tx),
                Phase::Move => held.follow(s, row, drag.y, tx),
                Phase::Up => release(s, tx),
            })
    }

    pub fn thread(&self, row: usize, needs_no_long_press: bool) -> El {
        const REACH_OF_A_FINGER: f32 = 36.0;
        const STILL_MAYBE_A_TAP: f32 = 0.0;
        const DRAGGING: f32 = 1.0;
        let across = [0.0, 0.5, 1.0].map(|part| self.marks.x_of_the_line(self.hours[row].y + part * self.row));
        let Extent { least, most } = Extent::of(across);
        let thread = self.handle(row, "thread", [least - REACH_OF_A_FINGER, most + REACH_OF_A_FINGER]);
        if !needs_no_long_press {
            return thread;
        }
        let grip = self.clone();
        thread.on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| match drag.phase {
            Phase::Move if drag.data == STILL_MAYBE_A_TAP => {
                drag.data = DRAGGING;
                grip.grab(s, row, drag.y, ImpactStrength::Light, tx);
            }
            Phase::Move => grip.follow(s, row, drag.y, tx),
            Phase::Up if drag.data != STILL_MAYBE_A_TAP => release(s, tx),
            Phase::Down | Phase::Up => tx.live_only(),
        })
    }

    fn middle(&self, row: usize) -> f32 {
        self.hours[row].y + self.row / 2.0
    }

    fn side_of_the_bubble(&self, s: &State, row: usize, last: Side) -> Option<Side> {
        let y_of_the_hours = *s.bubble.y_of_the_hours_on_screen.get(&self.screen.scroll)?;
        self.hours[row].side_of_the_bubble(y_of_the_hours, self.row, self.screen, last)
    }

    fn y_and_row_under_the_finger(&self, row_it_landed_on: usize, y_in_that_row: f32) -> (f32, usize) {
        let y = self.hours[row_it_landed_on].y + y_in_that_row;
        let y = y.clamp(self.middle(0), self.middle(self.hours.len() - 1));
        (y, self.hours.iter().rposition(|hour| hour.y <= y).unwrap_or(0))
    }

    fn open_or_close(&self, s: &mut State, row: usize, tx: &mut Tx) {
        if s.hour == Some(self.hours[row].time) {
            s.hour = None;
        } else {
            self.open(s, row, tx);
        }
    }

    fn open(&self, s: &mut State, row: usize, tx: &mut Tx) {
        if let Some(side) = self.side_of_the_bubble(s, row, self.marks.side_that_comes_first()) {
            s.hour = Some(self.hours[row].time);
            (s.bubble.side_of_the_row, s.bubble.has_a_side) = (side, true);
            start_moving_the_marks(tx);
        }
    }

    fn grab(&self, s: &mut State, row: usize, y: f32, feel: ImpactStrength, tx: &mut Tx) {
        let (y, row) = self.y_and_row_under_the_finger(row, y);
        let were_shown = s.hour.is_some();
        tx.haptic(Haptic::Impact(feel));
        self.open(s, row, tx);
        s.bubble.is_held = s.hour == Some(self.hours[row].time);
        if s.bubble.is_held {
            self.marks.grab(s, y, were_shown);
        }
    }

    fn follow(&self, s: &mut State, row: usize, y: f32, tx: &mut Tx) {
        tx.live_only();
        if !s.bubble.is_held {
            return;
        }
        let (y, row) = self.y_and_row_under_the_finger(row, y);
        let time = self.hours[row].time;
        let is_another_hour = s.hour.is_some_and(|open| open != time);
        if is_another_hour && let Some(side) = self.side_of_the_bubble(s, row, self.marks.side_that_comes_first()) {
            (s.hour, s.bubble.side_of_the_row) = (Some(time), side);
            start_moving_the_marks(tx);
            tx.haptic(Haptic::Selection);
            tx.retained_only(s.bubble.details.token());
            if let Some(region) = self.marks.also_shows_which_hour_it_is(s) {
                tx.invalidate_region(region);
            }
        }
        self.marks.follow(s, y);
    }
}

fn release(s: &mut State, tx: &mut Tx) {
    s.bubble.is_held = false;
    start_moving_the_marks(tx);
}

fn start_moving_the_marks(tx: &mut Tx) {
    let next_frame = Duration::from_millis(16);
    tx.wake_after(next_frame);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: f32 = 25.0;
    const BUBBLE: f32 = 110.0;
    const SCREEN: Screen =
        Screen { scroll: Scroll::Forecast, visible_from_top_to_bottom: [30.0, 730.0], is_covered: false };

    fn side(y_on_screen: f32, above: Option<f32>, last: Side) -> Option<Side> {
        let hour = PlaceOfAnHour { time: 0, y: 700.0, room: RoomForABubble { above, below: BUBBLE } };
        hour.side_of_the_bubble(y_on_screen - 700.0, ROW, SCREEN, last)
    }

    #[test]
    fn a_bubble_stays_on_screen_while_its_hour_does() {
        let side = |y, last| side(y, Some(BUBBLE), last);
        assert_eq!(side(400.0, Side::Above), Some(Side::Above));
        assert_eq!(side(400.0, Side::Below), Some(Side::Below));
        assert_eq!(side(100.0, Side::Above), Some(Side::Below));
        assert_eq!(side(650.0, Side::Below), Some(Side::Above));
        assert_eq!(side(4.0, Side::Below), None);
        assert_eq!(side(731.0, Side::Above), None);
    }

    #[test]
    fn a_bubble_fits_wherever_its_row_can_be() {
        for y in (6..730).map(|y| y as f32) {
            for before in [Side::Above, Side::Below] {
                let fits = match side(y, Some(BUBBLE), before).unwrap() {
                    Side::Above => y - BUBBLE >= 30.0,
                    Side::Below => y + ROW + BUBBLE <= 730.0,
                };
                assert!(fits, "{y} {before:?}");
            }
        }
    }

    #[test]
    fn a_bubble_that_would_cover_the_title_goes_below() {
        assert_eq!(side(400.0, None, Side::Above), Some(Side::Below));
        assert_eq!(side(700.0, None, Side::Above), Some(Side::Above), "there is no room below either");
    }
}
