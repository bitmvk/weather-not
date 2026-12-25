use super::State;
use crate::barry::lines::{self, Saying};
use crate::barry::{Facts, Spoken};
use crate::weather::FORECAST_GETS_STALE_AFTER;
use rune::Tx;
use std::time::Duration;

const SECONDS_TO_READ_WHAT_BARRY_SAYS: f64 = 2.0;

pub struct AdBreak {
    pub said: Spoken,
    pub hand: usize,
    pub writing: u64,
    first_seen: Option<f64>,
    was_long_enough: bool,
}

impl State {
    pub(in crate::ui) fn hide_a_stale_forecast_behind_an_ad_break(&mut self) {
        let is_covered = self.ad.is_some() || self.step.is_some();
        let has_a_fresh_forecast = self.forecast().is_some_and(|f| !f.is_due(self.now, FORECAST_GETS_STALE_AFTER));
        if is_covered || has_a_fresh_forecast || self.place().is_none() || self.is_serious() {
            return;
        }
        let sayings: Vec<Saying> = lines::LOADING.at(self.level()).collect();
        let saying = sayings[self.desk.random.below(sayings.len())];
        self.desk.change_hand();
        self.ad = Some(AdBreak {
            said: saying.fill(&Facts::default()).unwrap_or_default(),
            hand: self.desk.hand,
            writing: self.desk.writing,
            first_seen: None,
            was_long_enough: false,
        });
        (self.hour, self.classic.sky_hidden) = (None, false);
    }

    pub(super) fn end_the_ad_break_if_nothing_is_on_its_way(&mut self) {
        if self.ad.as_ref().is_some_and(|ad| ad.was_long_enough) && !self.is_fetching() {
            self.ad = None;
            self.desk.change_hand();
        }
    }

    pub(super) fn time_the_ad_break(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let Some(ad) = &mut self.ad else { return false };
        let left = *ad.first_seen.get_or_insert(clock) + SECONDS_TO_READ_WHAT_BARRY_SAYS - clock;
        if left > 0.0 {
            tx.wake_after(Duration::from_secs_f64(left));
            return false;
        }
        ad.was_long_enough = true;
        self.end_the_ad_break_if_nothing_is_on_its_way();
        let has_just_ended = self.ad.is_none();
        has_just_ended
    }
}
