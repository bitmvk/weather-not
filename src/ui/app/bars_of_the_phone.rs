use super::{Page, State};
use crate::ui::design::PageWithASky;
use crate::ui::design::scroll::Scroll;
use crate::units::UnixSeconds;
use crate::weather::Day;
use rune::{ColorScheme, Tx};

impl State {
    pub(super) fn keep_the_clock_of_the_phone_readable(&mut self, tx: &mut Tx) {
        let is_dark = self.is_dark_behind_the_clock();
        if self.phone_knows_it_is_dark_behind_the_clock.replace(is_dark) != Some(is_dark) {
            tx.set_color_scheme(if is_dark { ColorScheme::Dark } else { ColorScheme::Light });
        }
    }

    pub(in crate::ui) fn is_dark_behind_the_clock(&self) -> bool {
        let is_the_page_dark = self.appearance_on_screen().is_dark;
        if self.step.is_some() {
            return is_the_page_dark;
        }
        match self.pages.last() {
            None => self.is_dark_at_the_top_of(Scroll::Forecast, PageWithASky::Home),
            Some(Page::Day(start)) => match (self.forecast(), self.day_of_the_forecast(*start)) {
                (Some(forecast), Some(day)) => {
                    self.is_dark_at_the_top_of(Scroll::Day, PageWithASky::Day(forecast, &day))
                }
                _ => is_the_page_dark,
            },
            Some(Page::Map) => !self.map_style().is_light(),
            Some(_) => is_the_page_dark,
        }
    }

    fn is_dark_at_the_top_of(&self, scroll: Scroll, page: PageWithASky) -> bool {
        if self.designs.scene_at_the_top_of(scroll).is_out_of_sight() {
            self.appearance_on_screen().is_dark
        } else {
            (self.design().is_dark_behind_the_clock)(self, page)
        }
    }

    fn day_of_the_forecast(&self, start: UnixSeconds) -> Option<Day> {
        let days = self.forecast()?.days(&self.place()?.zone(), self.now);
        days.into_iter().find(|day| day.start == start)
    }
}
