use super::{Locating, Page, Search, State, Step};
use crate::ui::tide::Side;
use crate::ui::widget::{self, Tap};
use crate::units::UnixSeconds;
use crate::weather::Forecast;
use rune::{Key, KeyEvent, Tx};

impl State {
    pub fn open(&mut self, page: Page) {
        self.cities_open = false;
        self.hour_to_open = None;
        self.pages.push(page);
    }

    pub fn back(&mut self) -> bool {
        self.close_cities_if_open()
            || self.close_what_is_open_over_the_map()
            || self.close_the_hour()
            || self.close_the_top_page()
            || self.go_to_the_step_before()
    }

    fn close_cities_if_open(&mut self) -> bool {
        let was_open = self.cities_open;
        if was_open {
            self.close_cities();
        }
        was_open
    }

    fn close_what_is_open_over_the_map(&mut self) -> bool {
        self.pages.last() == Some(&Page::Map) && self.map.close()
    }

    fn close_the_hour(&mut self) -> bool {
        matches!(self.pages.last(), None | Some(Page::Day(_))) && self.hour.take().is_some()
    }

    fn close_the_top_page(&mut self) -> bool {
        let closed = self.pages.pop();
        if closed == Some(Page::Settings) {
            self.save_server();
        }
        closed.is_some()
    }

    fn go_to_the_step_before(&mut self) -> bool {
        let before = match self.step {
            Some(Step::Place) => Step::Level,
            Some(Step::Source) => Step::Place,
            Some(Step::Level) | None => return false,
        };
        self.step = Some(before);
        true
    }

    pub fn on_key(&mut self, event: &KeyEvent, _: &mut Tx) -> bool {
        const ANDROIDS_BACK_BUTTON_AND_GESTURE: Key = Key::Escape;
        event.key == ANDROIDS_BACK_BUTTON_AND_GESTURE && self.back()
    }

    pub fn open_cities(&mut self) {
        self.cities_open = true;
        self.search = Search::default();
        self.locating = Locating::Idle;
    }

    pub fn close_cities(&mut self) {
        self.cities_open = false;
        self.search = Search::default();
    }

    pub fn open_day(&mut self, start: UnixSeconds) {
        self.pages.retain(|page| !matches!(page, Page::Day(_)));
        (self.hour, self.classic.sky_hidden) = (None, false);
        self.open(Page::Day(start));
    }

    pub fn leave_the_day(&mut self) {
        self.hour = None;
        self.back();
    }

    pub fn on_link(&mut self, link: &str, _: &mut Tx) {
        if self.step.is_some() {
            return;
        }
        let Some((tap, city)) = widget::read_link(link) else { return };
        if let Some(key) = city {
            self.show_a_city_someone_already_follows(key);
        }
        let has_alerts = |forecast: &std::rc::Rc<Forecast>| !forecast.alerts.is_empty();
        match tap {
            Tap::Hour(time) => {
                self.go_home();
                self.hour_to_open = Some(time);
            }
            Tap::Day(start) if self.forecast().is_some() => {
                self.go_home();
                self.open_day(start);
            }
            Tap::Setup(id) => {
                self.go_home();
                self.open_widget(id);
            }
            Tap::Alerts if self.forecast().is_some_and(has_alerts) => {
                self.go_home();
                self.open(Page::Alerts);
            }
            Tap::Open | Tap::Day(_) | Tap::Alerts => {}
        }
    }

    fn show_a_city_someone_already_follows(&mut self, key: &str) {
        if self.place().is_some_and(|place| place.key() == key) {
            return;
        }
        if let Some(index) = self.settings.places.iter().position(|place| place.key() == key) {
            self.go_home();
            self.show_place(index);
            return;
        }
        let of_a_widget = self.settings.cities_of_widgets().find(|city| city.key() == key).cloned();
        if let Some(city) = of_a_widget {
            self.go_home();
            self.add_place(city);
        }
    }

    fn go_home(&mut self) {
        while self.cities_open || !self.pages.is_empty() {
            self.back();
        }
    }

    pub(super) fn open_the_hour_tapped_on_the_home_screen(&mut self, tx: &mut Tx) -> bool {
        let Some(time) = self.hour_to_open.filter(|_| self.ad.is_none()) else { return false };
        let Some(forecast) = self.forecast() else { return false };
        let is_ahead = forecast.next_24_hours(self.now).iter().any(|hour| hour.time == time);
        self.hour_to_open = None;
        if is_ahead {
            self.hour = Some(time);
            (self.classic.side_of_the_bubble, self.classic.held_at_scroll) = (Side::Above, None);
            tx.scroll_center_in_instant("forecast", format!("hour{time}"));
        }
        true
    }
}
