use super::{Page, State};
use crate::place::{self, Place};
use rune::{TextEdit, Tx};
use std::time::Duration;

const FEWEST_LETTERS: usize = 2;
const SECONDS_FROM_THE_LAST_LETTER: f64 = 0.35;

#[derive(Default)]
pub struct Search {
    pub text: TextEdit,
    query: String,
    starts_at: Option<f64>,
    is_on_its_way: bool,
    has_failed: bool,
    results: Vec<Place>,
}

pub enum Found<'a> {
    TooFewLetters,
    Searching,
    Unreachable,
    Nothing,
    Places(&'a [Place]),
}

impl Search {
    fn typed(&self) -> &str {
        self.text.text.trim()
    }

    pub fn is_typing(&self) -> bool {
        !self.typed().is_empty()
    }

    pub fn found(&self) -> Found<'_> {
        let is_long_enough = is_long_enough(self.typed());
        let is_waiting = self.is_on_its_way || self.starts_at.is_some() || self.query != self.typed();
        match self.results.as_slice() {
            [] if !is_long_enough => Found::TooFewLetters,
            [] if is_waiting => Found::Searching,
            [] if self.has_failed => Found::Unreachable,
            [] => Found::Nothing,
            places => Found::Places(places),
        }
    }

    pub fn take_result(&mut self, index: usize) -> Option<Place> {
        let place = self.results.get(index).cloned();
        *self = Search::default();
        place
    }

    #[cfg(all(test, debug_assertions))]
    pub fn show_results(&mut self, results: Vec<Place>) {
        self.results = results;
    }

    fn answer(&mut self, query: &str, found: Option<Vec<Place>>) {
        let is_about_what_is_asked_now = self.query == query;
        if is_about_what_is_asked_now {
            self.is_on_its_way = false;
            self.has_failed = found.is_none();
            self.results = found.unwrap_or_default();
        }
    }
}

fn is_long_enough(query: &str) -> bool {
    query.chars().count() >= FEWEST_LETTERS
}

impl State {
    pub(super) fn search_when_typing_stops(&mut self, clock: f64, tx: &mut Tx) -> bool {
        if self.search.typed() != self.search.query {
            self.search.query = self.search.typed().to_owned();
            self.search.starts_at = Some(clock + SECONDS_FROM_THE_LAST_LETTER);
            tx.wake_after(Duration::from_secs_f64(SECONDS_FROM_THE_LAST_LETTER + 0.01));
            if matches!(self.pages.last(), Some(Page::Widget(_))) && self.search.is_typing() {
                make_room_for_results_above_the_keyboard(tx);
            }
        }
        if self.search.starts_at.is_none_or(|start| clock < start) {
            return false;
        }
        self.search_now();
        true
    }

    pub fn search_now(&mut self) {
        let query = self.search.typed().to_owned();
        let search = &mut self.search;
        (search.starts_at, search.query, search.has_failed) = (None, query.clone(), false);
        if !is_long_enough(&query) {
            search.is_on_its_way = false;
            search.results.clear();
            return;
        }
        let answered = {
            let query = query.clone();
            move |s: &mut State, found: Option<Vec<Place>>, _: &mut Tx| s.search.answer(&query, found)
        };
        let has_started = self.in_background("search", move || place::search_blocking(&query).ok(), answered);
        self.search.is_on_its_way = has_started;
        self.search.has_failed = !has_started;
    }
}

fn make_room_for_results_above_the_keyboard(tx: &mut Tx) {
    tx.scroll_center_in("widget", "field");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town(name: &str) -> Place {
        let mut town = place::nearest_built_in_town(55.86, -4.25).unwrap();
        town.name = name.into();
        town
    }

    fn typing(text: &str, query: &str) -> Search {
        Search { text: TextEdit::new(text), query: query.into(), ..Search::default() }
    }

    #[test]
    fn an_answer_to_an_older_question_is_ignored() {
        let mut search = Search { is_on_its_way: true, ..typing("Paris", "Paris") };
        search.answer("Par", Some(vec![town("Parma")]));
        assert!(matches!(search.found(), Found::Searching));
        search.answer("Paris", Some(vec![town("Paris")]));
        assert!(matches!(search.found(), Found::Places([place]) if place.name == "Paris"));
    }

    #[test]
    fn results_stay_while_the_next_ones_are_on_their_way() {
        let search = Search { results: vec![town("Paris")], ..typing("Paris, T", "Paris") };
        assert!(matches!(search.found(), Found::Places(_)));
    }

    #[test]
    fn a_failure_is_forgotten_when_there_is_too_little_to_search_for() {
        let mut search = typing("Pa", "Pa");
        search.answer("Pa", None);
        assert!(matches!(search.found(), Found::Unreachable));
        search.text = TextEdit::new("P");
        assert!(matches!(search.found(), Found::TooFewLetters));
    }
}
