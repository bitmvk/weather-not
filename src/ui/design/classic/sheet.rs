use super::marks::BUBBLE_AND_GAP;
use super::strip::ROW;
use super::{BubbleIsAboveItsRow, PointsScrolled};
use crate::ui::app::State;
use crate::ui::sky::{Look, ROUND_TOP_OF_THE_GROUND};
use crate::units::UnixSeconds;
use rune::{El, Haptic, ScrollPos, ScrollSpec, Tx, col, el};
use std::time::Duration;

const SOON_ENOUGH_TO_BE_THE_NEXT_FRAME: Duration = Duration::from_millis(16);

pub const LIP: f32 = ROUND_TOP_OF_THE_GROUND;

pub type DownThePage = f32;

#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub key: &'static str,
    pub width: f32,
    pub start: DownThePage,
    pub room: [f32; 2],
    pub covered: bool,
}

impl Sheet {
    fn side_of_the_bubble(&self, y_of_the_row: f32, is_above: BubbleIsAboveItsRow) -> Option<BubbleIsAboveItsRow> {
        let ([top, bottom], y) = (self.room, y_of_the_row);
        let is_out_of_sight = y + ROW <= top || y >= bottom;
        if is_out_of_sight {
            return None;
        }
        let fits = |is_above: bool| {
            if is_above { y - BUBBLE_AND_GAP >= top } else { y + ROW + BUBBLE_AND_GAP <= bottom }
        };
        let must_change_sides = !fits(is_above) && fits(!is_above);
        Some(is_above != must_change_sides)
    }
}

impl State {
    pub fn pick_hour(&mut self, time: UnixSeconds, y: DownThePage, sheet: Sheet, tx: &mut Tx) {
        if self.hour == Some(time) {
            self.hour = None;
        } else {
            self.show_hour(time, y, false, sheet, tx);
        }
    }

    pub fn show_hour(&mut self, time: UnixSeconds, y: DownThePage, is_held: bool, sheet: Sheet, tx: &mut Tx) {
        start_moving_the_card(tx);
        tx.read_scroll_offset(sheet.key, move |s: &mut State, at, _| {
            let scrolled: PointsScrolled = at.map_or(0.0, |at| at.offset[1]);
            if let Some(is_above) = sheet.side_of_the_bubble(y - scrolled, true) {
                s.hour = Some(time);
                (s.classic.above, s.classic.held) = (is_above, is_held.then_some(scrolled));
            }
        });
    }

    pub fn slide_hour(&mut self, time: UnixSeconds, y: DownThePage, sheet: Sheet, tx: &mut Tx) {
        let only_the_marks_move = Tx::live_only;
        only_the_marks_move(tx);
        let (Some(old), Some(scrolled)) = (self.hour, self.classic.held) else { return };
        if let Some(is_above) = sheet.side_of_the_bubble(y - scrolled, true)
            && time != old
        {
            (self.hour, self.classic.above) = (Some(time), is_above);
            self.classic.marks.turn(is_above);
            start_moving_the_card(tx);
            tx.haptic(Haptic::Selection);
            let all_that_shows_which_hour_it_is = self.classic.marks.details.token();
            tx.retained_only(all_that_shows_which_hour_it_is);
        }
    }

    pub fn release_hour(&mut self) {
        self.classic.held = None;
    }

    fn follow_the_scrolling(&mut self, scrolled: PointsScrolled, sheet: Sheet, open_row: Option<DownThePage>) -> bool {
        let before = (self.classic.sky_hidden, self.classic.above, self.hour);
        self.classic.sky_hidden = scrolled > sheet.start - sheet.room[0];
        if let (Some(_), Some(y)) = (self.hour, open_row) {
            match sheet.side_of_the_bubble(y - scrolled, self.classic.above) {
                Some(is_above) => self.classic.above = is_above,
                None => self.hour = None,
            }
        }
        before != (self.classic.sky_hidden, self.classic.above, self.hour)
    }
}

fn start_moving_the_card(tx: &mut Tx) {
    tx.wake_after(SOON_ENOUGH_TO_BE_THE_NEXT_FRAME);
}

pub fn view(
    s: &State,
    sheet: Sheet,
    look: &Look,
    is_moving: bool,
    open_row: Option<DownThePage>,
    content_that_covers_the_sky_below_it: El,
) -> El {
    let is_covered = sheet.covered;
    let mut scroll = col()
        .key(sheet.key)
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(content_that_covers_the_sky_below_it);
    if !is_covered {
        scroll = scroll.on_scroll_offset_state(move |s: &mut State, at: ScrollPos, tx: &mut Tx| {
            let has_changed = s.follow_the_scrolling(at.offset[1], sheet, open_row);
            if !has_changed {
                tx.live_only();
            }
        });
    }
    let seen_when_pulled_past_the_end = look.mood.foot();
    el().w_full()
        .h_full()
        .fill(seen_when_pulled_past_the_end.into())
        .children((is_covered || !s.classic.sky_hidden).then(|| look.draw(is_moving && !is_covered)))
        .child(scroll)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: Sheet = Sheet { key: "", width: 360.0, start: 700.0, room: [30.0, 730.0], covered: false };

    #[test]
    fn a_bubble_stays_on_screen_while_its_hour_does() {
        let side = |y, is_above| SHEET.side_of_the_bubble(y, is_above);
        assert_eq!(side(400.0, true), Some(true));
        assert_eq!(side(400.0, false), Some(false));
        assert_eq!(side(100.0, true), Some(false));
        assert_eq!(side(650.0, false), Some(true));
        assert_eq!(side(4.0, false), None);
        assert_eq!(side(731.0, true), None);
    }

    #[test]
    fn a_bubble_fits_wherever_its_row_can_be() {
        for y in (6..730).map(|y| y as f32) {
            for before in [true, false] {
                let is_above = SHEET.side_of_the_bubble(y, before).unwrap();
                let fits = if is_above { y - BUBBLE_AND_GAP >= 30.0 } else { y + ROW + BUBBLE_AND_GAP <= 730.0 };
                assert!(fits, "{y} {before}");
            }
        }
    }
}
