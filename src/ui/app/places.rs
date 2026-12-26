use super::{Locating, State, Step};
use crate::location;
use crate::place::{self, Place};
use crate::store;
use crate::units::SetOfUnits;
use rune::{Haptic, HapticOutcome, Tx};

const KILOMETRES_THAT_CHANGE_THE_WEATHER: f64 = 5.0;

impl State {
    pub fn show_place(&mut self, index: usize) {
        self.settings.current = index;
        self.settings.save();
        self.close_cities();
        self.show_other_weather();
        self.center_map();
        self.tend_map();
    }

    pub fn step_place(&mut self, by: isize, tx: &mut Tx) {
        let count = self.settings.places.len();
        if count > 1 {
            tx.haptic(Haptic::Selection);
            self.show_place((self.settings.current as isize + by).rem_euclid(count as isize) as usize);
        }
    }

    pub fn add_place(&mut self, place: Place) {
        if self.settings.places.is_empty() {
            self.settings.use_the_set(SetOfUnits::expected_in(&place.country_code));
        }
        let is_the_same = |known: &Place| {
            known.follows_the_phone == place.follows_the_phone
                && (place.follows_the_phone || known.key() == place.key())
        };
        let places = &mut self.settings.places;
        let index = match places.iter().position(is_the_same) {
            Some(index) => {
                places[index] = place;
                index
            }
            None => {
                let index = if place.follows_the_phone { 0 } else { places.len() };
                places.insert(index, place);
                index
            }
        };
        self.show_place(index);
        if self.step == Some(Step::Place) {
            self.step = Some(Step::Source);
        }
    }

    pub fn remove_place(&mut self, index: usize) {
        if self.settings.places.len() < 2 {
            return;
        }
        self.settings.places.remove(index);
        if self.settings.current >= index {
            self.settings.current = self.settings.current.saturating_sub(1);
        }
        self.settings.save();
        store::delete_forecasts_nobody_shows(&self.settings);
        self.show_other_weather();
    }

    pub fn locate(&mut self) {
        let Some(handle) = self.handle() else { return };
        self.locating = Locating::Busy;
        location::find(handle);
    }

    pub fn on_located(&mut self, answer: Result<(f64, f64), Locating>, tx: &mut Tx) {
        match answer.map(|(lat, lon)| place::nearest_built_in_town(lat, lon)) {
            Ok(Some(place)) => {
                self.locating = Locating::Idle;
                self.add_place(place);
            }
            Ok(None) => self.locating = Locating::Unavailable,
            Err(problem) => self.locating = problem,
        }
        let is_found = self.locating == Locating::Idle;
        tx.haptic(Haptic::Notify(if is_found { HapticOutcome::Success } else { HapticOutcome::Error }));
    }

    pub(super) fn follow_the_phone_if_it_is_on_screen(&self) {
        if self.place().is_some_and(|place| place.follows_the_phone)
            && let Some(handle) = self.handle()
        {
            location::follow(handle);
        }
    }

    pub fn on_followed(&mut self, (lat, lon): (f64, f64)) {
        let Some(old) = self.settings.places.iter_mut().find(|place| place.follows_the_phone) else { return };
        if old.kilometres_to(lat, lon) < KILOMETRES_THAT_CHANGE_THE_WEATHER {
            return;
        }
        if let Some(place) = place::nearest_built_in_town(lat, lon) {
            *old = place;
            self.settings.save();
            self.brief();
            self.refresh(false);
            self.hide_a_stale_forecast_behind_an_ad_break();
        }
    }
}
