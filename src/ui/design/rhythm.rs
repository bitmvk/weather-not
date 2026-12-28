use super::Seconds;
use crate::ui::app::State;
use rune::{El, Tx, el};
use std::time::Duration;

#[derive(Default)]
pub struct Rhythm {
    pub is_moving: bool,
    pub beats: u32,
    next_beat_is_due: Seconds,
    waits_a_whole_beat: bool,
}

impl Rhythm {
    pub fn has_a_new_beat(&mut self, lasts: Seconds, clock: Seconds, tx: &mut Tx) -> bool {
        if !self.is_moving {
            return false;
        }
        let starts_now = std::mem::take(&mut self.waits_a_whole_beat);
        let is_due = clock >= self.next_beat_is_due && !starts_now;
        if is_due || starts_now {
            self.next_beat_is_due = clock + lasts;
        }
        if is_due {
            self.beats = self.beats.wrapping_add(1);
        }
        tx.wake_after(Duration::from_secs_f64(self.next_beat_is_due - clock));
        is_due
    }

    pub fn waits_a_whole_beat(&mut self) {
        self.waits_a_whole_beat = true;
    }

    pub fn first_wake_up(&self) -> Option<El> {
        self.is_moving.then(|| wakes_up_once("moving".to_owned()))
    }
}

pub fn wakes_up_once(key: String) -> El {
    el().key(key).size(0.0, 0.0).on_mount(|_: &mut State, tx: &mut Tx| {
        tx.live_only();
        tx.wake_after(Duration::ZERO);
    })
}
