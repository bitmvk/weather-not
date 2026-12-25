use super::rows::ROW;
use crate::ui::app::State;
use crate::ui::design::classic::marks::Line;
use crate::ui::design::classic::sheet::Sheet;
use crate::ui::parts::FeltPress;
use crate::units::UnixSeconds;
use rune::{Drag, El, Haptic, ImpactStrength, Phase, Tx, el};
use std::rc::Rc;

const REACH_OF_A_FINGER_BESIDE_THE_LINE: f32 = 36.0;

#[derive(Clone, Copy)]
pub struct TopOfAnHour {
    pub time: UnixSeconds,
    pub y: f32,
}

#[derive(Clone)]
pub struct Grip {
    pub hours: Rc<[TopOfAnHour]>,
    pub line: Line,
    pub sheet: Sheet,
}

struct UnderTheFinger {
    y: f32,
    time: UnixSeconds,
    down_the_page: f32,
}

impl Grip {
    fn find(&self, row: usize, y_in_the_row: f32) -> UnderTheFinger {
        let hours = &self.hours;
        let middle = |hour: TopOfAnHour| hour.y + ROW / 2.0;
        let y = (hours[row].y + y_in_the_row).clamp(middle(hours[0]), middle(hours[hours.len() - 1]));
        let hour = hours.iter().rfind(|hour| hour.y <= y).unwrap_or(&hours[0]);
        UnderTheFinger { y, time: hour.time, down_the_page: self.sheet.start + hour.y }
    }

    fn grab(&self, s: &mut State, row: usize, y: f32, feel: ImpactStrength, tx: &mut Tx) {
        let UnderTheFinger { y, time, down_the_page } = self.find(row, y);
        tx.haptic(Haptic::Impact(feel));
        s.classic.marks.grab(&self.line, y, s.hour.is_some());
        s.show_hour(time, down_the_page, true, self.sheet, tx);
    }

    fn follow(&self, s: &mut State, row: usize, y: f32, tx: &mut Tx) {
        let UnderTheFinger { y, time, down_the_page } = self.find(row, y);
        s.classic.marks.follow(&self.line, y);
        s.slide_hour(time, down_the_page, self.sheet, tx);
    }

    pub fn takes_the_bubble_along_when_held(&self, row: usize, key: &'static str, [from, to]: [f32; 2]) -> El {
        let (grip, sheet, hour) = (self.clone(), self.sheet, self.hours[row]);
        el().key(key)
            .absolute(from, 0.0)
            .size(to - from, ROW)
            .pick(move |s, tx| s.pick_hour(hour.time, sheet.start + hour.y, sheet, tx))
            .on_long_press_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| match drag.phase {
                Phase::Down => grip.grab(s, row, drag.y, ImpactStrength::Heavy, tx),
                Phase::Move => grip.follow(s, row, drag.y, tx),
                Phase::Up => s.release_hour(),
            })
    }

    pub fn around_the_line(&self, row: usize, is_bubble_open: bool) -> El {
        let across = [0.0, 0.5, 1.0].map(|part| self.line.at(self.hours[row].y + part * ROW).x);
        let from = across.into_iter().fold(f32::MAX, f32::min) - REACH_OF_A_FINGER_BESIDE_THE_LINE;
        let to = across.into_iter().fold(f32::MIN, f32::max) + REACH_OF_A_FINGER_BESIDE_THE_LINE;
        let around = self.takes_the_bubble_along_when_held(row, "thread", [from, to]);
        if is_bubble_open { self.also_takes_it_along_at_once(around, row) } else { around }
    }

    fn also_takes_it_along_at_once(&self, around: El, row: usize) -> El {
        const STILL_MAYBE_A_TAP: f32 = 0.0;
        const DRAGGING: f32 = 1.0;
        let grip = self.clone();
        around.on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| match drag.phase {
            Phase::Move if drag.data == STILL_MAYBE_A_TAP => {
                drag.data = DRAGGING;
                grip.grab(s, row, drag.y, ImpactStrength::Light, tx);
            }
            Phase::Move => grip.follow(s, row, drag.y, tx),
            Phase::Up if drag.data != STILL_MAYBE_A_TAP => s.release_hour(),
            Phase::Down | Phase::Up => tx.live_only(),
        })
    }
}
