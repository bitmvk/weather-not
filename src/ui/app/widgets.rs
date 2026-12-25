use super::{Page, Search, State};
use crate::place::Place;
use crate::ui::widget::{self, Choice, Placed, Spot};
use rune::Tx;
use std::time::Duration;

impl State {
    pub fn placed(&self, id: i32) -> Placed {
        self.widgets.iter().find(|widget| widget.id == id).copied().unwrap_or(Placed::not_drawn_yet(id))
    }

    pub fn set_widget(&mut self, id: i32, change: impl FnOnce(&mut Choice)) {
        let mut choice = self.settings.chosen(id);
        change(&mut choice);
        self.settings.widgets.insert(id, choice);
        let is_still_there = |old: &i32| *old == id || self.widgets.iter().any(|widget| widget.id == *old);
        self.settings.widgets.retain(|old, _| is_still_there(old));
        self.settings.save();
    }

    pub fn open_widget(&mut self, id: i32) {
        self.search = Search::default();
        self.open(Page::Widget(id));
        self.fetch_for_the_open_widget();
    }

    pub fn set_widget_spot(&mut self, id: i32, spot: Spot) {
        self.search = Search::default();
        self.set_widget(id, |choice| choice.spot = spot);
        self.fetch_for_the_open_widget();
    }

    pub(super) fn city_of_the_open_widget(&self) -> Option<Place> {
        let Some(Page::Widget(id)) = self.pages.last() else { return None };
        self.settings.chosen(*id).spot.city().cloned()
    }

    fn fetch_for_the_open_widget(&mut self) {
        if self.city_of_the_open_widget().is_some() {
            self.refresh(false);
        }
    }

    pub(super) fn find_a_widget_whose_settings_open_before_it_is_drawn(&mut self, tx: &mut Tx) -> bool {
        let Some(&Page::Widget(id)) = self.pages.last() else { return false };
        let is_known = |s: &Self| s.widgets.iter().any(|widget| widget.id == id);
        if self.frozen || is_known(self) {
            return false;
        }
        self.widgets = widget::placed();
        tx.wake_after(Duration::from_millis(300));
        is_known(self)
    }
}
